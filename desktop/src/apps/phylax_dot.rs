//! Dot on Orbit's side: whether he's out, sending him away and calling him back, and his few settings. Orbit asks and
//! tells the program itself (`phylax-dot settings`, `phylax-dot size 2`): a Dot that is out follows at once.
use super::{field, release_info, with, App, Ctx};
use crate::host::Host;
use crate::recipes::phylax_dot::{exe_in, read_settings, REPO};
use crate::util::{bad, Res};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

pub fn installed() -> bool {
    exe_in(&Host::real()).is_file()
}

/// The words a Dot that is out understands (a colon stands for a space), and what they are called here.
const WORDS: [(&str, &str); 5] = [("come", "call him"), ("yarn", "throw yarn"), ("treat", "give a treat"),
                                   ("later:60", "come back in an hour"), ("stop", "send him away")];

pub struct PhylaxDot {
    ctx: Arc<Ctx>,
}

impl PhylaxDot {
    pub fn new(ctx: Arc<Ctx>) -> PhylaxDot {
        PhylaxDot { ctx }
    }

    fn say(&self, words: &str) -> (i32, String) {
        let mut argv = vec![exe_in(&Host::real()).to_string_lossy().into_owned()];
        argv.extend(words.split(' ').map(String::from));
        // Sent away he first runs off the screen, and his program waits for that
        crate::runner::run_capture(&argv, Duration::from_secs(if words == "stop" { 20 } else { 8 }), true)
    }

    fn read(&self) -> HashMap<String, String> {
        let (rc, out) = self.say("settings");
        if rc == 0 { read_settings(&out) } else { HashMap::new() }
    }
}

/// One changed setting as the words for his program.
fn words_for(key: &str, v: &Value) -> Option<Vec<String>> {
    let w = |a: &str, b: &str| Some(vec![a.to_string(), b.to_string()]);
    match key {
        "size" => v.as_str().filter(|s| ["auto", "1", "1.5", "2"].contains(s)).and_then(|s| w("size", s)),
        "follow" => v.as_str().filter(|s| ["seldom", "often"].contains(s)).and_then(|s| w("follow", s)),
        "autostart" => v.as_bool().and_then(|on| w("autostart", if on { "on" } else { "off" })),
        "name" => v.as_str().map(str::trim).filter(|s| !s.is_empty()).and_then(|s| w("name", s)),
        _ => None,
    }
}

impl App for PhylaxDot {
    fn ctx(&self) -> &Ctx {
        &self.ctx
    }
    fn id(&self) -> String {
        "phylax-dot".into()
    }
    fn name(&self) -> String {
        "Dot".into()
    }
    fn blurb(&self) -> String {
        "A small cat who lives on your desktop: he follows the pointer, sits on your windows and falls asleep".into()
    }
    fn glyph(&self) -> String {
        "DO".into()
    }
    fn color(&self) -> String {
        "#ee3b3b".into()
    }
    fn repo(&self) -> String {
        REPO.into()
    }
    fn homepage(&self) -> String {
        format!("https://github.com/{REPO}")
    }
    fn icon(&self) -> String {
        "phylax-dot.svg".into()
    }
    fn card_actions(&self) -> Vec<Value> {
        vec![json!({"id": "yarn", "label": "throw yarn"}), json!({"id": "treat", "label": "give a treat"})]
    }

    fn status(&self) -> Value {
        let s = self.read();
        let get = |k: &str| s.get(k).cloned().unwrap_or_default();
        let v = get("version");
        let (state, headline) = match get("state").as_str() {
            "here" => ("ok", "Out on your desktop".to_string()),
            "later" => ("off", format!("Away · comes back in {} min", get("minutes"))),
            "away" => ("off", "Away".to_string()),
            _ => ("unknown", "Doesn't answer".to_string()),
        };
        let mut facts = vec![json!(["program", exe_in(&Host::real()).display().to_string()])];
        if !get("name").is_empty() {
            facts.insert(0, json!(["name", get("name")]));
        }
        let mut out = json!({"state": state, "headline": headline, "version": v, "running": state == "ok", "facts": facts});
        if let Some(rel) = release_info(self, &v, false) {
            out["update"] = rel;
        }
        out
    }

    fn settings(&self) -> Vec<Value> {
        let s = self.read();
        let get = |k: &str| s.get(k).cloned().unwrap_or_default();
        let size = get("size");
        let size = if ["1", "1.5", "2"].contains(&size.as_str()) { size } else { "auto".into() };
        // Between small and large there is a sharp size only on some displays, and only he knows; so it's shown when he has it
        let mut sizes = vec![json!(["auto", "fits the display"]), json!(["1", "small"])];
        if size == "1.5" {
            sizes.push(json!(["1.5", "medium"]));
        }
        sizes.push(json!(["2", "large"]));
        let follow = if get("follow") == "often" { "often" } else { "seldom" };
        vec![json!({"title": "Dot", "fields": [
            with(field("size", "Size", "choice", json!(size), "app"),
                 json!({"options": sizes})),
            with(field("follow", "Follows me", "choice", json!(follow), "app"),
                 json!({"options": [["seldom", "now and then"], ["often", "a lot"]]})),
            with(field("name", "Name", "text", json!(get("name")), "app"), json!({"maxLen": 24})),
            field("autostart", "Start with the computer", "bool", json!(get("autostart") == "on"), "app"),
        ]})]
    }

    fn apply_app_settings(&self, patch: Map<String, Value>) -> Res<()> {
        for (k, v) in &patch {
            let words = words_for(k, v).ok_or_else(|| bad("Dot can't take that setting"))?;
            if self.ctx.dry_run() {
                continue;
            }
            let mut argv = vec![exe_in(&Host::real()).to_string_lossy().into_owned()];
            argv.extend(words);
            if crate::runner::run_capture(&argv, Duration::from_secs(8), true).0 != 0 {
                return Err(bad("Dot can't take that setting"));
            }
        }
        Ok(())
    }

    fn actions(&self) -> Vec<Value> {
        let state = self.read().remove("state").unwrap_or_default();
        let mut out = vec![];
        if state == "here" {
            for (id, label) in WORDS {
                out.push(json!({"id": id, "label": label, "group": "Dot"}));
            }
        } else {
            out.push(json!({"id": "start", "label": if state == "later" { "call him back" } else { "let him out" }, "group": "Dot", "primary": true}));
        }
        out.push(json!({"id": "releases", "label": "releases", "group": "open"}));
        out
    }

    fn run_action(&self, action: &str, _args: &Map<String, Value>) -> Res<Value> {
        if action == "releases" {
            return super::open_url(self, &format!("{}/releases", self.homepage()));
        }
        if action != "start" && !WORDS.iter().any(|w| w.0 == action) {
            return Err(bad("unknown action"));
        }
        let words = action.replace(':', " ");
        if self.ctx.dry_run() {
            return Ok(json!({"ok": true, "message": format!("dry run: phylax-dot {words}")}));
        }
        let (rc, out) = self.say(&words);
        if rc != 0 {
            return Err(bad(out.trim().trim_start_matches("phylax-dot: ").chars().take(200).collect::<String>()));
        }
        Ok(json!({"ok": true, "message": "Dot heard you"}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_settings_he_has() {
        assert_eq!(words_for("size", &json!("2")).unwrap(), ["size", "2"]);
        assert_eq!(words_for("autostart", &json!(true)).unwrap(), ["autostart", "on"]);
        assert_eq!(words_for("name", &json!(" Mia May ")).unwrap(), ["name", "Mia May"]);
        assert_eq!(words_for("size", &json!("1.5")).unwrap(), ["size", "1.5"]);
        assert_eq!(words_for("follow", &json!("often")).unwrap(), ["follow", "often"]);
        for (k, v) in [("size", json!("3")), ("follow", json!("always")), ("size", json!("9")), ("size", json!(2)), ("name", json!(" ")), ("autostart", json!("on")), ("away", json!("1"))] {
            assert!(words_for(k, &v).is_none(), "{k} {v}");
        }
    }
}
