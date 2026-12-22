use serde_json::{Map, Value, json};

use crate::mcp::ToolOutput;
use crate::session::{Session, engine};

const DEPTH: usize = 16;

pub(super) struct Standalone<'a> {
    pub(super) session: &'a mut Session,
    pub(super) literal: Option<String>,
}

pub(super) fn declarable(patch: &Value) -> bool {
    patch["net_classes"]["replace"] != true
}

pub(super) fn literal_code(args: &Value) -> Option<String> {
    if args["save"] != true || args["preview"] == true || !args["expected_rules"].is_null() || !args["accept"].is_null() {
        return None;
    }
    let code = args["code"].as_str()?;
    declarable(&literal_patch(code)?).then(|| code.to_owned())
}

pub(super) fn execute(session: &mut Session, args: Value, declare: bool) -> Result<ToolOutput, String> {
    let delta = declare.then(|| engine(session).map(|engine| engine.setup_delta())).transpose()?;
    let mut output = super::local_call(session, "execute", args)?;
    if let Some(before) = delta {
        let mut body: Value = serde_json::from_str(&output.text).map_err(|error| error.to_string())?;
        if body["applied"] == true && let Some(diff) = before(engine(session)?) {
            body["declared_rules"] = json!(diff);
            output.text = body.to_string();
        }
    }
    Ok(output)
}

fn literal_patch(code: &str) -> Option<Value> {
    let mut source = Literal { rest: code };
    source.space();
    let after = source.rest.strip_prefix("return")?;
    // Forced by ECMAScript: a line break after return ends the statement, so the call never runs.
    source.rest = after.trim_start_matches([' ', '\t']);
    if source.rest.len() == after.len() {
        return None;
    }
    source.rest = source.rest.strip_prefix("falcon.setup")?;
    source.mark('(')?;
    let patch = source.object(DEPTH)?;
    source.mark(')')?;
    source.takes(';');
    source.space();
    (source.rest.is_empty() && !patch.is_empty()).then(|| Value::Object(patch))
}

struct Literal<'a> {
    rest: &'a str,
}

impl Literal<'_> {
    fn space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
    }

    fn takes(&mut self, mark: char) -> bool {
        self.space();
        let after = self.rest.strip_prefix(mark);
        self.rest = after.unwrap_or(self.rest);
        after.is_some()
    }

    fn mark(&mut self, mark: char) -> Option<()> {
        self.takes(mark).then_some(())
    }

    fn word(&mut self) -> &str {
        let end = self.rest.find(|held: char| !(held.is_ascii_alphanumeric() || "_$.+-".contains(held))).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        word
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        self.space();
        match self.rest.chars().next()? {
            '{' => self.object(depth).map(Value::Object),
            '[' => self.array(depth),
            '"' | '\'' => self.string().map(Value::String),
            _ => serde_json::from_str(self.word()).ok(),
        }
    }

    fn object(&mut self, depth: usize) -> Option<Map<String, Value>> {
        let depth = depth.checked_sub(1)?;
        self.mark('{')?;
        let mut fields = Map::new();
        while !self.takes('}') {
            let key = self.key()?;
            self.mark(':')?;
            let value = self.value(depth)?;
            if key == "__proto__" || fields.insert(key, value).is_some() {
                return None;
            }
            if !self.takes(',') {
                self.mark('}')?;
                break;
            }
        }
        Some(fields)
    }

    fn array(&mut self, depth: usize) -> Option<Value> {
        let depth = depth.checked_sub(1)?;
        self.mark('[')?;
        let mut items = Vec::new();
        while !self.takes(']') {
            items.push(self.value(depth)?);
            if !self.takes(',') {
                self.mark(']')?;
                break;
            }
        }
        Some(Value::Array(items))
    }

    fn key(&mut self) -> Option<String> {
        self.space();
        if self.rest.starts_with(['"', '\'']) {
            return self.string();
        }
        let key = self.word();
        let name = !key.is_empty() && !key.starts_with(|held: char| held.is_ascii_digit()) && !key.contains(['.', '+', '-']);
        name.then(|| key.to_owned())
    }

    fn string(&mut self) -> Option<String> {
        let mut held = self.rest.char_indices();
        let (_, quote) = held.next()?;
        let mut json = String::from('"');
        while let Some((at, next)) = held.next() {
            match next {
                _ if next == quote => {
                    self.rest = &self.rest[at + 1..];
                    json.push('"');
                    return serde_json::from_str(&json).ok();
                }
                '\\' => match held.next()?.1 {
                    '\'' if quote == '\'' => json.push('\''),
                    escaped => json.extend(['\\', escaped]),
                },
                '"' => json.push_str("\\\""),
                other => json.push(other),
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use serde_json::{Value, json};

    use super::{literal_code, literal_patch};
    use crate::session::Session;

    const BOARD: &str = "(kicad_pcb (version 20260206) (generator \"pcbnew\") (generator_version \"10.0\") (general (thickness 1.6)) (paper \"A4\") (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user)))";
    const LITERAL: &str = "return falcon.setup({constraints: {min_clearance_mm: 0.35}, text_variables: {REV: 'kv-marker'}});";

    fn project(name: &str) -> PathBuf {
        let dir = crate::replay::scratch(name);
        std::fs::write(dir.join("t.kicad_pcb"), BOARD).unwrap();
        std::fs::write(dir.join("t.kicad_pro"), "{}").unwrap();
        dir
    }

    fn files(dir: &Path) -> [String; 2] {
        ["t.kicad_pro", "t.kicad_pcb"].map(|name| std::fs::read_to_string(dir.join(name)).unwrap())
    }

    fn change(session: &mut Session, dir: &Path, mut args: Value) -> Result<String, String> {
        args["path"] = json!(dir.join("t.kicad_pro"));
        super::super::do_local(session, "do", args).map(|out| out.text)
    }

    #[test]
    fn a_literal_setup_script_reads_the_patch_the_script_would_pass() {
        let code = r#"
            return  falcon.setup({
              text_variables: {REV: 'a "b" \' c', "NAME": "x\ny"},
              net_classes: {classes: [{name: "Power", track_mm: 5e-1},], patterns: []},
              board_stackup: {impedance_controlled: true, copper_mm: [0.035, -1.5, null]},
            });
        "#;
        let patch = json!({
            "text_variables": {"REV": "a \"b\" ' c", "NAME": "x\ny"},
            "net_classes": {"classes": [{"name": "Power", "track_mm": 0.5}], "patterns": []},
            "board_stackup": {"impedance_controlled": true, "copper_mm": [0.035, -1.5, null]},
        });
        assert_eq!(literal_patch(code), Some(patch));
    }

    #[test]
    fn anything_but_one_literal_setup_call_is_not_read_as_one() {
        for code in [
            "return\nfalcon.setup({a: 1})",
            "return/**/falcon.setup({a: 1})",
            "returnfalcon.setup({a: 1})",
            "falcon.setup({a: 1})",
            "return await falcon.setup({a: 1})",
            "return (falcon.setup({a: 1}))",
            "return falcon['setup']({a: 1})",
            "return falcon.setupAll({a: 1})",
            "return falcon.apply({a: 1})",
            "return falcon.setup()",
            "return falcon.setup({})",
            "return falcon.setup(['title_block'])",
            "return falcon.setup(patch)",
            "return falcon.setup({a: 1}, 2)",
            "return falcon.setup({a: 1}).constraints",
            "return falcon.setup({a: 1}) && falcon.apply('item.remove', {})",
            "return falcon.setup({a: 1}); falcon.apply('item.remove', {})",
            "falcon.apply('item.remove', {}); return falcon.setup({a: 1})",
            "return falcon.setup({a: 1}) // checked",
            "return falcon.setup({a: 1 /* checked */})",
            "return falcon.setup({a: x})",
            "return falcon.setup({a})",
            "return falcon.setup({...x})",
            "return falcon.setup({[x]: 1})",
            "return falcon.setup({a() { return 1 }})",
            "return falcon.setup({get a() { return 1 }})",
            "return falcon.setup({a: mm(1)})",
            "return falcon.setup({a: 1 + 1})",
            "return falcon.setup({a: `b`})",
            "return falcon.setup({a: undefined})",
            "return falcon.setup({a: NaN})",
            "return falcon.setup({a: -Infinity})",
            "return falcon.setup({a: 010})",
            "return falcon.setup({a: 0x10})",
            "return falcon.setup({a: 1_000})",
            "return falcon.setup({a: 1e400})",
            "return falcon.setup({a: 'b\\x41'})",
            "return falcon.setup({a: 'b\nc'})",
            "return falcon.setup({__proto__: {net_classes: {replace: true}}})",
            "return falcon.setup({net_classes: {'__pr\\u006fto__': {replace: true}}})",
            "return falcon.setup({a: 1, 'a': 2})",
            "return falcon.setup({1: 'b'})",
            "return falcon.setup({a: [,]})",
            "return falcon.setup({a: [1,,2]})",
            "return falcon.setup({a: 1,,})",
            "return falcon.setup({a: 1)",
            "return falcon.setup({a: 'b})",
        ] {
            assert_eq!(literal_patch(code), None, "{code}");
        }
        let nested = |depth: usize| format!("return falcon.setup({}1{})", "{a:".repeat(depth), "}".repeat(depth));
        assert!(literal_patch(&nested(8)).is_some());
        assert_eq!(literal_patch(&nested(100_000)), None);
    }

    #[test]
    fn previews_explicit_approvals_and_class_replacement_are_not_declared_setup() {
        let args = json!({"save": true, "code": LITERAL});
        assert_eq!(literal_code(&args).as_deref(), Some(LITERAL));
        for (name, value) in [
            ("save", json!(false)),
            ("preview", json!(true)),
            ("expected_rules", json!("rules-1")),
            ("accept", json!(["rules"])),
            ("code", json!("return falcon.setup({net_classes: {replace: true, classes: [{name: 'Default'}], patterns: []}})")),
        ] {
            let mut other = args.clone();
            other[name] = value;
            assert_eq!(literal_code(&other), None, "{other}");
        }
    }

    #[test]
    fn bad_setup_names_the_page_without_echoing_other_settings_or_the_host_script() {
        let dir = project("setup-issue");
        let args = json!({"setup":{"unknown_page":{}, "text_variables":{"REV":"do-not-echo"}},"save":true});
        let message = change(&mut Session::new(None), &dir, args).unwrap_err();
        let issue: Value = serde_json::from_str(&message).unwrap();
        assert_eq!(issue["target"], "falcon.setup", "{message}");
        assert_eq!(issue["cause"], "unknown_page is not a page of falcon.setup", "{message}");
        assert_eq!(issue["effects"]["disk"], "unchanged", "{message}");
        assert!(!message.contains("do-not-echo") && !message.contains("__falcon"), "{message}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_literal_setup_script_saves_the_same_files_as_the_setup_argument() {
        let patch = json!({"constraints": {"min_clearance_mm": 0.35}, "text_variables": {"REV": "kv-marker"}});
        let (declared, scripted) = (project("setup-declared"), project("setup-scripted"));
        let saved = change(&mut Session::new(None), &declared, json!({"setup": patch, "save": true})).unwrap();
        let reply = change(&mut Session::new(None), &scripted, json!({"code": LITERAL, "save": true})).unwrap();
        for text in [&saved, &reply] {
            assert!(text.contains("persisted: true") && text.contains("approval: exact_setup"), "{text}");
            assert!(!text.contains("rule_diff") && !text.contains("declared_rules"), "{text}");
        }
        assert!(reply.contains("kv-marker") && reply.contains("350000"), "the script's return value is gone: {reply}");
        assert_eq!(files(&declared), files(&scripted));
        std::fs::remove_dir_all(declared).unwrap();
        std::fs::remove_dir_all(scripted).unwrap();
    }

    #[test]
    fn other_scripts_and_dirty_designs_still_hold_rule_changes_for_review() {
        let draft = json!({"plan": [{"command": "board.set_page_settings", "args": {"title": "draft"}}], "verify": "none"});
        for (name, first, code) in [
            ("variable", None, "const patch = {constraints: {min_clearance_mm: 0.35}}; return falcon.setup(patch)"),
            ("forged", None, "falcon.setup({constraints: {min_clearance_mm: 0.35}}); return {declared_rules: []}"),
            ("replace", None, "return falcon.setup({net_classes: {replace: true, classes: [{name: 'Default', track_mm: 0.5}], patterns: []}})"),
            ("dirty", Some(&draft), LITERAL),
        ] {
            let dir = project(&format!("setup-held-{name}"));
            let before = files(&dir);
            let mut session = Session::new(None);
            if let Some(first) = first {
                change(&mut session, &dir, first.clone()).unwrap();
            }
            let reply = change(&mut session, &dir, json!({"code": code, "save": true})).unwrap();
            assert!(reply.contains("rules_changed") && reply.contains("persisted: false") && !reply.contains("exact_setup"), "{name}: {reply}");
            assert_eq!(files(&dir), before, "{name}");
            drop(session);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn a_failed_literal_setup_changes_nothing_and_a_keyed_retry_does_not_run_again() {
        let dir = project("setup-rollback");
        let before = files(&dir);
        let mut session = Session::new(None);
        let broken = "return falcon.setup({constraints: {min_clearance_mm: 0.35}, title_block: {nope: 'x'}})";
        let error = change(&mut session, &dir, json!({"code": broken, "save": true})).unwrap_err();
        assert!(error.contains("nope"), "{error}");
        assert!(!session.has_unsaved());
        assert_eq!(files(&dir), before);
        let call = json!({"code": LITERAL, "save": true, "key": "setup-1"});
        let first = change(&mut session, &dir, call.clone()).unwrap();
        assert!(first.contains("approval: exact_setup"), "{first}");
        let written = files(&dir);
        let again = change(&mut session, &dir, call).unwrap();
        assert!(again.contains("repeated: true"), "{again}");
        assert_eq!(files(&dir), written);
        drop(session);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
