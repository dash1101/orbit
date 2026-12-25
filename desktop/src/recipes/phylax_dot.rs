//! Dot, Phylax's small cat for the desktop: one program per system (phylax-dot-<linux|macos|windows>-<x64|arm64>[.exe]),
//! checked against the release's SHA256SUMS.
//!
//! The program knows how to install itself for one person, without administrator rights: its `install` puts it in its
//! place with a menu entry, stops a copy that runs, and lets the new one out again when one ran before. So an install and
//! an update are the same here: put the download next to its place and run its `install`. Its `uninstall` takes away
//! everything it wrote. `settings` says how he is doing, one line for each thing. Dot never uses the network: he learns
//! about a new version from nobody, and Orbit is what updates him.
use crate::engine::{Session, Sources};
use crate::host::Host;
use crate::recipe::{need, option, step, Recipe, RecipeBase, StepDef};
use crate::util::Res;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

pub const REPO: &str = "dash1101/phylax-dot";
const SUMS: &str = "SHA256SUMS";

fn sv(p: &std::path::Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Where Dot installs himself.
pub fn exe_in(h: &Host) -> PathBuf {
    match h.system.as_str() {
        "windows" => h.local_app_data().join("Programs").join("Phylax Dot").join("phylax-dot.exe"),
        "darwin" => h.home.join("Applications/Dot.app/Contents/MacOS/phylax-dot"),
        _ => h.home.join(".local/bin/phylax-dot"),
    }
}

/// What `phylax-dot settings` says: "key = value" lines.
pub fn read_settings(out: &str) -> HashMap<String, String> {
    out.lines().take(40).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()
}

pub struct PhylaxDotRecipe {
    base: RecipeBase,
}

impl PhylaxDotRecipe {
    pub fn new(host: Host, sources: Arc<Sources>) -> PhylaxDotRecipe {
        PhylaxDotRecipe { base: RecipeBase::new(host, sources) }
    }

    fn h(&self) -> &Host {
        &self.base.host
    }

    pub fn exe(&self) -> PathBuf {
        exe_in(self.h())
    }

    /// The release file for this computer (Windows on ARM runs the x64 one).
    pub fn asset_name(&self) -> String {
        let h = self.h();
        let cpu = if h.arch == "arm64" { "arm64" } else { "x64" };
        match h.system.as_str() {
            "windows" => "phylax-dot-windows-x64.exe".into(),
            "darwin" => format!("phylax-dot-macos-{cpu}"),
            _ => format!("phylax-dot-linux-{cpu}"),
        }
    }

    fn shortcut_path(&self) -> PathBuf {
        self.h().start_menu().join("Dot.lnk")
    }

    /// Linux: whether this desktop tells programs where the pointer and the windows are (X11 does, and KDE on Wayland).
    fn sees_windows(&self) -> bool {
        let get = |k: &str| self.h().env.get(k).map(|v| v.to_string()).unwrap_or_default();
        let wayland = !get("WAYLAND_DISPLAY").is_empty() || get("XDG_SESSION_TYPE") == "wayland";
        !wayland || get("XDG_CURRENT_DESKTOP").to_uppercase().contains("KDE")
    }

    // ---- steps -----------------------------------------------------------------------------------
    fn find(&self, s: &mut Session) -> Res<bool> {
        let name = self.asset_name();
        let rel = s.release_with(REPO, &|r| r["assets"].get(&name).is_some())?;
        s.asset(&rel, SUMS, REPO)?;
        s.detail(rel["tag"].as_str().unwrap_or(""));
        s.vars.insert("rel".into(), rel);
        Ok(true)
    }

    fn download(&self, s: &mut Session) -> Res<bool> {
        let rel = s.vars["rel"].clone();
        let f = s.download(&rel, &self.asset_name(), REPO, None)?;
        let sums = s.fetch_text(&rel, SUMS, REPO)?;
        s.vars.insert("file".into(), json!(sv(&f)));
        s.vars.insert("sums".into(), json!(sums));
        Ok(true)
    }

    fn verify(&self, s: &mut Session) -> Res<bool> {
        let (file, sums) = (PathBuf::from(s.var_str("file")), s.var_str("sums"));
        s.verify(&file, &sums, &self.asset_name())?;
        Ok(true)
    }

    /// Next to its place first (a temporary folder may not run programs), then it installs itself from there.
    fn put(&self, s: &mut Session) -> Res<bool> {
        let new = self.exe().with_file_name(if self.h().system == "windows" { "phylax-dot-update.exe" } else { "phylax-dot-update" });
        s.place(&PathBuf::from(s.var_str("file")), &new)?;
        let done = s.run(&[sv(&new), "install".into()], &[0], false, Some("Dot couldn't install himself."), "");
        let _ = s.remove(&[new]);
        done?;
        Ok(true)
    }

    fn menu(&self, s: &mut Session) -> Res<bool> {
        let (link, exe) = (self.shortcut_path(), self.exe());
        let ps = |x: &str| format!("'{}'", x.replace('\'', "''"));
        let script = format!("New-Item -ItemType Directory -Force -Path {} | Out-Null;$s=(New-Object -ComObject WScript.Shell).CreateShortcut({});\
                              $s.TargetPath={};$s.Arguments='start';$s.Save()",
                             ps(&sv(link.parent().unwrap())), ps(&sv(&link)), ps(&sv(&exe)));
        s.run(&[self.h().tool("powershell"), "-NoProfile".into(), "-NonInteractive".into(), "-ExecutionPolicy".into(), "Bypass".into(),
                "-Command".into(), script], &[0], false, Some("Couldn't add Dot to the Start menu."), "")?;
        Ok(true)
    }

    fn start(&self, s: &mut Session) -> Res<bool> {
        let exe = sv(&self.exe());
        if s.opt_bool("login", false) {
            s.run(&[exe.clone(), "autostart".into(), "on".into()], &[0], false, None, "")?;
        }
        if !s.opt_bool("start", true) {
            return Ok(false);
        }
        s.run(&[exe, "start".into()], &[0], false, Some("Dot is installed, but he didn't come out."), "Try again from his page in Orbit.")?;
        Ok(true)
    }

    fn remove(&self, s: &mut Session) -> Res<bool> {
        let exe = self.exe();
        s.run(&[sv(&exe), "uninstall".into()], &[0], false, Some("Dot couldn't take himself away."), "")?;
        // Windows can't delete a program that runs, so its last file is left to Orbit
        let mut left = vec![self.shortcut_path(), exe.clone()];
        if self.h().system == "windows" {
            left.extend(exe.parent().map(PathBuf::from));
        }
        s.remove(&left)?;
        self.forget();
        Ok(true)
    }

    fn is_here(&self) -> bool {
        self.installed()["installed"].as_bool().unwrap_or(false)
    }
}

impl Recipe for PhylaxDotRecipe {
    fn base(&self) -> &RecipeBase {
        &self.base
    }
    fn id(&self) -> &str {
        "phylax-dot"
    }
    fn name(&self) -> &str {
        "Dot"
    }
    fn repo(&self) -> &str {
        REPO
    }
    fn blurb(&self) -> &str {
        "A small cat who lives on your desktop: he follows the pointer, sits on your windows and falls asleep"
    }
    fn glyph(&self) -> &str {
        "DO"
    }
    fn color(&self) -> &str {
        "#ee3b3b"
    }

    fn platform(&self, system: &str) -> (String, String) {
        match system {
            "linux" => ("full".into(), "x64 and ARM64. On KDE Plasma and X11 he sits on your windows; on other Wayland desktops he stays at the lower edge of the screen.".into()),
            "windows" => ("full".into(), "Windows 10 and 11.".into()),
            "darwin" => ("full".into(), "Apple Silicon and Intel Macs. He needs no special permission.".into()),
            _ => ("none".into(), "Dot isn't available on this system.".into()),
        }
    }

    fn wants(&self, rel: &Value) -> bool {
        rel["assets"].get(self.asset_name()).is_some()
    }

    fn detect(&self) -> Value {
        let exe = self.exe();
        if !exe.is_file() {
            return json!({"installed": false, "version": "", "where": "", "how": ""});
        }
        let (rc, out) = self.h().probe(&[sv(&exe), "settings".into()]);
        let v = if rc == 0 { read_settings(&out).remove("version").unwrap_or_default() } else { String::new() };
        json!({"installed": true, "version": v, "where": sv(&exe), "how": "his own program"})
    }

    fn requirements(&self, op: &str) -> Vec<Value> {
        if op != "install" || self.h().system != "linux" {
            return vec![];
        }
        vec![need("A desktop that shows him your windows", self.sees_windows(),
                  "This desktop tells no program where the pointer and the windows are. Dot works, but he stays at the lower edge of the screen and can't see full screen programs.",
                  false, "")]
    }

    fn options(&self, op: &str) -> Vec<Value> {
        if op == "uninstall" || self.is_here() {
            return vec![];
        }
        vec![option("start", "Let him out now", "bool", json!(true), ""),
             option("login", "Start with the computer", "bool", json!(false), "You can change this later on his page in Orbit, or in his menu beside the clock.")]
    }

    fn assets(&self, _rel: &Value) -> Vec<String> {
        vec![self.asset_name(), SUMS.into()]
    }

    fn summary(&self, op: &str, opts: &Map<String, Value>, rel: Option<&Value>) -> Vec<String> {
        if op == "uninstall" {
            return vec!["Send Dot away and remove his program, menu entry, settings and start with the computer".into()];
        }
        let v = rel.and_then(|r| r["tag"].as_str()).unwrap_or("the latest release");
        let mut out = vec![format!("Download Dot {v} ({}) from GitHub and check it against the release's checksums", self.asset_name()),
                           format!("Put it at {} (just for you, no administrator needed), with a menu entry", self.exe().display())];
        if self.h().system == "darwin" {
            out[1] = "Put Dot in your Applications folder (just for you, no administrator needed)".into();
        }
        if self.is_here() {
            out.push("If Dot is out, he goes away for a moment and comes back as the new version. His settings are kept".into());
        } else if opts.get("start").and_then(|v| v.as_bool()).unwrap_or(true) {
            out.push("Let him out".into());
        }
        out
    }

    fn steps(self: Arc<Self>, op: &str, _opts: &Map<String, Value>) -> Vec<StepDef> {
        let me = |f: fn(&PhylaxDotRecipe, &mut Session) -> Res<bool>| {
            let r = self.clone();
            move |s: &mut Session| f(&r, s)
        };
        if op == "uninstall" {
            return vec![step("remove", "Remove Dot", 1.0, me(Self::remove))];
        }
        let mut out = vec![
            step("find", "Find the latest release", 0.5, me(Self::find)),
            step("download", "Download", 3.0, me(Self::download)),
            step("verify", "Check the download", 0.5, me(Self::verify)),
            step("put", "Put it in its place", 1.0, me(Self::put)),
        ];
        if self.h().system == "windows" {
            out.push(step("menu", "Add it to the menu", 0.5, me(Self::menu)));
        }
        if !self.is_here() {
            out.push(step("start", "Let him out", 0.5, me(Self::start)));
        }
        out
    }

    fn finish(&self, sess: &Session, op: &str, opts: &Map<String, Value>) -> Value {
        if op == "uninstall" {
            return json!({"headline": "Dot is removed.", "body": "", "next": []});
        }
        if sess.vars.get("before").and_then(|b| b["installed"].as_bool()).unwrap_or(false) {
            return json!({"headline": "Dot is updated.", "body": "His settings are kept.", "next": []});
        }
        let out = opts.get("start").and_then(|v| v.as_bool()).unwrap_or(true);
        json!({"headline": "Dot is installed.", "body": "His menu is the small cat beside the clock.",
               "next": if out { vec![] } else { vec![json!({"id": "start", "label": "let him out", "kind": "program", "argv": [sv(&self.exe()), "start"], "primary": true})] }})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(system: &str, arch: &str, env: &[(&str, &str)]) -> Arc<PhylaxDotRecipe> {
        let mut h = Host::real();
        h.system = system.into();
        h.arch = arch.into();
        h.home = PathBuf::from("/home/nobody-here");
        h.env.clear();
        for (k, v) in env {
            h.env.insert(k.to_string(), v.to_string());
        }
        Arc::new(PhylaxDotRecipe::new(h, Arc::new(Sources::github())))
    }

    #[test]
    fn each_computer_gets_its_own_file() {
        let r = |s, a| rec(s, a, &[]).asset_name();
        assert_eq!(r("linux", "amd64"), "phylax-dot-linux-x64");
        assert_eq!(r("linux", "arm64"), "phylax-dot-linux-arm64");
        assert_eq!(r("darwin", "arm64"), "phylax-dot-macos-arm64");
        assert_eq!(r("darwin", "amd64"), "phylax-dot-macos-x64");
        assert_eq!(r("windows", "amd64"), "phylax-dot-windows-x64.exe");
        assert_eq!(r("windows", "arm64"), "phylax-dot-windows-x64.exe");
        assert!(rec("linux", "arm64", &[]).wants(&json!({"assets": {"phylax-dot-linux-arm64": {}}})));
        assert!(!rec("linux", "arm64", &[]).wants(&json!({"assets": {"phylax-dot-linux-x64": {}}})));
    }

    #[test]
    fn what_he_says_about_himself() {
        let s = read_settings("version = 0.2.0\nstate = later\nminutes = 7\nname = Dot = Dot\nsize = auto\nautostart = off\nnonsense\n");
        assert_eq!((s["version"].as_str(), s["minutes"].as_str(), s["name"].as_str()), ("0.2.0", "7", "Dot = Dot"));
        assert!(!s.contains_key("nonsense") && read_settings("").is_empty());
    }

    #[test]
    fn desktops_that_show_their_windows() {
        let ok = |env: &[(&str, &str)]| rec("linux", "amd64", env).sees_windows();
        assert!(ok(&[("DISPLAY", ":0")]));
        assert!(ok(&[("WAYLAND_DISPLAY", "wayland-0"), ("XDG_CURRENT_DESKTOP", "KDE")]));
        assert!(!ok(&[("WAYLAND_DISPLAY", "wayland-0"), ("XDG_CURRENT_DESKTOP", "ubuntu:GNOME")]));
    }

    #[test]
    fn steps_of_a_first_install_and_a_removal() {
        let ids = |s: &str, op: &str| rec(s, "amd64", &[]).steps(op, &Map::new()).iter().map(|x| x.id).collect::<Vec<_>>();
        assert_eq!(ids("linux", "install"), ["find", "download", "verify", "put", "start"]);
        assert_eq!(ids("windows", "install"), ["find", "download", "verify", "put", "menu", "start"]);
        assert_eq!(ids("linux", "uninstall"), ["remove"]);
    }
}
