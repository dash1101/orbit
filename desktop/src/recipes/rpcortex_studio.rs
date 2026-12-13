//! RPCortex Studio (dash1101/rpcortex-studio): the computer's side of an RPCortex device, over USB serial. Linux
//! x86-64, Windows x86-64 and Macs with Apple chips. It comes in two forms, and Orbit installs both:
//!
//! - **The desktop app, RPC Studio** (from 1.6.0): a window of its own. Each release has a portable copy per system:
//!   rpcortex-studio-desktop-linux-x64.AppImage (one runnable file, put in Studio's folder, with an apps-menu entry and
//!   icon), rpcortex-studio-desktop-windows-x64.exe (the program itself, next to the terminal one, with a Start-menu
//!   entry; it needs WebView2, which Windows 10 and 11 have) and rpcortex-studio-desktop-macos-arm64.tar.gz (RPC
//!   Studio.app, put in ~/Applications). The release's installers (.deb, -setup.exe, .dmg) aren't used.
//! - **The terminal program** (rpcortex-studio-<linux-x64|macos-arm64|windows-x64.exe>): a full-screen terminal app,
//!   and the `rpc` command-line tool under that name. On Linux and macOS, `rpcortex-studio` (and, if chosen, `rpc`)
//!   go in ~/.local/bin. Releases before 1.6.0 have only this, and get what they always did, with a Start-menu entry
//!   for it on Windows.
//!
//! When nothing puts ~/.local/bin on the PATH that terminals get, Orbit offers to add one line to the login shell's
//! profile (see userpath.rs), and its last screen says what terminals find and when.
//!
//! Linux: when this user can't open the board's serial port, Orbit can add a udev rule (as the administrator, after the
//! system asks for the password) that gives the logged-in user the port of any Raspberry Pi RP2040/RP2350 board
//! (USB vendor 2e8a), at once and without logging out.
//!
//! Every file is checked against the release's SHA256SUMS. Orbit's note in Studio's folder (orbit-install.json) says
//! which version it put there, and which of its files live outside that folder, so removing it takes exactly those.
use crate::engine::Session;
use crate::engine::Sources;
use crate::host::Host;
use crate::recipe::{need, option, step, Recipe, RecipeBase, StepDef};
use crate::userpath::{self, State};
use crate::util::{self, failed, Res};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::Arc;

const REPO: &str = "dash1101/rpcortex-studio";
const SUMS: &str = "SHA256SUMS";
const MARKER: &str = "orbit-install.json";
/// The udev rule that lets the logged-in user open the board's port.
pub const RULE_PATH: &str = "/etc/udev/rules.d/60-rpcortex.rules";

/// The rule's text: uaccess gives the port to whoever is logged in at the computer, no group needed.
pub fn rule_text(group: &str) -> String {
    format!("SUBSYSTEM==\"tty\", ATTRS{{idVendor}}==\"2e8a\", TAG+=\"uaccess\", MODE=\"0660\", GROUP=\"{group}\"\n")
}
/// The desktop app's id (its Tauri identifier): the name of its apps-menu entry and icon on Linux.
const APP_ID: &str = "app.novalabs.rpcstudio";
/// Studio's icon as Orbit shows it (web/apps, from Studio's own repository).
const ICON: &str = include_str!("../../../web/apps/rpcortex-studio.svg");

fn sv(p: &std::path::Path) -> String {
    p.to_string_lossy().into_owned()
}

/// The group that may open USB serial ports here: `uucp` where there is no `dialout` (Arch), else `dialout`.
pub fn serial_group(etc_group: &str) -> &'static str {
    let has = |g: &str| etc_group.lines().any(|l| l.split(':').next() == Some(g));
    if !has("dialout") && has("uucp") { "uucp" } else { "dialout" }
}

/// Whether this user may read and write a file (a serial port) now, by the system's own check.
fn can_read_write(p: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else { return false };
        unsafe { libc::access(c.as_ptr(), libc::R_OK | libc::W_OK) == 0 }
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        true
    }
}

/// The icon for the apps menu: Studio's mark is drawn for dark backgrounds (a white R), so it sits on the dark tile the
/// desktop app's own icon has, and stays visible on a light menu.
pub fn menu_icon() -> String {
    match ICON.find("<svg").and_then(|i| ICON[i..].find('>').map(|j| i + j + 1)) {
        Some(end) => format!("{}\n  <rect width=\"256\" height=\"256\" rx=\"56\" fill=\"#0b1020\"/>{}", &ICON[..end], &ICON[end..]),
        None => ICON.to_string(),
    }
}

/// A path as one argument of a .desktop file's Exec line: quoted, with the characters the spec reserves escaped,
/// then escaped again as the file's string values are.
pub fn exec_arg(p: &str) -> String {
    let mut q = String::from("\"");
    for c in p.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            q.push('\\');
        }
        q.push(c);
    }
    q.push('"');
    q.replace('\\', "\\\\").replace('%', "%%")
}

/// The desktop app's window class. From the release after 1.6.2 the app sets its GTK program name to its app id, so
/// its window's Wayland app id and X11 WM_CLASS are app.novalabs.rpcstudio, the name of this entry's file; 1.6.2 and
/// before are named after their file, rpc-studio. An entry written for the version it opens keeps matching either.
pub fn wm_class(version: &str) -> &'static str {
    let n: Vec<u64> = version.trim().trim_start_matches(['v', 'V']).split(|c: char| !c.is_ascii_digit())
        .take(3).map(|p| p.parse().unwrap_or(0)).collect();
    match n.as_slice() {
        [a, b, c, ..] if (*a, *b, *c) <= (1, 6, 2) => "rpc-studio",
        _ => APP_ID,
    }
}

/// The desktop app's apps-menu entry. StartupWMClass ties its window to this entry, so the dock and title bar show
/// its name and icon.
pub fn menu_entry(app: &str, icon: &str, class: &str) -> String {
    ["[Desktop Entry]".to_string(), "Type=Application".into(), "Name=RPC Studio".into(), "GenericName=RPCortex device tool".into(),
     "Comment=Drive an RPCortex board from the computer: files, packages, firmware, logs and a terminal".into(),
     format!("Exec={}", exec_arg(app)), format!("Icon={icon}"), "Terminal=false".into(), "Categories=Development;Electronics;".into(),
     "Keywords=RPCortex;rpc;serial;board;".into(), format!("StartupWMClass={class}"), String::new()].join("\n")
}

/// What terminals do when the login adds ~/.local/bin but this login started before the folder was there.
pub fn next_login_note(cmd: &str) -> String {
    format!("Terminals find the {cmd} command once you log out and back in, as ~/.local/bin is newer than this login. Until then, \
             type ~/.local/bin/{cmd}.")
}

/// "rpcortex-studio 1.0.0" → "1.0.0".
pub fn version_said(out: &str) -> String {
    out.lines().find_map(|l| l.trim().strip_prefix("rpcortex-studio ")).map(|v| v.trim().trim_start_matches('v').to_string()).unwrap_or_default()
}

pub struct RpcortexStudioRecipe {
    base: RecipeBase,
}

impl RpcortexStudioRecipe {
    pub fn new(host: Host, sources: Arc<Sources>) -> RpcortexStudioRecipe {
        RpcortexStudioRecipe { base: RecipeBase::new(host, sources) }
    }

    fn h(&self) -> &Host {
        &self.base.host
    }

    /// Its folder: the program and the note of which version Orbit put there.
    pub fn dir(&self) -> PathBuf {
        let h = self.h();
        match h.system.as_str() {
            "windows" => h.local_app_data().join("Programs").join("RPCortex Studio"),
            "darwin" => h.local_app_data().join("RPCortex Studio"),
            _ => h.local_app_data().join("rpcortex-studio"),
        }
    }

    pub fn exe(&self) -> PathBuf {
        self.dir().join(if self.h().system == "windows" { "rpcortex-studio.exe" } else { "rpcortex-studio" })
    }

    /// The release file for this computer, or None where there is none (Linux ARM, Intel Macs, Windows on ARM).
    pub fn asset_name(&self) -> Option<String> {
        let h = self.h();
        match (h.system.as_str(), h.arch.as_str()) {
            ("linux", "amd64") => Some("rpcortex-studio-linux-x64".into()),
            ("darwin", "arm64") => Some("rpcortex-studio-macos-arm64".into()),
            ("windows", "amd64") => Some("rpcortex-studio-windows-x64.exe".into()),
            _ => None,
        }
    }

    /// The desktop app's file for this computer, or None where there is none (as for the terminal program).
    pub fn desktop_asset(&self) -> Option<String> {
        let h = self.h();
        match (h.system.as_str(), h.arch.as_str()) {
            ("linux", "amd64") => Some("rpcortex-studio-desktop-linux-x64.AppImage".into()),
            ("darwin", "arm64") => Some("rpcortex-studio-desktop-macos-arm64.tar.gz".into()),
            ("windows", "amd64") => Some("rpcortex-studio-desktop-windows-x64.exe".into()),
            _ => None,
        }
    }

    /// The desktop app's file in this release, when it has one (1.6.0 and later).
    pub fn desktop_in(&self, rel: &Value) -> Option<String> {
        self.desktop_asset().filter(|n| rel["assets"].get(n).is_some())
    }

    /// Where the desktop app goes: in Studio's folder (Linux, Windows), or ~/Applications (macOS).
    pub fn desktop_app(&self) -> PathBuf {
        match self.h().system.as_str() {
            "windows" => self.dir().join("rpc-studio.exe"),
            "darwin" => self.h().home.join("Applications").join("RPC Studio.app"),
            _ => self.dir().join("rpc-studio.AppImage"),
        }
    }

    fn menu_entry_path(&self) -> PathBuf {
        self.h().local_app_data().join("applications").join(format!("{APP_ID}.desktop"))
    }

    fn menu_icon_path(&self) -> PathBuf {
        self.h().local_app_data().join("icons/hicolor/scalable/apps").join(format!("{APP_ID}.svg"))
    }

    fn app_shortcut_path(&self) -> PathBuf {
        self.h().start_menu().join("RPC Studio.lnk")
    }

    /// What the desktop app puts outside Studio's folder on this system (noted in orbit-install.json).
    pub fn outside(&self) -> Vec<PathBuf> {
        match self.h().system.as_str() {
            "windows" => vec![self.app_shortcut_path()],
            "darwin" => vec![self.desktop_app()],
            _ => vec![self.menu_entry_path(), self.menu_icon_path()],
        }
    }

    /// Orbit's note of what it installed (empty when there is none).
    fn marker(&self) -> Value {
        std::fs::read_to_string(self.dir().join(MARKER)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null)
    }

    /// The files outside Studio's folder that Orbit's note says it put there: only ones this recipe would put there
    /// (the note never makes Orbit remove anything else).
    fn ours_outside(&self) -> Vec<PathBuf> {
        let mine = self.outside();
        self.marker()["outside"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).map(PathBuf::from)
            .filter(|p| mine.contains(p)).collect()).unwrap_or_default()
    }

    /// The commands in ~/.local/bin (Linux and macOS): rpcortex-studio, and rpc when chosen.
    fn links(&self) -> Vec<PathBuf> {
        let b = self.h().bin_dir();
        vec![b.join("rpcortex-studio"), b.join("rpc")]
    }

    fn shortcut_path(&self) -> PathBuf {
        self.h().start_menu().join("RPCortex Studio.lnk")
    }

    /// Its settings (theme, account and so on, shared by both forms): rpc-tui/config.json in the system's settings folder.
    pub fn config_dir(&self) -> PathBuf {
        self.h().config_home().join("rpc-tui")
    }

    fn written_version(&self) -> String {
        self.marker()["version"].as_str().unwrap_or("").to_string()
    }

    /// Whether Orbit put the desktop app here (its note says so, and it's there).
    pub fn has_desktop(&self) -> bool {
        self.marker()["desktop"].as_str().is_some_and(|n| !n.is_empty()) && util::exists(&self.desktop_app())
    }

    /// Linux: whether this user may open the board's serial port. With a board plugged in, its port is tried itself
    /// (some desktops give the logged-in user access without the group); without one, membership of the serial group.
    fn serial_access(&self) -> (bool, &'static str) {
        let group = serial_group(&std::fs::read_to_string("/etc/group").unwrap_or_default());
        if std::path::Path::new(RULE_PATH).is_file() {
            return (true, group);
        }
        let ports: Vec<PathBuf> = std::fs::read_dir("/dev").map(|r| r.flatten().map(|e| e.path())
            .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("ttyACM")).unwrap_or(false)).collect()).unwrap_or_default();
        if !ports.is_empty() {
            return (ports.iter().any(|p| can_read_write(p)), group);
        }
        let (rc, out) = self.h().probe(&["id".into(), "-nG".into()]);
        (rc == 0 && out.split_whitespace().any(|g| g == group), group)
    }

    /// Linux and macOS: whether terminals find its commands in ~/.local/bin, and the profile that would add it there.
    fn path(&self) -> Option<userpath::Found> {
        (self.h().system != "windows").then(|| userpath::look(self.h()))
    }

    /// Add the line that puts ~/.local/bin on the PATH to the login shell's profile, unless it's there already. A
    /// profile that is a link (a dotfiles folder) is changed where it lives. Never fails the install: when it can't,
    /// the last screen says which line to add.
    fn add_to_path(&self, s: &mut Session, file: &std::path::Path) {
        let target = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
        let text = match std::fs::read_to_string(&target) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return s.log(&format!("Couldn't read {}: {e}", target.display())),
        };
        let Some(new) = userpath::with_line(&text, userpath::is_fish(file)) else {
            return s.log(&format!("{} already puts ~/.local/bin on the PATH", file.display()));
        };
        #[cfg(unix)]
        let mode = std::fs::metadata(&target).ok().map(|m| std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o7777);
        #[cfg(not(unix))]
        let mode = None;
        match s.write_file(&target, &new, mode) {
            Ok(()) => {
                s.vars.insert("pathAdded".into(), json!(sv(file)));
            }
            Err(e) => s.log(&e.to_string()),
        }
    }

    /// The last screen's word on the commands (Linux and macOS): (what to know, a line to add or "").
    fn path_note(&self, sess: &Session, opts: &Map<String, Value>) -> Option<(String, String)> {
        if self.h().system == "windows" {
            return None;
        }
        let cmd = if opts.get("rpc").and_then(|v| v.as_bool()).unwrap_or(true) { "rpc" } else { "rpcortex-studio" };
        let home = &self.h().home;
        let added = sess.var_str("pathAdded");
        if !added.is_empty() {
            let file = userpath::tilde(std::path::Path::new(&added), home);
            return Some((format!("Orbit added ~/.local/bin to your PATH in {file}. Log out and back in, or open a new login shell, \
                                  and terminals find the {cmd} command."), String::new()));
        }
        crate::host::forget_login_path(); // the folder may be new: the login shell may say otherwise now
        let found = self.path()?;
        match found.state {
            State::OnPath => None,
            State::NextLogin => Some((next_login_note(cmd), String::new())),
            State::Missing => Some((format!("Terminals won't find the {cmd} command until ~/.local/bin is on your PATH. Add this line to \
                                             {}, then log out and back in:", userpath::tilde(&found.profile, home)),
                                    userpath::manual_line(found.fish()).to_string())),
        }
    }

    // ---- steps -----------------------------------------------------------------------------------
    fn find(&self, s: &mut Session) -> Res<bool> {
        let name = self.asset_name().ok_or_else(|| failed("RPCortex Studio has no program for this computer.", ""))?;
        let rel = s.release_with(REPO, &|r| r["assets"].get(&name).is_some())?;
        s.asset(&rel, SUMS, REPO)?;
        // the desktop app when the release has it (1.6.0 on); before that, the terminal program alone, as always
        let desktop = self.desktop_in(&rel);
        if let Some(d) = &desktop {
            s.asset(&rel, d, REPO)?;
        }
        s.detail(rel["tag"].as_str().unwrap_or(""));
        s.vars.insert("desktop".into(), json!(desktop));
        s.vars.insert("rel".into(), rel);
        Ok(true)
    }

    fn download(&self, s: &mut Session) -> Res<bool> {
        let rel = s.vars["rel"].clone();
        let name = self.asset_name().unwrap_or_default();
        let f = s.download(&rel, &name, REPO, None)?;
        let desktop = s.var_str("desktop");
        if !desktop.is_empty() {
            let d = s.download(&rel, &desktop, REPO, None)?;
            s.vars.insert("desktopFile".into(), json!(sv(&d)));
        }
        let sums = s.fetch_text(&rel, SUMS, REPO)?;
        s.vars.insert("file".into(), json!(sv(&f)));
        s.vars.insert("sums".into(), json!(sums));
        Ok(true)
    }

    fn verify(&self, s: &mut Session) -> Res<bool> {
        let (file, sums) = (PathBuf::from(s.var_str("file")), s.var_str("sums"));
        s.verify(&file, &sums, &self.asset_name().unwrap_or_default())?;
        let desktop = s.var_str("desktop");
        if !desktop.is_empty() {
            s.verify(&PathBuf::from(s.var_str("desktopFile")), &sums, &desktop)?;
        }
        Ok(true)
    }

    fn put(&self, s: &mut Session) -> Res<bool> {
        let windows = self.h().system == "windows";
        let busy = |e: util::Error| match e {
            util::Error::Failed(m, _) if windows => failed(m, "If RPC Studio or RPCortex Studio is open, close it, then try again."),
            e => e,
        };
        let before = self.ours_outside();
        s.place(&PathBuf::from(s.var_str("file")), &self.exe()).map_err(busy)?;
        let desktop = s.var_str("desktop");
        let mut outside: Vec<PathBuf> = vec![];
        if desktop.is_empty() {
            // a release without the desktop app: one an earlier install put here goes, so nothing is left behind
            let mut old = before;
            if self.h().system != "darwin" {
                old.push(self.desktop_app());
            }
            s.remove(&old)?;
        } else if self.h().system == "darwin" {
            let unpacked = s.extract(&PathBuf::from(s.var_str("desktopFile")))?;
            let app = unpacked.join("RPC Studio.app");
            if !s.dry_run && !app.join("Contents").join("MacOS").is_dir() {
                return Err(failed(format!("{desktop} doesn't contain RPC Studio.app."), "The release may be incomplete; try again later."));
            }
            s.replace_dir(&app, &self.desktop_app())?;
            outside.push(self.desktop_app());
        } else {
            s.place(&PathBuf::from(s.var_str("desktopFile")), &self.desktop_app()).map_err(busy)?;
            outside = self.outside();
        }
        let v = s.vars["rel"]["tag"].as_str().unwrap_or("").trim_start_matches(['v', 'V']).to_string();
        let note = json!({"version": v, "file": self.asset_name(), "desktop": if desktop.is_empty() { Value::Null } else { json!(desktop) },
                          "outside": outside.iter().map(|p| sv(p)).collect::<Vec<_>>()});
        s.write_file(&self.dir().join(MARKER), &note.to_string(), None)?;
        Ok(true)
    }

    /// Linux and macOS: the commands (links, only over links or nothing), and on Linux the desktop app's apps-menu
    /// entry and icon. Windows: a Start-menu entry, RPC Studio (the desktop app) when it's here, else RPCortex Studio.
    fn commands(&self, s: &mut Session) -> Res<bool> {
        let h = self.h();
        let desktop = !s.var_str("desktop").is_empty();
        if h.system == "windows" {
            let (link, target) = if desktop { (self.app_shortcut_path(), self.desktop_app()) } else { (self.shortcut_path(), self.exe()) };
            let ps = |x: &str| format!("'{}'", x.replace('\'', "''"));
            let script = format!("New-Item -ItemType Directory -Force -Path {} | Out-Null;$s=(New-Object -ComObject WScript.Shell).CreateShortcut({});\
                                  $s.TargetPath={};$s.WorkingDirectory={};$s.Description='Control an RPCortex device';$s.Save()",
                                 ps(&sv(link.parent().unwrap())), ps(&sv(&link)), ps(&sv(&target)), ps(&sv(&self.dir())));
            s.run(&[h.tool("powershell"), "-NoProfile".into(), "-NonInteractive".into(), "-ExecutionPolicy".into(), "Bypass".into(),
                    "-Command".into(), script], &[0], false, Some("Couldn't add RPCortex Studio to the Start menu."), "")?;
            if desktop {
                s.remove(&[self.shortcut_path()])?; // one entry: the terminal program's goes
            }
            return Ok(true);
        }
        if desktop && h.system == "linux" {
            s.write_file(&self.menu_icon_path(), &menu_icon(), None)?;
            let v = s.vars["rel"]["tag"].as_str().unwrap_or("").to_string();
            s.write_file(&self.menu_entry_path(), &menu_entry(&sv(&self.desktop_app()), APP_ID, wm_class(&v)), None)?;
        }
        let [studio, rpc] = [self.links()[0].clone(), self.links()[1].clone()];
        s.symlink(&self.exe(), &studio)?;
        if s.opt_bool("rpc", true) {
            s.symlink(&self.exe(), &rpc)?;
        } else if std::fs::read_link(&rpc).map(|t| t == self.exe()).unwrap_or(false) {
            s.remove(&[rpc])?; // turned off: only Orbit's own link goes
        }
        if s.opt_bool("path", false) {
            // offered only when nothing adds ~/.local/bin; the profile's text is looked at again before it changes
            self.add_to_path(s, &self.h().profile_file());
        }
        Ok(true)
    }

    /// Linux, when chosen and needed: the udev rule (see the top of this file). Not having it doesn't stop the install.
    fn access(&self, s: &mut Session) -> Res<bool> {
        let (ok, group) = self.serial_access();
        if self.h().system != "linux" || ok || !s.opt_bool("serial", true) {
            return Ok(false);
        }
        let script = format!("printf '%s' \"$1\" > {RULE_PATH} && udevadm control --reload-rules && udevadm trigger --subsystem-match=tty");
        let argv = vec!["sh".to_string(), "-c".into(), script, "sh".into(), rule_text(group)];
        let done = || std::path::Path::new(RULE_PATH).is_file();
        match s.admin(&argv, "let you open the board's port", Some(&done), "") {
            Ok(_) => s.detail("added"),
            Err(crate::util::Error::Cancelled) => return Err(crate::util::Error::Cancelled),
            Err(e) => s.log(&format!("The board's port wasn't allowed ({e}). Install again to try once more.")),
        }
        Ok(true)
    }

    /// The program runs and says its version (it never opens a serial port for that).
    fn check(&self, s: &mut Session) -> Res<bool> {
        if s.dry_run {
            s.log("dry run: would run rpcortex-studio --version");
            return Ok(true);
        }
        let (_, out) = s.run(&[sv(&self.exe()), "--version".into()], &[0], false, Some("RPCortex Studio didn't start."),
                             "Its download may be damaged: install it again.")?;
        s.detail(&format!("version {}", version_said(&out)));
        Ok(true)
    }

    fn remove_files(&self, s: &mut Session) -> Res<bool> {
        // what lives outside the folder is read from Orbit's note before the folder (and the note) goes
        let mut paths = vec![self.dir(), self.shortcut_path()];
        paths.extend(self.ours_outside());
        for l in self.links() {
            // only links to this program (never someone else's rpc)
            if std::fs::read_link(&l).map(|t| t == self.exe()).unwrap_or(false) {
                paths.push(l);
            }
        }
        if s.opt_bool("purge", false) {
            paths.push(self.config_dir());
        }
        // Windows: a copy that is still closing (just opened, or asked its version) keeps its file for a moment
        let mut tries = 0;
        loop {
            match s.remove(&paths) {
                Ok(()) => break,
                Err(crate::util::Error::Cancelled) => return Err(crate::util::Error::Cancelled),
                Err(e) if tries >= 10 || self.h().system != "windows" => {
                    return Err(failed(e.to_string(), "If RPC Studio or RPCortex Studio is open, close it, then try again."));
                }
                Err(_) => {
                    tries += 1;
                    s.sleep(1.0)?;
                }
            }
        }
        self.forget();
        Ok(true)
    }
}

impl Recipe for RpcortexStudioRecipe {
    fn base(&self) -> &RecipeBase {
        &self.base
    }
    fn id(&self) -> &str {
        "rpcortex-studio"
    }
    fn name(&self) -> &str {
        "RPCortex Studio"
    }
    fn repo(&self) -> &str {
        REPO
    }
    fn blurb(&self) -> &str {
        "Control an RPCortex device from your computer: files, packages, firmware, logs and a terminal, over USB serial"
    }
    fn glyph(&self) -> &str {
        "RC"
    }
    fn color(&self) -> &str {
        "#2dd4be"
    }

    fn platform(&self, system: &str) -> (String, String) {
        match system {
            "linux" => ("full".into(), "Linux on x86-64.".into()),
            "windows" => ("full".into(), "Windows 10 and 11 on x86-64 (its desktop app uses WebView2, which they have).".into()),
            "darwin" => ("full".into(), "Macs with Apple chips (no Intel build).".into()),
            _ => ("none".into(), "RPCortex Studio isn't available on this system.".into()),
        }
    }

    fn support(&self) -> Value {
        if self.asset_name().is_none() && ["linux", "darwin", "windows"].contains(&self.h().system.as_str()) {
            let why = match self.h().system.as_str() {
                "darwin" => "RPCortex Studio's Mac program is for Apple chips only.",
                _ => "RPCortex Studio's program is for x86-64 processors only on this system.",
            };
            return json!({"level": "none", "note": why});
        }
        let (level, note) = self.platform(&self.h().system);
        json!({"level": level, "note": note})
    }

    fn wants(&self, rel: &Value) -> bool {
        self.asset_name().map(|n| rel["assets"].get(&n).is_some()).unwrap_or(false)
    }

    fn detect(&self) -> Value {
        if !self.exe().is_file() {
            return json!({"installed": false, "version": "", "where": "", "how": ""});
        }
        // Orbit's own note of what it installed; the program is asked only without one (it runs while asked, and on
        // Windows a running program can't be replaced or removed, so it isn't asked at every look)
        let mut v = self.written_version();
        if v.is_empty() {
            let (rc, out) = self.h().probe(&[sv(&self.exe()), "--version".into()]);
            if rc == 0 {
                v = version_said(&out);
            }
        }
        let how = if self.has_desktop() { "its desktop app and terminal program" } else { "its ready-made program" };
        json!({"installed": true, "version": v, "where": sv(&self.dir()), "how": how})
    }

    fn requirements(&self, op: &str) -> Vec<Value> {
        if op != "install" {
            return vec![];
        }
        let mut out = vec![need("A board running RPCortex v2, on a USB cable", true, "", false,
                                "Needed to use it, not to install it. Close other programs that use the board's port first (PuTTY, screen, the browser tool).")];
        if self.h().system == "linux" {
            let (ok, group) = self.serial_access();
            out.push(need("Access to the board's USB serial port", ok,
                          &format!("Orbit can allow it for you: see “Let it open the board” in the next step. Or run `sudo usermod -aG {group} $USER`, \
                                    then log out and back in."),
                          false, ""));
            // an AppImage mounts itself with FUSE: without it, the desktop app doesn't start (the terminal one does).
            // Not asked when the release Orbit would install is known to come without the desktop app.
            let latest = self.base.sources.cached_with(REPO, &|r| self.wants(r));
            let desktop = latest.map(|r| self.desktop_in(&r).is_some()).unwrap_or(true);
            if desktop {
                let fuse = self.h().which("fusermount3").is_some() || self.h().which("fusermount").is_some();
                out.push(need("FUSE, to start the desktop app (an AppImage)", fuse,
                              "Install your system's FUSE package (fuse3 on most). Without it, RPC Studio's window won't open; the terminal program works anyway.",
                              false, ""));
            }
        }
        out
    }

    fn options(&self, op: &str) -> Vec<Value> {
        if op == "uninstall" {
            return vec![option("purge", "Also delete its settings", "bool", json!(false),
                               &format!("Its settings (theme, account and so on) are in {}. Leave this off to keep them.", self.config_dir().display()))];
        }
        if self.h().system == "windows" {
            return vec![];
        }
        let mut out = vec![];
        if self.h().system == "linux" && !self.serial_access().0 {
            out.push(option("serial", "Let it open the board", "bool", json!(true),
                            &format!("Adds a rule for RPCortex boards ({RULE_PATH}) so you can open their port at once, without logging out. \
                                      As the administrator: the system asks for your password first.")));
        }
        out.push(option("rpc", "Also the rpc command", "bool", json!(true),
                        "The same program under the name rpc, the command-line tool (`rpc exec \"ver\"` …). Never replaces an rpc that isn't RPCortex Studio's."));
        // only when nothing puts ~/.local/bin on the PATH that terminals get (a profile that adds it isn't touched)
        if let Some(found) = self.path().filter(|f| f.state == State::Missing) {
            let file = userpath::tilde(&found.profile, &self.h().home);
            out.push(option("path", "Put ~/.local/bin on your PATH", "bool", json!(true),
                            &format!("Terminals won't find its commands until ~/.local/bin is on your PATH. Orbit adds one line for it to {file}.")));
        }
        out
    }

    fn needs_admin(&self, op: &str) -> Value {
        json!(op == "install" && self.h().system == "linux" && !self.serial_access().0)
    }

    fn assets(&self, rel: &Value) -> Vec<String> {
        let Some(n) = self.asset_name() else { return vec![] };
        let mut out = vec![n];
        out.extend(self.desktop_in(rel));
        out.push(SUMS.into());
        out
    }

    fn summary(&self, op: &str, opts: &Map<String, Value>, rel: Option<&Value>) -> Vec<String> {
        let purge = opts.get("purge").and_then(|v| v.as_bool()).unwrap_or(false);
        if op == "uninstall" {
            let mut out = vec![format!("Remove {} and its commands or Start-menu entry", self.dir().display())];
            if self.ours_outside().contains(&self.desktop_app()) {
                out.push(format!("Remove RPC Studio from {}", self.h().home.join("Applications").display()));
            } else if !self.ours_outside().is_empty() && self.h().system == "linux" {
                out.push("Remove RPC Studio from your apps menu".into());
            }
            out.push(
                if purge { format!("Delete its settings ({})", self.config_dir().display()) }
                else { format!("Keep its settings ({})", self.config_dir().display()) });
            return out;
        }
        let v = rel.and_then(|r| r["tag"].as_str()).unwrap_or("the latest release");
        let system = self.h().system.as_str();
        let desktop = rel.and_then(|r| self.desktop_in(r));
        let mut out = vec![];
        if let Some(d) = &desktop {
            out.push(format!("Download RPCortex Studio {v} from GitHub, the desktop app ({d}) and the terminal program ({}), and check them \
                              against the release's checksums", self.asset_name().unwrap_or_default()));
            if system == "darwin" {
                out.push(format!("Put RPC Studio in {} and the terminal program in {} (just for you, no administrator needed)",
                                 self.h().home.join("Applications").display(), self.dir().display()));
            } else {
                out.push(format!("Put them in {} (just for you, no administrator needed)", self.dir().display()));
            }
            match system {
                "windows" => out.push("Add RPC Studio to the Start menu".into()),
                "linux" => out.push("Add RPC Studio to your apps menu".into()),
                _ => {}
            }
        } else {
            out.push(format!("Download RPCortex Studio {v} ({}) from GitHub and check it against the release's checksums", self.asset_name().unwrap_or_default()));
            out.push(format!("Put it in {} (just for you, no administrator needed)", self.dir().display()));
        }
        if system == "windows" {
            if desktop.is_none() {
                out.push("Add RPCortex Studio to the Start menu".into());
            }
        } else if opts.get("rpc").and_then(|v| v.as_bool()).unwrap_or(true) {
            out.push("Add the rpcortex-studio and rpc commands (in ~/.local/bin)".into());
        } else {
            out.push("Add the rpcortex-studio command (in ~/.local/bin)".into());
        }
        if opts.get("path").and_then(|v| v.as_bool()).unwrap_or(false) {
            let file = userpath::tilde(&self.h().profile_file(), &self.h().home);
            out.push(format!("Put ~/.local/bin on your PATH: one line in {file}"));
        }
        if system == "linux" && !self.serial_access().0 && opts.get("serial").and_then(|v| v.as_bool()).unwrap_or(true) {
            out.push("Let you open the board's port: add a udev rule, as the administrator (the system asks for your password first)".into());
        }
        out.push("Check that the terminal program starts and says its version".into());
        out
    }

    fn steps(self: Arc<Self>, op: &str, _opts: &Map<String, Value>) -> Vec<StepDef> {
        let me = |f: fn(&RpcortexStudioRecipe, &mut Session) -> Res<bool>| {
            let r = self.clone();
            move |s: &mut Session| f(&r, s)
        };
        if op == "uninstall" {
            return vec![step("remove", "Remove its files", 1.0, me(Self::remove_files))];
        }
        vec![
            step("find", "Find the latest release", 0.5, me(Self::find)),
            step("download", "Download", 4.0, me(Self::download)),
            step("verify", "Check the download", 0.5, me(Self::verify)),
            step("put", "Put it in its folder", 0.5, me(Self::put)),
            step("commands", match self.h().system.as_str() {
                "windows" => "Add it to the Start menu",
                "linux" => "Add its commands and menu entry",
                _ => "Add its commands",
            }, 0.5, me(Self::commands)),
            step("access", "Let it open the board", 0.5, me(Self::access)),
            step("check", "Check that it starts", 0.5, me(Self::check)),
        ]
    }

    fn finish(&self, sess: &Session, op: &str, opts: &Map<String, Value>) -> Value {
        if op == "uninstall" {
            let purge = opts.get("purge").and_then(|v| v.as_bool()).unwrap_or(false);
            return json!({"headline": "RPCortex Studio is removed.", "body": if purge { "Its settings are gone too." } else { "Its settings are kept." }, "next": []});
        }
        let first = !sess.vars.get("before").and_then(|b| b["installed"].as_bool()).unwrap_or(false);
        let body = if sess.var_str("desktop").is_empty() {
            "Plug in your RPCortex board, then open RPCortex Studio: it finds the board by itself. It opens in a terminal (80×24 or larger)."
        } else {
            "Plug in your RPCortex board, then open RPC Studio: it finds the board by itself and opens in a window of its own."
        };
        let next = vec![json!({"id": "app", "label": "open in orbit", "kind": "app", "app": self.id(), "primary": true})];
        let mut out = json!({"headline": if first { "RPCortex Studio is installed." } else { "RPCortex Studio is updated." }, "body": body, "next": next});
        if let Some((note, code)) = self.path_note(sess, opts) {
            out["note"] = json!(note);
            out["code"] = json!(code);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(system: &str, arch: &str) -> Host {
        let mut h = Host::real();
        h.system = system.into();
        h.arch = arch.into();
        h.home = PathBuf::from("/home/u");
        h.env.clear();
        h.login_path = Some("/usr/bin:/bin".into()); // never the real login shell
        h
    }

    // The PATH is looked at on Linux and macOS only: these run there (a Windows folder has a colon in it).

    /// A Linux computer with a scratch home folder, a shell, and the PATH of this session and of a fresh login.
    #[cfg(unix)]
    fn scratch(shell: &str, session: &str, login: &str) -> (RpcortexStudioRecipe, PathBuf) {
        let home = std::env::temp_dir().join(format!("orbit-studio-path-{}", crate::util::new_id()));
        std::fs::create_dir_all(&home).unwrap();
        let mut h = host("linux", "amd64");
        h.home = home.clone();
        let bin = home.join(".local/bin").display().to_string();
        let fill = |p: &str| p.replace("BIN", &bin);
        h.env.insert("SHELL".into(), shell.into());
        h.env.insert("PATH".into(), fill(session));
        h.login_path = Some(fill(login));
        (RpcortexStudioRecipe::new(h, Arc::new(Sources::github())), home)
    }

    #[cfg(unix)]
    const DEBIAN: &str = "if [ -d \"$HOME/.local/bin\" ] ; then\n    PATH=\"$HOME/.local/bin:$PATH\"\nfi\n";

    #[cfg(unix)]
    fn opts(kv: &[(&str, bool)]) -> Map<String, Value> {
        kv.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()
    }

    #[test]
    #[cfg(unix)]
    fn the_path_option_is_offered_only_when_nothing_adds_it() {
        let offered = |r: &RpcortexStudioRecipe| r.options("install").into_iter().find(|o| o["key"] == "path");
        // nothing adds it: offered, on, naming the file
        let (r, home) = scratch("/bin/bash", "/usr/bin:/bin", "/usr/bin:/bin");
        let o = offered(&r).expect("offered");
        assert_eq!(o["value"], true);
        assert!(o["help"].as_str().unwrap().contains("~/.profile"), "{o}");
        let on = r.summary("install", &opts(&[("path", true)]), None).join("\n");
        assert!(on.contains("Put ~/.local/bin on your PATH: one line in ~/.profile"), "{on}");
        let off = r.summary("install", &opts(&[("path", false)]), None).join("\n");
        assert!(!off.contains("PATH"), "{off}");
        // bash reads ~/.bash_profile first when there is one
        std::fs::write(home.join(".bash_profile"), "export EDITOR=vi\n").unwrap();
        assert!(offered(&r).unwrap()["help"].as_str().unwrap().contains("~/.bash_profile"));
        assert!(r.options("uninstall").iter().all(|o| o["key"] != "path"));
        // the profile adds it (Debian's stock one), even before the folder exists: not offered
        std::fs::write(home.join(".bash_profile"), DEBIAN).unwrap();
        assert!(offered(&r).is_none());
        std::fs::remove_dir_all(&home).unwrap();
        // on the PATH already
        let (r, home) = scratch("/usr/bin/zsh", "BIN:/usr/bin", "/usr/bin:BIN/");
        assert!(offered(&r).is_none());
        std::fs::remove_dir_all(&home).unwrap();
        // the login shell decides, not Orbit's own PATH
        let (r, home) = scratch("/usr/bin/zsh", "BIN:/usr/bin", "/usr/bin");
        assert!(offered(&r).unwrap()["help"].as_str().unwrap().contains("~/.zprofile"));
        std::fs::remove_dir_all(&home).unwrap();
        // Windows has no commands in ~/.local/bin
        assert!(RpcortexStudioRecipe::new(host("windows", "amd64"), Arc::new(Sources::github())).options("install").is_empty());
    }

    #[test]
    #[cfg(unix)]
    fn the_last_screen_says_what_terminals_find() {
        let note = |r: &RpcortexStudioRecipe, s: &Session, o: &Map<String, Value>| {
            let f = r.finish(s, "install", o);
            (f["note"].as_str().unwrap_or("").to_string(), f["code"].as_str().unwrap_or("").to_string())
        };
        // on the PATH: nothing to say
        let (r, home) = scratch("/bin/bash", "/usr/bin:BIN", "BIN:/usr/bin");
        let s = Session::for_test(r.h().clone(), false);
        assert_eq!(note(&r, &s, &Map::new()), (String::new(), String::new()));
        std::fs::remove_dir_all(&home).unwrap();
        // the login adds it, but this one started before the folder existed
        let (r, home) = scratch("/bin/bash", "/usr/bin", "BIN:/usr/bin");
        std::fs::write(home.join(".profile"), DEBIAN).unwrap();
        let s = Session::for_test(r.h().clone(), false);
        let (n, code) = note(&r, &s, &Map::new());
        assert!(n.contains("rpc command once you log out and back in") && n.contains("~/.local/bin/rpc."), "{n}");
        assert!(code.is_empty());
        std::fs::remove_dir_all(&home).unwrap();
        // nothing adds it and it wasn't chosen: which line, in which file
        let (r, home) = scratch("/bin/bash", "/usr/bin", "/usr/bin");
        let s = Session::for_test(r.h().clone(), false);
        let (n, code) = note(&r, &s, &opts(&[("rpc", false), ("path", false)]));
        assert!(n.contains("the rpcortex-studio command") && n.contains("Add this line to ~/.profile"), "{n}");
        assert_eq!(code, "export PATH=\"$HOME/.local/bin:$PATH\"");
        // Orbit added it
        let mut s = Session::for_test(r.h().clone(), false);
        s.vars.insert("pathAdded".into(), json!(sv(&home.join(".profile"))));
        let (n, code) = note(&r, &s, &opts(&[("path", true)]));
        assert!(n.starts_with("Orbit added ~/.local/bin to your PATH in ~/.profile.") && n.contains("Log out and back in"), "{n}");
        assert!(code.is_empty());
        std::fs::remove_dir_all(&home).unwrap();
        // fish: its own small file, and its own line
        let (r, home) = scratch("/usr/bin/fish", "/usr/bin", "/usr/bin");
        let s = Session::for_test(r.h().clone(), false);
        let (n, code) = note(&r, &s, &Map::new());
        assert!(n.contains("~/.config/fish/conf.d/orbit-local-bin.fish"), "{n}");
        assert_eq!(code, "set -gx PATH $HOME/.local/bin $PATH");
        std::fs::remove_dir_all(&home).unwrap();
        // Windows: nothing
        let w = RpcortexStudioRecipe::new(host("windows", "amd64"), Arc::new(Sources::github()));
        assert!(w.finish(&Session::for_test(w.h().clone(), false), "install", &Map::new()).get("note").is_none());
    }

    #[test]
    #[cfg(unix)]
    fn the_line_goes_into_the_profile_once() {
        let (r, home) = scratch("/bin/bash", "/usr/bin", "/usr/bin");
        let profile = home.join(".profile");
        std::fs::write(&profile, "export EDITOR=vi").unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&profile, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
        // a dry run changes nothing (and the last screen still says what it would have done)
        let mut dry = Session::for_test(r.h().clone(), true);
        r.add_to_path(&mut dry, &profile);
        assert_eq!(std::fs::read_to_string(&profile).unwrap(), "export EDITOR=vi");
        assert_eq!(dry.var_str("pathAdded"), sv(&profile));
        let mut s = Session::for_test(r.h().clone(), false);
        r.add_to_path(&mut s, &profile);
        let once = std::fs::read_to_string(&profile).unwrap();
        assert!(once.starts_with("export EDITOR=vi\n\n# Added by Orbit") && once.ends_with(&format!("{}\n", userpath::POSIX_LINE)), "{once}");
        assert_eq!(s.var_str("pathAdded"), sv(&profile));
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&profile).unwrap().permissions()) & 0o777, 0o600);
        // twice: nothing more
        let mut again = Session::for_test(r.h().clone(), false);
        r.add_to_path(&mut again, &profile);
        assert_eq!(std::fs::read_to_string(&profile).unwrap(), once);
        assert_eq!(again.var_str("pathAdded"), "");
        // and from then on, terminals get it at the next login: the option isn't offered again
        assert!(r.options("install").iter().all(|o| o["key"] != "path"));
        // a profile kept elsewhere and linked (a dotfiles folder) stays a link
        #[cfg(unix)]
        {
            let real = home.join("dotfiles-profile");
            std::fs::write(&real, "umask 022\n").unwrap();
            std::fs::remove_file(&profile).unwrap();
            std::os::unix::fs::symlink(&real, &profile).unwrap();
            r.add_to_path(&mut Session::for_test(r.h().clone(), false), &profile);
            assert!(std::fs::symlink_metadata(&profile).unwrap().file_type().is_symlink());
            assert!(userpath::adds_local_bin(&std::fs::read_to_string(&real).unwrap()));
        }
        // fish's file is made, folder and all
        let fish = home.join(".config/fish/conf.d/orbit-local-bin.fish");
        r.add_to_path(&mut Session::for_test(r.h().clone(), false), &fish);
        assert!(std::fs::read_to_string(&fish).unwrap().ends_with(&format!("{}\n", userpath::FISH_LINE)));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn each_computer_gets_its_own_file_or_none() {
        let r = |s, a| RpcortexStudioRecipe::new(host(s, a), Arc::new(Sources::github()));
        assert_eq!(r("linux", "amd64").asset_name().as_deref(), Some("rpcortex-studio-linux-x64"));
        assert_eq!(r("darwin", "arm64").asset_name().as_deref(), Some("rpcortex-studio-macos-arm64"));
        assert_eq!(r("windows", "amd64").asset_name().as_deref(), Some("rpcortex-studio-windows-x64.exe"));
        assert_eq!(r("linux", "arm64").asset_name(), None);
        assert_eq!(r("darwin", "amd64").support()["level"], "none");
        assert_eq!(r("linux", "amd64").exe(), PathBuf::from("/home/u/.local/share/rpcortex-studio/rpcortex-studio"));
        assert!(r("linux", "amd64").wants(&json!({"assets": {"rpcortex-studio-linux-x64": {}}})));
        assert!(!r("linux", "amd64").wants(&json!({"assets": {"rpcortex-studio-macos-arm64": {}}})));
    }

    fn release(names: &[&str]) -> Value {
        let assets: Map<String, Value> = names.iter().map(|n| (n.to_string(), json!({"size": 1}))).collect();
        json!({"tag": "v1.6.0", "assets": assets})
    }

    const OLD: [&str; 4] = ["rpcortex-studio-linux-x64", "rpcortex-studio-macos-arm64", "rpcortex-studio-windows-x64.exe", "SHA256SUMS"];
    const DESKTOP: [&str; 6] = ["rpcortex-studio-desktop-linux-x64.AppImage", "rpcortex-studio-desktop-linux-x64.deb",
                                "rpcortex-studio-desktop-windows-x64.exe", "rpcortex-studio-desktop-windows-x64-setup.exe",
                                "rpcortex-studio-desktop-macos-arm64.tar.gz", "rpcortex-studio-desktop-macos-arm64.dmg"];

    #[test]
    fn the_desktop_app_comes_with_releases_that_have_it() {
        let r = |s, a| RpcortexStudioRecipe::new(host(s, a), Arc::new(Sources::github()));
        let new = release(&[&OLD[..], &DESKTOP[..]].concat());
        let old = release(&OLD);
        // the portable copy for each computer, never an installer
        assert_eq!(r("linux", "amd64").desktop_in(&new).as_deref(), Some("rpcortex-studio-desktop-linux-x64.AppImage"));
        assert_eq!(r("windows", "amd64").desktop_in(&new).as_deref(), Some("rpcortex-studio-desktop-windows-x64.exe"));
        assert_eq!(r("darwin", "arm64").desktop_in(&new).as_deref(), Some("rpcortex-studio-desktop-macos-arm64.tar.gz"));
        for (s, a) in [("linux", "arm64"), ("darwin", "amd64"), ("windows", "arm64")] {
            assert_eq!(r(s, a).desktop_asset(), None, "{s} {a}");
            assert_eq!(r(s, a).desktop_in(&new), None, "{s} {a}");
        }
        // 1.5.2 and older: the terminal program alone, as before
        for (s, a) in [("linux", "amd64"), ("windows", "amd64"), ("darwin", "arm64")] {
            let x = r(s, a);
            assert_eq!(x.desktop_in(&old), None);
            assert!(x.wants(&old) && x.wants(&new), "{s}: a release is chosen by the terminal program, as before");
            assert_eq!(x.assets(&old), vec![x.asset_name().unwrap(), SUMS.to_string()]);
            assert_eq!(x.assets(&new), vec![x.asset_name().unwrap(), x.desktop_asset().unwrap(), SUMS.to_string()]);
        }
        // a release with only the desktop app for this computer isn't one Orbit can install
        assert!(!r("linux", "amd64").wants(&release(&["rpcortex-studio-desktop-linux-x64.AppImage", "SHA256SUMS"])));
    }

    #[test]
    fn where_the_desktop_app_goes() {
        let r = |s, a| RpcortexStudioRecipe::new(host(s, a), Arc::new(Sources::github()));
        let linux = r("linux", "amd64");
        assert_eq!(linux.desktop_app(), PathBuf::from("/home/u/.local/share/rpcortex-studio/rpc-studio.AppImage"));
        assert_eq!(linux.outside(), vec![PathBuf::from("/home/u/.local/share/applications/app.novalabs.rpcstudio.desktop"),
                                         PathBuf::from("/home/u/.local/share/icons/hicolor/scalable/apps/app.novalabs.rpcstudio.svg")]);
        let mac = r("darwin", "arm64");
        assert_eq!(mac.desktop_app(), PathBuf::from("/home/u/Applications/RPC Studio.app"));
        assert_eq!(mac.outside(), vec![mac.desktop_app()]);
        let win = r("windows", "amd64");
        assert_eq!(win.desktop_app(), win.dir().join("rpc-studio.exe"));
        assert_eq!(win.outside(), vec![win.h().start_menu().join("RPC Studio.lnk")]);
    }

    #[test]
    fn what_orbit_will_do_says_which_form_it_installs() {
        let r = RpcortexStudioRecipe::new(host("linux", "amd64"), Arc::new(Sources::github()));
        let new = release(&[&OLD[..], &DESKTOP[..]].concat());
        let with = r.summary("install", &Map::new(), Some(&new)).join("\n");
        assert!(with.contains("rpcortex-studio-desktop-linux-x64.AppImage") && with.contains("your apps menu"), "{with}");
        let without = r.summary("install", &Map::new(), Some(&release(&OLD))).join("\n");
        assert!(!without.contains("desktop") && !without.contains("apps menu"), "{without}");
        let mac = RpcortexStudioRecipe::new(host("darwin", "arm64"), Arc::new(Sources::github()));
        // Built the way the summary builds it: on Windows, joining adds a backslash.
        let apps = mac.h().home.join("Applications").display().to_string();
        assert!(mac.summary("install", &Map::new(), Some(&new)).iter().any(|l| l.contains(&apps)), "{apps}");
    }

    #[test]
    fn the_menu_entry_opens_the_desktop_app() {
        let e = menu_entry("/home/u/.local/share/rpcortex-studio/rpc-studio.AppImage", APP_ID, wm_class("v1.7.0"));
        let lines: Vec<&str> = e.lines().collect();
        assert_eq!(lines[0], "[Desktop Entry]");
        for l in ["Type=Application", "Name=RPC Studio", "Exec=\"/home/u/.local/share/rpcortex-studio/rpc-studio.AppImage\"",
                  "Icon=app.novalabs.rpcstudio", "Terminal=false", "StartupWMClass=app.novalabs.rpcstudio"] {
            assert!(lines.contains(&l), "{l} in\n{e}");
        }
        assert!(e.ends_with('\n'));
        // the window's class follows the version installed: named after its file up to 1.6.2
        assert_eq!(wm_class("v1.6.2"), "rpc-studio");
        assert_eq!(wm_class("1.6.0"), "rpc-studio");
        assert_eq!(wm_class("v1.6.3"), APP_ID);
        assert_eq!(wm_class("v1.7.0"), APP_ID);
        assert_eq!(wm_class("2.0.0-beta.1"), APP_ID);
        assert_eq!(wm_class(""), APP_ID);
        assert!(menu_entry("/x", APP_ID, wm_class("v1.6.2")).contains("StartupWMClass=rpc-studio\n"));
        // a home folder with a space, or characters the Exec line reserves
        assert_eq!(exec_arg("/home/a b/x.AppImage"), "\"/home/a b/x.AppImage\"");
        assert_eq!(exec_arg("/home/$u/100%/x"), "\"/home/\\\\$u/100%%/x\"");
        assert_eq!(exec_arg("/a\"b"), "\"/a\\\\\"b\"");
        // the icon: Studio's mark on a dark tile, as the app's own icon
        let icon = menu_icon();
        assert!(ICON.contains("viewBox=\"0 0 256 256\""), "the tile is drawn for a 256-unit icon");
        assert!(icon.starts_with("<svg") && icon.contains("<rect width=\"256\" height=\"256\" rx=\"56\" fill=\"#0b1020\"/>"));
        assert!(icon.find("<rect width=\"256\"").unwrap() < icon.find("<polygon").unwrap(), "the tile is under the mark");
    }

    #[test]
    fn linux_asks_for_fuse_for_the_appimage() {
        let fuse_row = |which: &[(&str, &str)]| {
            let mut h = host("linux", "amd64");
            h.which_map = Some(which.iter().map(|(k, v)| (k.to_string(), Some(v.to_string()))).collect());
            let r = RpcortexStudioRecipe::new(h, Arc::new(Sources::github()));
            r.requirements("install").into_iter().find(|n| n["label"].as_str().unwrap_or("").starts_with("FUSE"))
        };
        let missing = fuse_row(&[]).expect("asked");
        assert_eq!((missing["ok"].as_bool(), missing["blocking"].as_bool()), (Some(false), Some(false)), "never blocks the terminal program");
        assert_eq!(fuse_row(&[("fusermount3", "/usr/bin/fusermount3")]).unwrap()["ok"], true);
        assert_eq!(fuse_row(&[("fusermount", "/usr/bin/fusermount")]).unwrap()["ok"], true);
    }

    #[test]
    fn removing_takes_only_what_orbits_note_names() {
        let home = std::env::temp_dir().join(format!("orbit-studio-{}", crate::util::new_id()));
        let mut h = host("linux", "amd64");
        h.home = home.clone();
        let r = RpcortexStudioRecipe::new(h, Arc::new(Sources::github()));
        assert!(r.ours_outside().is_empty() && !r.has_desktop());
        std::fs::create_dir_all(r.dir()).unwrap();
        let entry = r.menu_entry_path();
        // a note naming something that isn't Studio's is ignored
        std::fs::write(r.dir().join(MARKER), json!({"version": "1.6.0", "desktop": "rpcortex-studio-desktop-linux-x64.AppImage",
                                                    "outside": ["/etc/passwd", sv(&entry)]}).to_string()).unwrap();
        assert_eq!(r.ours_outside(), vec![entry]);
        assert!(!r.has_desktop(), "named, but not there");
        std::fs::write(r.desktop_app(), "").unwrap();
        assert!(r.has_desktop());
        assert_eq!(r.written_version(), "1.6.0");
        // a note from before the desktop app (1.5.2)
        std::fs::write(r.dir().join(MARKER), json!({"version": "1.5.2", "file": "rpcortex-studio-linux-x64"}).to_string()).unwrap();
        assert!(r.ours_outside().is_empty() && !r.has_desktop());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn versions_and_serial_groups() {
        assert_eq!(version_said("rpcortex-studio 1.0.0\n"), "1.0.0");
        assert_eq!(version_said("something else"), "");
        assert_eq!(serial_group("root:x:0:\ndialout:x:20:u\n"), "dialout");
        assert_eq!(serial_group("root:x:0:\nuucp:x:14:\n"), "uucp");
        assert_eq!(serial_group(""), "dialout");
        assert_eq!(rule_text("dialout"), "SUBSYSTEM==\"tty\", ATTRS{idVendor}==\"2e8a\", TAG+=\"uaccess\", MODE=\"0660\", GROUP=\"dialout\"\n");
        #[cfg(unix)]
        assert!(!can_read_write(std::path::Path::new("/nonexistent/ttyACM9")));
    }
}
