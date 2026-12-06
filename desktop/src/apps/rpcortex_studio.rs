//! RPCortex Studio on Orbit's side: whether it's installed, a board is plugged in and terminals find its commands;
//! opening it (the desktop app, RPC Studio, when Orbit put it here, else the terminal program in a terminal; either in
//! Orbit's theme when that is one of the themes they share); and its settings. It has no service, port or web page.
//!
//! Its settings are its own config.json (rpc-tui/config.json in the system's settings folder), a JSON object shared
//! by the terminal program (which uses only "theme"), RPC Studio (which reads it all at start and again when it
//! changes) and Orbit. Every writer keeps the keys it doesn't know. Orbit writes these:
//! - "theme": one of THEMES (absent: the program's default; RPC Studio then follows the system's light or dark).
//! - "account": the account RPC Studio logs in to a board with ("" or absent: it asks each time; "guest": guest,
//!   without asking). A name only: Orbit never asks for or keeps a password.
//! - "reconnect": RPC Studio reconnects at start to the board it used last (true when absent).
//! - "motion": RPC Studio's animations (true when absent; it always honours the system's reduce-motion setting).
use super::{field, release_info, with, App, Ctx};
use crate::recipes::rpcortex_studio::{next_login_note, version_said};
use crate::userpath::{self, State};
use crate::util::{bad, Res};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Its themes: the same names as Orbit's built-in ones.
pub const THEMES: [(&str, &str); 9] = [("tui", "dusk"), ("phosphor", "phosphor"), ("amber", "amber"), ("ember", "ember"), ("frost", "frost"),
                                        ("lilac", "lilac"), ("mono", "mono"), ("ocean", "ocean"), ("paper", "paper")];

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Where Orbit installs it (see recipes/rpcortex_studio.rs).
pub fn exe() -> PathBuf {
    let home = crate::config::home();
    if cfg!(windows) {
        env_dir("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData").join("Local")).join("Programs").join("RPCortex Studio").join("rpcortex-studio.exe")
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support/RPCortex Studio/rpcortex-studio")
    } else {
        env_dir("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local").join("share")).join("rpcortex-studio").join("rpcortex-studio")
    }
}

pub fn installed() -> bool {
    exe().is_file()
}

/// The desktop app, when Orbit put it here (its note in Studio's folder names it, and it's there).
pub fn desktop_app() -> Option<PathBuf> {
    let note = std::fs::read_to_string(exe().with_file_name("orbit-install.json")).ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    if !note["desktop"].as_str().is_some_and(|n| !n.is_empty()) {
        return None;
    }
    let p = if cfg!(windows) {
        exe().with_file_name("rpc-studio.exe")
    } else if cfg!(target_os = "macos") {
        crate::config::home().join("Applications").join("RPC Studio.app")
    } else {
        exe().with_file_name("rpc-studio.AppImage")
    };
    p.exists().then_some(p)
}

/// Its settings file, shared by both forms and Orbit (see the top of this file).
pub fn config_path() -> PathBuf {
    let home = crate::config::home();
    let base = if cfg!(windows) {
        env_dir("APPDATA").unwrap_or_else(|| home.join("AppData").join("Roaming"))
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"))
    };
    base.join("rpc-tui").join("config.json")
}

/// Whether a name can be the account RPC Studio logs in as: 1 to 24 printable ASCII characters, with no space, / or \,
/// and not "." or "..". Empty means "ask each time".
pub fn valid_account(name: &str) -> bool {
    name.is_empty()
        || (name.len() <= 24 && name != "." && name != ".."
            && name.chars().all(|c| c.is_ascii_graphic() && c != '/' && c != '\\'))
}

/// Its settings file with a change from Orbit merged in: every key Orbit knows is checked, and every other key in the
/// file stays as it is.
pub fn merge(mut doc: Value, patch: &Map<String, Value>) -> Res<Value> {
    let m = doc.as_object_mut().ok_or_else(|| bad("its settings file isn't one Orbit can read, so it's left as it is"))?;
    for (k, v) in patch {
        match k.as_str() {
            "theme" => {
                let t = v.as_str().filter(|t| THEMES.iter().any(|(id, _)| id == t))
                    .ok_or_else(|| bad("Its own theme: that isn't one of its themes"))?;
                m.insert(k.clone(), json!(t));
            }
            "account" => {
                let a = v.as_str().map(str::trim).filter(|a| valid_account(a))
                    .ok_or_else(|| bad("Log in as: up to 24 letters, digits or symbols, without spaces or slashes"))?;
                m.insert(k.clone(), json!(a));
            }
            "reconnect" | "motion" => {
                m.insert(k.clone(), json!(v.as_bool().ok_or_else(|| bad(format!("{k}: expected on/off")))?));
            }
            _ => {}
        }
    }
    Ok(doc)
}

/// The board's serial ports present now (Linux: /dev/ttyACM*; macOS: /dev/cu.usbmodem*). Windows: not looked at.
fn boards() -> Vec<String> {
    let prefix = if cfg!(target_os = "macos") { "cu.usbmodem" } else if cfg!(target_os = "linux") { "ttyACM" } else { return vec![] };
    let mut out: Vec<String> = std::fs::read_dir("/dev").map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(prefix)).map(|n| format!("/dev/{n}")).collect()).unwrap_or_default();
    out.sort();
    out
}

pub struct RpcortexStudio {
    ctx: Arc<Ctx>,
    version: Mutex<String>,
}

impl RpcortexStudio {
    pub fn new(ctx: Arc<Ctx>) -> RpcortexStudio {
        RpcortexStudio { ctx, version: Mutex::new(String::new()) }
    }

    /// Its settings file as it is now (Null when there is none, or it can't be read).
    fn doc(&self) -> Value {
        std::fs::read_to_string(config_path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null)
    }

    /// The theme to open it in: Orbit's own, when "follow Orbit's theme" is on and Orbit's is one of its themes.
    /// Only while it has no theme of its own: one chosen in Orbit's settings or in it is what it opens in, so that
    /// choice is seen.
    fn launch_theme(&self) -> Option<String> {
        if !self.hub().get("followTheme").and_then(|v| v.as_bool()).unwrap_or(true) {
            return None;
        }
        if self.doc()["theme"].as_str().is_some_and(|t| THEMES.iter().any(|(id, _)| *id == t)) {
            return None;
        }
        let t = self.ctx.config.get("theme").as_str().unwrap_or("").to_string();
        THEMES.iter().any(|(id, _)| *id == t).then_some(t)
    }

    fn version(&self) -> String {
        let mut v = self.version.lock().unwrap();
        if v.is_empty() {
            // Orbit's own note first: asking the program runs it, which holds its file on Windows
            *v = std::fs::read_to_string(exe().with_file_name("orbit-install.json")).ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .and_then(|j| j["version"].as_str().map(String::from)).unwrap_or_default();
        }
        if v.is_empty() {
            let (rc, out) = crate::runner::run_capture(&[exe().to_string_lossy().into_owned(), "--version".into()],
                                                       std::time::Duration::from_secs(5), true);
            if rc == 0 {
                *v = version_said(&out);
            }
        }
        v.clone()
    }
}

impl App for RpcortexStudio {
    fn ctx(&self) -> &Ctx {
        &self.ctx
    }
    fn id(&self) -> String {
        "rpcortex-studio".into()
    }
    fn name(&self) -> String {
        "RPCortex Studio".into()
    }
    fn blurb(&self) -> String {
        "Control an RPCortex device from your computer, over USB serial".into()
    }
    fn glyph(&self) -> String {
        "RC".into()
    }
    fn color(&self) -> String {
        "#2dd4be".into()
    }
    fn repo(&self) -> String {
        "dash1101/rpcortex-studio".into()
    }
    fn homepage(&self) -> String {
        "https://github.com/dash1101/rpcortex-studio".into()
    }
    fn icon(&self) -> String {
        "rpcortex-studio.svg".into()
    }
    fn open_label(&self) -> String {
        "open".into()
    }
    fn own_settings(&self) -> Option<Value> {
        if desktop_app().is_some() {
            return Some(json!({"id": "open", "label": "open RPC Studio", "help": "The same settings are in RPC Studio's own Settings page."}));
        }
        Some(json!({"id": "open", "label": "open RPCortex Studio", "help": "Its theme can be changed inside it too."}))
    }
    fn forget_found(&self) {
        self.version.lock().unwrap().clear(); // an update: ask the new program
        crate::host::forget_login_path(); // and the login shell, which may find its commands now
    }

    fn status(&self) -> Value {
        let v = self.version();
        let found = boards();
        let mut facts = vec![];
        if let Some(app) = desktop_app() {
            facts.push(json!(["desktop app", app.display().to_string()]));
        }
        facts.push(json!(["program", exe().display().to_string()]));
        let (state, headline) = if !cfg!(windows) && found.is_empty() {
            ("ok", "Ready · no board plugged in".to_string())
        } else if cfg!(windows) {
            ("ok", "Ready · open it with your board plugged in".to_string())
        } else {
            facts.push(json!(["board", found.join(", ")]));
            ("ok", if found.len() == 1 { "Ready · a board is plugged in".to_string() } else { format!("Ready · {} boards plugged in", found.len()) })
        };
        let doc = self.doc();
        let t = doc["theme"].as_str().unwrap_or("").to_string();
        facts.push(json!(["theme", if t.is_empty() { "its default".to_string() } else { t }]));
        if desktop_app().is_some() {
            let account = doc["account"].as_str().unwrap_or("").to_string();
            facts.push(json!(["logs in as", if account.is_empty() { "asks each time".to_string() } else { account }]));
            let again = doc["reconnect"].as_bool().unwrap_or(true);
            facts.push(json!(["at start", if again { "reconnects to the last board" } else { "waits for you to choose a board" }]));
        }
        // the commands in ~/.local/bin, and whether terminals find them
        let mut detail = String::new();
        if !cfg!(windows) {
            let h = crate::host::Host::real();
            let rpc = std::fs::read_link(h.bin_dir().join("rpc")).map(|t| t == exe()).unwrap_or(false);
            let cmd = if rpc { "rpc" } else { "rpcortex-studio" };
            let found = userpath::look(&h);
            match found.state {
                State::OnPath => facts.push(json!(["commands", if rpc { "rpcortex-studio and rpc, on your PATH" } else { "rpcortex-studio, on your PATH" }])),
                State::NextLogin => {
                    facts.push(json!(["commands", "on your PATH after you log in again", "warn"]));
                    detail = next_login_note(cmd);
                }
                State::Missing => {
                    facts.push(json!(["commands", "not on your PATH", "warn"]));
                    let file = userpath::tilde(&found.profile, &h.home);
                    let say = format!("Terminals won't find the {cmd} command until ~/.local/bin is on your PATH. Reinstall it from Orbit \
                                       to have that done, or add this line to {file}:");
                    detail = format!("{say} `{}`", userpath::manual_line(found.fish()));
                }
            }
        }
        let mut s = json!({"state": state, "headline": headline, "version": v, "facts": facts});
        if !detail.is_empty() {
            s["detail"] = json!(detail);
        }
        if let Some(rel) = release_info(self, &v, false) {
            s["update"] = rel;
        }
        s
    }

    fn settings(&self) -> Vec<Value> {
        let doc = self.doc();
        let cur = doc["theme"].as_str().unwrap_or("").to_string();
        let options: Vec<Value> = THEMES.iter().map(|(id, label)| json!([id, label])).collect();
        let follow = self.hub().get("followTheme").and_then(|v| v.as_bool()).unwrap_or(true);
        let desktop = desktop_app().is_some();
        let mut look = vec![
            with(field("followTheme", "Open it in Orbit's theme", "bool", json!(follow), "hub"),
                 json!({"help": "Until RPC Studio and the terminal program have a theme of their own, they open in Orbit's theme (when it's one they have too, as all the built-in ones are)."})),
            with(field("theme", "Its own theme", "choice", json!(if cur.is_empty() { "tui".to_string() } else { cur }), "app"),
                 json!({"options": options, "help": "Their own theme, set here or in them. Once there is one, they open in it instead of Orbit's, and an open RPC Studio changes at once."})),
        ];
        if !desktop {
            return vec![json!({"title": "look", "fields": look})];
        }
        look.push(with(field("motion", "Animations in RPC Studio", "bool", json!(doc["motion"].as_bool().unwrap_or(true)), "app"),
                       json!({"help": "It leaves them out anyway when your system asks for less motion."})));
        let account = doc["account"].as_str().unwrap_or("").to_string();
        vec![
            json!({"title": "look", "fields": look}),
            json!({"title": "connecting", "fields": [
                with(field("account", "Log in as", "text", json!(account), "app"),
                     json!({"maxLen": 24, "pattern": "[!-.0-\\[\\]-~]{1,24}", "patternHelp": "up to 24 letters, digits or symbols, without spaces or slashes",
                            "help": "The account RPC Studio logs in to your board with, and suggests when pairing one over Wi-Fi. Leave it empty to be asked each time; guest logs in as guest without asking. Your password is never kept here."})),
                with(field("reconnect", "Reconnect to the last board when it opens", "bool", json!(doc["reconnect"].as_bool().unwrap_or(true)), "app"),
                     json!({"help": "By cable or over Wi-Fi, whichever it used last."})),
            ]}),
        ]
    }

    fn apply_app_settings(&self, patch: Map<String, Value>) -> Res<()> {
        let path = config_path();
        // a file that is there but isn't a JSON object (half written, or not its own) is left alone
        let doc = match std::fs::read_to_string(&path) {
            Ok(x) => serde_json::from_str::<Value>(&x).ok().filter(|v| v.is_object())
                .ok_or_else(|| bad(format!("{} isn't a settings file Orbit can read, so it's left as it is", path.display())))?,
            Err(_) => json!({}),
        };
        let doc = merge(doc, &patch)?; // checked even in a dry run
        if self.ctx.dry_run() {
            return Ok(());
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| bad(format!("Couldn't write {}: {e}", d.display())))?;
        }
        // written whole and then put in place, as RPCortex Studio writes it itself
        let tmp = path.with_extension("json.orbit-new");
        std::fs::write(&tmp, serde_json::to_string_pretty(&doc).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, &path))
            .map_err(|e| bad(format!("Couldn't write {}: {e}", path.display())))
    }

    fn actions(&self) -> Vec<Value> {
        if desktop_app().is_some() {
            return vec![
                json!({"id": "open", "label": "open RPC Studio", "group": "open", "primary": true}),
                json!({"id": "terminal", "label": "open in a terminal", "group": "open"}),
                json!({"id": "releases", "label": "releases", "group": "open"}),
            ];
        }
        vec![
            json!({"id": "open", "label": "open RPCortex Studio", "group": "open", "primary": true}),
            json!({"id": "releases", "label": "releases", "group": "open"}),
        ]
    }

    fn run_action(&self, action: &str, _args: &Map<String, Value>) -> Res<Value> {
        match action {
            "open" if desktop_app().is_some() => {
                let app = desktop_app().unwrap_or_default().to_string_lossy().into_owned();
                // a Mac app is opened the way the Finder opens it; elsewhere it is the program itself
                let mut argv = if cfg!(target_os = "macos") { vec!["open".to_string(), app] } else { vec![app] };
                // in Orbit's theme (its settings file wins once it changes while RPC Studio runs)
                if let Some(t) = self.launch_theme() {
                    if cfg!(target_os = "macos") {
                        argv.push("--args".into());
                    }
                    argv.extend(["--theme".into(), t]);
                }
                if self.ctx.dry_run() {
                    return Ok(json!({"ok": true, "message": format!("dry run: would open {}", argv.join(" "))}));
                }
                if !self.ctx.runner.launch(&argv) {
                    return Err(bad("couldn't open RPC Studio"));
                }
                Ok(json!({"ok": true, "message": "opened RPC Studio"}))
            }
            "open" | "terminal" => {
                let mut argv = vec![exe().to_string_lossy().into_owned()];
                if let Some(t) = self.launch_theme() {
                    argv.extend(["tui".into(), "--theme".into(), t]);
                }
                if self.ctx.dry_run() {
                    return Ok(json!({"ok": true, "message": format!("dry run: would open a terminal: {}", argv.join(" "))}));
                }
                super::open_terminal(self, &argv, Some("RPCortex Studio"))
            }
            "releases" => super::open_url(self, &format!("{}/releases", self.homepage())),
            _ => Err(bad("unknown action")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_themes_are_orbits_built_in_ones() {
        let ids: Vec<&str> = THEMES.iter().map(|(id, _)| *id).collect();
        for t in ["tui", "phosphor", "amber", "ember", "frost", "lilac", "mono", "ocean", "paper"] {
            assert!(ids.contains(&t), "{t}");
        }
        assert!(config_path().ends_with("rpc-tui/config.json") || config_path().ends_with("rpc-tui\\config.json"));
    }

    #[test]
    fn account_names() {
        for ok in ["", "guest", "dash", "a", "x.y-z_1", "!#$%&'()*+,-.:;<=>", "?@[]^_`{|}~", "abcdefghijklmnopqrstuvwx"] {
            assert!(valid_account(ok), "{ok:?}");
        }
        for no in [".", "..", "a b", "a/b", "a\\b", "abcdefghijklmnopqrstuvwxy", "naïve", "tab\t", "new\nline"] {
            assert!(!valid_account(no), "{no:?}");
        }
        // the field's pattern says the same (empty is allowed by the field itself)
        let f = json!({"label": "Log in as", "type": "text", "maxLen": 24, "pattern": "[!-.0-\\[\\]-~]{1,24}"});
        for (v, ok) in [("guest", true), ("a/b", false), ("a\\b", false), ("x y", false), ("~[]", true)] {
            assert_eq!(super::super::coerce(&f, &json!(v)).is_ok(), ok, "{v}");
        }
    }

    #[test]
    fn orbit_merges_its_settings_and_keeps_the_rest() {
        let doc = json!({"theme": "amber", "window": {"w": 900}, "lastBoard": "/dev/ttyACM0"});
        let patch = |v: Value| v.as_object().unwrap().clone();
        let out = merge(doc.clone(), &patch(json!({"account": " guest ", "reconnect": false, "motion": false, "theme": "paper"}))).unwrap();
        assert_eq!(out, json!({"theme": "paper", "window": {"w": 900}, "lastBoard": "/dev/ttyACM0", "account": "guest",
                               "reconnect": false, "motion": false}));
        assert_eq!(merge(json!({}), &patch(json!({"account": ""}))).unwrap(), json!({"account": ""}));
        // refused, and nothing else changed by the refusal
        assert!(merge(doc.clone(), &patch(json!({"theme": "auto"}))).is_err(), "never a value it doesn't have");
        assert!(merge(doc.clone(), &patch(json!({"account": ".."}))).is_err());
        assert!(merge(doc.clone(), &patch(json!({"account": "a/b"}))).is_err());
        assert!(merge(doc.clone(), &patch(json!({"reconnect": "yes"}))).is_err());
        assert!(merge(json!([1, 2]), &patch(json!({"motion": true}))).is_err(), "a file that isn't an object is left alone");
        // a key Orbit doesn't know isn't written
        assert_eq!(merge(json!({}), &patch(json!({"password": "x"}))).unwrap(), json!({}));
    }
}
