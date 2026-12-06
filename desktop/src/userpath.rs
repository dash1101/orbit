//! Whether ~/.local/bin, where Orbit links an app's commands on Linux and macOS, is on the PATH that terminals get, and
//! the line that puts it there.
//!
//! Two PATHs are looked at. A fresh login shell's says what terminals get after the next login. Orbit's own, which it
//! got from the desktop session, says what they get now. They differ in a common case: Debian's stock ~/.profile adds
//! ~/.local/bin only if the folder exists at login, so a folder Orbit made after login is missing until the next one.
use crate::host::Host;
use std::path::{Path, PathBuf};

/// What Orbit puts in a POSIX shell's profile (sh, bash, zsh): idempotent, and only when the folder is there.
pub const POSIX_LINE: &str = r#"[ -d "$HOME/.local/bin" ] && case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) PATH="$HOME/.local/bin:$PATH" ;; esac"#;
/// What Orbit puts in fish's conf.d (works on every fish, unlike fish_add_path).
pub const FISH_LINE: &str = r"contains -- $HOME/.local/bin $PATH; or set -gx PATH $HOME/.local/bin $PATH";
/// The comment above it.
const COMMENT: &str = "# Added by Orbit, so terminals find RPCortex Studio's commands (rpcortex-studio, rpc) in ~/.local/bin.";

/// Where ~/.local/bin stands for terminals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Terminals find the commands now.
    OnPath,
    /// The login (or its profile) adds it, but this login started before the folder existed: found after the next one.
    NextLogin,
    /// Nothing adds it.
    Missing,
}

/// The decision, from what was found: the session's PATH has it, a fresh login shell's PATH has it, the profile's text
/// adds it. On a Mac, every new terminal window is a login shell, so the login shell's PATH is what terminals get now.
pub fn state(on_session: bool, on_login: bool, profile_adds: bool, mac: bool) -> State {
    if on_login && (on_session || mac) {
        State::OnPath
    } else if on_login || profile_adds {
        State::NextLogin
    } else {
        State::Missing
    }
}

/// One PATH entry as a folder: "~", "$HOME" and "${HOME}" expanded, trailing slashes dropped.
fn entry(e: &str, home: &Path) -> Option<PathBuf> {
    let e = e.trim();
    let rest = if e == "~" || e == "$HOME" || e == "${HOME}" {
        Some("")
    } else {
        ["~/", "$HOME/", "${HOME}/"].iter().find_map(|p| e.strip_prefix(p))
    };
    let p = match rest {
        Some(r) => home.join(r.trim_end_matches('/')),
        None if e.is_empty() => return None,
        None => PathBuf::from(if e.len() > 1 { e.trim_end_matches('/') } else { e }),
    };
    Some(p)
}

fn same(a: &Path, b: &Path) -> bool {
    let t = |p: &Path| p.to_string_lossy().trim_end_matches('/').to_string();
    t(a) == t(b)
}

/// Whether a PATH (colon-separated) has `dir` in it.
pub fn has_dir(path: &str, dir: &Path, home: &Path) -> bool {
    path.split(':').filter_map(|e| entry(e, home)).any(|p| same(&p, dir))
}

/// The shell's name from $SHELL ("/usr/bin/zsh" → "zsh").
pub fn shell_name(shell: &str) -> String {
    shell.rsplit('/').next().unwrap_or("").to_string()
}

/// The file a login shell reads that Orbit would add the line to. bash reads the first of ~/.bash_profile,
/// ~/.bash_login and ~/.profile; zsh reads $ZDOTDIR/.zprofile (or ~/.zprofile); fish gets a small file of Orbit's in
/// its conf.d; any other shell, ~/.profile.
pub fn profile_for(shell: &str, home: &Path, zdotdir: Option<&Path>, fish_config: &Path, exists: &dyn Fn(&Path) -> bool) -> PathBuf {
    match shell_name(shell).as_str() {
        "bash" => [".bash_profile", ".bash_login"].iter().map(|n| home.join(n)).find(|p| exists(p))
            .unwrap_or_else(|| home.join(".profile")),
        "zsh" => zdotdir.unwrap_or(home).join(".zprofile"),
        "fish" => fish_config.join("fish").join("conf.d").join("orbit-local-bin.fish"),
        _ => home.join(".profile"),
    }
}

pub fn is_fish(file: &Path) -> bool {
    file.extension().is_some_and(|e| e == "fish")
}

/// Whether a profile's text already puts ~/.local/bin on the PATH (a line that isn't a comment, names .local/bin and
/// sets the PATH).
pub fn adds_local_bin(text: &str) -> bool {
    text.lines().map(str::trim).filter(|l| !l.starts_with('#')).any(|l| {
        l.contains(".local/bin") && (l.contains("PATH") || l.contains("fish_add_path"))
    })
}

/// The profile's text with Orbit's line added, or None when it already adds ~/.local/bin (so adding twice changes
/// nothing).
pub fn with_line(text: &str, fish: bool) -> Option<String> {
    if adds_local_bin(text) {
        return None;
    }
    let mut out = text.to_string();
    if !out.is_empty() {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str(COMMENT);
    out.push('\n');
    out.push_str(if fish { FISH_LINE } else { POSIX_LINE });
    out.push('\n');
    Some(out)
}

/// The line to tell a person to add themselves: the plain form, easy to read.
pub fn manual_line(fish: bool) -> &'static str {
    if fish { r"set -gx PATH $HOME/.local/bin $PATH" } else { r#"export PATH="$HOME/.local/bin:$PATH""# }
}

/// A path under the home folder written with ~ (as people write it in a terminal).
pub fn tilde(p: &Path, home: &Path) -> String {
    match p.strip_prefix(home) {
        Ok(rest) if !home.as_os_str().is_empty() => format!("~/{}", rest.to_string_lossy()),
        _ => p.to_string_lossy().into_owned(),
    }
}

/// The PATH printed between markers, so whatever a profile prints around it is ignored.
pub fn between_markers(out: &str) -> Option<String> {
    const M: &str = "@orbit-path@";
    let start = out.find(M)? + M.len();
    let end = out[start..].find(M)? + start;
    Some(out[start..end].to_string())
}

/// What was found on this computer.
pub struct Found {
    pub state: State,
    /// The profile file Orbit would add the line to (or that adds it).
    pub profile: PathBuf,
}

impl Found {
    pub fn fish(&self) -> bool {
        is_fish(&self.profile)
    }
}

/// Look (Linux and macOS): the session's PATH, a fresh login shell's PATH and the profile's text.
pub fn look(h: &Host) -> Found {
    let dir = h.bin_dir();
    let profile = h.profile_file();
    let session = h.env.get("PATH").map(|p| has_dir(p, &dir, &h.home)).unwrap_or(false);
    let login = has_dir(&h.login_path(), &dir, &h.home);
    let adds = std::fs::read_to_string(&profile).map(|t| adds_local_bin(&t)).unwrap_or(false);
    Found { state: state(session, login, adds, h.system == "darwin"), profile }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)] // Linux and macOS only, as the feature
    fn a_path_has_a_folder_however_it_is_written() {
        let (home, dir) = (Path::new("/home/u"), Path::new("/home/u/.local/bin"));
        assert!(has_dir("/usr/bin:/home/u/.local/bin:/bin", dir, home));
        assert!(has_dir("/home/u/.local/bin/", dir, home));
        assert!(has_dir("/usr/bin:~/.local/bin", dir, home));
        assert!(has_dir("$HOME/.local/bin:/usr/bin", dir, home));
        assert!(has_dir("${HOME}/.local/bin//", dir, home));
        assert!(!has_dir("/usr/local/bin:/usr/bin:/bin", dir, home));
        assert!(!has_dir("/home/u/.local/bin2:/home/u/.local", dir, home));
        assert!(!has_dir("", dir, home));
        assert!(!has_dir("::", dir, home));
        assert!(!has_dir("/home/v/.local/bin", dir, home));
    }

    #[test]
    #[cfg(unix)] // Linux and macOS only, as the feature
    fn each_shell_has_its_profile() {
        let home = Path::new("/home/u");
        let cfg = Path::new("/home/u/.config");
        let none = |_: &Path| false;
        assert_eq!(profile_for("/bin/bash", home, None, cfg, &none), home.join(".profile"));
        let bp = home.join(".bash_profile");
        assert_eq!(profile_for("/usr/bin/bash", home, None, cfg, &|p: &Path| p == bp), bp);
        let bl = home.join(".bash_login");
        assert_eq!(profile_for("/bin/bash", home, None, cfg, &|p: &Path| p == bl), bl);
        assert_eq!(profile_for("/usr/bin/zsh", home, None, cfg, &none), home.join(".zprofile"));
        assert_eq!(profile_for("/bin/zsh", home, Some(Path::new("/home/u/.zsh")), cfg, &none), PathBuf::from("/home/u/.zsh/.zprofile"));
        let fish = profile_for("/usr/bin/fish", home, None, cfg, &none);
        assert_eq!(fish, PathBuf::from("/home/u/.config/fish/conf.d/orbit-local-bin.fish"));
        assert!(is_fish(&fish) && !is_fish(&home.join(".profile")));
        for other in ["/bin/sh", "/bin/dash", "/usr/bin/ksh", ""] {
            assert_eq!(profile_for(other, home, None, cfg, &none), home.join(".profile"), "{other}");
        }
    }

    #[test]
    fn a_profile_that_already_adds_it() {
        // Debian's and Ubuntu's stock ~/.profile
        let debian = "# set PATH so it includes user's private bin if it exists\nif [ -d \"$HOME/.local/bin\" ] ; then\n    PATH=\"$HOME/.local/bin:$PATH\"\nfi\n";
        assert!(adds_local_bin(debian));
        assert!(adds_local_bin("export PATH=~/.local/bin:$PATH"));
        assert!(adds_local_bin("fish_add_path ~/.local/bin"));
        assert!(adds_local_bin("set -gx PATH $HOME/.local/bin $PATH"));
        assert!(!adds_local_bin("# PATH=\"$HOME/.local/bin:$PATH\"\n"), "a comment doesn't");
        assert!(!adds_local_bin("if [ -d \"$HOME/.local/bin\" ]; then echo hi; fi"), "naming the folder isn't adding it");
        assert!(!adds_local_bin("PATH=\"$HOME/bin:$PATH\"\n"));
        assert!(!adds_local_bin(""));
        assert!(adds_local_bin(POSIX_LINE) && adds_local_bin(FISH_LINE));
        assert!(adds_local_bin(manual_line(false)) && adds_local_bin(manual_line(true)));
    }

    #[test]
    fn adding_the_line_twice_changes_nothing() {
        let once = with_line("export EDITOR=vi", false).unwrap();
        assert_eq!(once, format!("export EDITOR=vi\n\n{COMMENT}\n{POSIX_LINE}\n"));
        assert_eq!(with_line(&once, false), None);
        assert_eq!(with_line("", false).unwrap(), format!("{COMMENT}\n{POSIX_LINE}\n"));
        assert_eq!(with_line("a\n", false).unwrap(), format!("a\n\n{COMMENT}\n{POSIX_LINE}\n"));
        let fish = with_line("", true).unwrap();
        assert!(fish.ends_with(&format!("{FISH_LINE}\n")));
        assert_eq!(with_line(&fish, true), None);
        assert!(!POSIX_LINE.contains('`') && !FISH_LINE.contains('`'));
    }

    #[test]
    #[cfg(unix)] // Linux and macOS only, as the feature
    fn the_posix_line_works_in_a_shell() {
        // run it twice in sh with a scratch HOME: the folder is added once
        if !Path::new("/bin/sh").exists() {
            return;
        }
        let home = std::env::temp_dir().join(format!("orbit-path-{}", crate::util::new_id()));
        std::fs::create_dir_all(home.join(".local/bin")).unwrap();
        let script = format!("{POSIX_LINE}\n{POSIX_LINE}\nprintf %s \"$PATH\"");
        let out = std::process::Command::new("/bin/sh").arg("-c").arg(&script).env("HOME", &home).env("PATH", "/usr/bin:/bin")
            .output().unwrap();
        let path = String::from_utf8_lossy(&out.stdout).to_string();
        assert_eq!(path, format!("{}/.local/bin:/usr/bin:/bin", home.display()));
        // without the folder, nothing is added
        std::fs::remove_dir_all(home.join(".local")).unwrap();
        let out = std::process::Command::new("/bin/sh").arg("-c").arg(&script).env("HOME", &home).env("PATH", "/usr/bin:/bin")
            .output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "/usr/bin:/bin");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn what_terminals_get() {
        // (session, login, profile adds it, mac)
        assert_eq!(state(true, true, false, false), State::OnPath);
        assert_eq!(state(false, true, true, false), State::NextLogin, "Debian: the folder came after this login");
        assert_eq!(state(false, true, false, false), State::NextLogin);
        assert_eq!(state(false, false, true, false), State::NextLogin, "before install: the folder isn't there yet");
        assert_eq!(state(false, false, false, false), State::Missing);
        assert_eq!(state(true, false, false, false), State::Missing, "the login shell decides, not Orbit's own PATH");
        // a Mac's apps never get the login PATH, but every terminal window is a login shell
        assert_eq!(state(false, true, false, true), State::OnPath);
        assert_eq!(state(false, false, true, true), State::NextLogin);
        assert_eq!(state(false, false, false, true), State::Missing);
    }

    #[test]
    #[cfg(unix)] // Linux and macOS only, as the feature
    fn small_things() {
        assert_eq!(shell_name("/usr/bin/zsh"), "zsh");
        assert_eq!(shell_name("bash"), "bash");
        assert_eq!(tilde(Path::new("/home/u/.profile"), Path::new("/home/u")), "~/.profile");
        assert_eq!(tilde(Path::new("/etc/profile"), Path::new("/home/u")), "/etc/profile");
        assert_eq!(between_markers("motd\n@orbit-path@/usr/bin:/bin@orbit-path@\nbye"), Some("/usr/bin:/bin".into()));
        assert_eq!(between_markers("@orbit-path@@orbit-path@"), Some(String::new()));
        assert_eq!(between_markers("no markers"), None);
    }
}
