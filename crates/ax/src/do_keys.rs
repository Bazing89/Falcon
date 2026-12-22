use std::collections::{BTreeMap, BTreeSet, VecDeque};

use falcon_engine::ax::toon;
use falcon_plugins::REPLY_RESULT_BYTES;
use serde_json::{Map, Value, json};

use crate::do_tool::Answer;

mod select;

pub(crate) use select::Selection;
use select::{Reader, Selected, briefs_hint};

const LIMIT: usize = 200;
const MAX_CHARS: usize = 64;
const KEPT_LIMIT: usize = 8;

pub fn kept_id(id: &str) -> bool {
    id.strip_prefix('r').is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
}

fn embedded_json(value: &Value) -> Option<Value> {
    let text = value.as_str()?.trim_start();
    if !text.starts_with(['{', '[']) {
        return None;
    }
    serde_json::from_str(text).ok()
}

pub fn take_kept(reply: &mut Value, keys: &mut Keys) {
    let Some(map) = reply.as_object_mut() else { return };
    if let Some(Value::String(spec)) = map.remove("build_spec_kept") {
        let id = keys.store_kept(spec);
        map.insert("retry_build".into(), json!({"snapshot":id, "how":"Correct params.snapshot in code, then return falcon.build(params.snapshot). Use the open project."}));
    }
    if let Some(Value::String(full)) = map.remove("result_kept") {
        let structured = full.trim_start().starts_with(['{', '[']);
        let embedded = !structured && full.starts_with('"') && serde_json::from_str(&full).ok().as_ref().and_then(embedded_json).is_some();
        let nested = structured && map.remove("nested_briefs").is_some();
        let outline = nested.then(|| briefs_hint(&full)).flatten();
        let id = keys.store_kept(full);
        if map.contains_key("detail_bytes") {
            keys.details_only.insert(id.clone());
        }
        map.insert("result_id".into(), json!(id));
        let page = format!("do {{job: \"{id}\", from: 0}}");
        let hint = if embedded {
            format!("{page} reads the original string. Add select to read a field inside its JSON.")
        } else if !structured {
            format!("{page} reads the value. For field access return the object directly without JSON.stringify or slicing.")
        } else if nested {
            match outline {
                Some(outline) => format!("{page} {outline}"),
                None => format!("{page} reads the original. For a nested brief select its /details or /summary under the original key."),
            }
        } else if map.contains_key("detail_bytes") && let Some(result) = map.get("result") && let Some(path) = inspection_path(result) {
            let purpose = match path.as_str() {
                "/drc/rules" => "one example per rule with affected nets and parts",
                "/erc/rules" => "one example per rule",
                _ => "the first finding",
            };
            format!("do {{job:\"{id}\",select:\"{path}\"}} reads {purpose}. Omit code.")
        } else {
            format!("{page} reads it. Add select for a field.")
        };
        let hint = if structured {
            format!("{hint} Or pass snapshot:\"{id}\" to code as params.snapshot.")
        } else {
            hint
        };
        map.insert("hint".into(), json!(hint));
    }
}

fn inspection_path(result: &Value) -> Option<String> {
    for check in ["drc", "erc"] {
        if result[check]["rules"][0]["rule"].is_string() {
            return Some(format!("/{check}/rules"));
        }
    }
    result["review"]["total"].as_u64().filter(|&n| n > 0).map(|_| "/review/findings/0".into())
}

struct Held {
    intent: String,
    revision: Option<u64>,
    project: Option<String>,
    blocked: bool,
}

#[derive(Default)]
pub struct Keys {
    pub(crate) rule_offer: Option<(String, String)>,
    pub(crate) rule_details: Option<(String, String)>,
    pub(crate) last_check: [Option<Value>; 2],
    pub(crate) local: bool,
    order: VecDeque<String>,
    held: BTreeMap<String, Held>,
    expired: BTreeSet<String>,
    kept_order: VecDeque<String>,
    kept: BTreeMap<String, String>,
    details_only: BTreeSet<String>,
    kept_last: u64,
    created: Option<Created>,
}

struct Created {
    key: String,
    path: String,
    intent: String,
    reply: Option<(String, Vec<String>)>,
}

pub fn key_of(given: &Map<String, Value>) -> Result<Option<String>, String> {
    match given.get("key").filter(|value| !value.is_null()) {
        None => Ok(None),
        Some(Value::String(text)) if text.chars().count() <= MAX_CHARS => Ok((!text.is_empty()).then(|| text.clone())),
        Some(Value::String(text)) => Err(format!("do: key has {} characters; a key is at most {MAX_CHARS}", text.chars().count())),
        Some(other) => Err(format!("do: key takes text, not {other}")),
    }
}

fn intent(args: &Value) -> String {
    let mut canonical = args.clone();
    if let Some(map) = canonical.as_object_mut() {
        map.retain(|name, value| match name.as_str() {
            "key" => false,
            "preview" | "save" => value.as_bool() == Some(true),
            "verify" => !value.is_null() && value.as_str() != Some("both"),
            _ => !value.is_null(),
        });
    }
    canonical.sort_all_objects();
    falcon_engine::vcs::sha256::hash256_hex_string(canonical.to_string().as_bytes())
}

const CONFLICT: &str = "do: this key was used for a different request or project. Inspect the open design before choosing a new key.";
const EXPIRED: &str = "do: this key has expired, so its outcome is no longer kept. Nothing ran. Inspect the open design and the files before choosing a new key.";

impl Keys {
    pub fn local() -> Self {
        Self { local: true, ..Self::default() }
    }

    pub fn leave_project(&mut self) {
        self.rule_offer = None;
        self.rule_details = None;
        self.last_check = [None, None];
        if let Some(created) = self.created.take()
            && !self.order.contains(&created.key)
        {
            self.order.push_back(created.key);
            self.expire();
        }
        self.held.clear();
        self.kept.clear();
        self.kept_order.clear();
        self.details_only.clear();
    }

    fn expire(&mut self) -> Option<String> {
        if self.order.len() <= LIMIT {
            return None;
        }
        let dropped = self.order.pop_front()?;
        self.held.remove(&dropped);
        self.expired.insert(dropped.clone());
        Some(dropped)
    }

    pub fn check_new_project(&self, key: &str) -> Result<(), String> {
        if self.expired.contains(key) {
            return Err(EXPIRED.to_owned());
        }
        if self.order.iter().any(|used| used == key) || self.created.as_ref().is_some_and(|c| c.key == key) {
            return Err(CONFLICT.to_owned());
        }
        Ok(())
    }

    pub fn created(&self, key: &str, path: &str, args: &Value) -> Result<Option<Option<Answer>>, String> {
        let Some(created) = self.created.as_ref().filter(|created| created.key == key) else {
            return self.check_new_project(key).map(|()| None);
        };
        if created.path != path || created.intent != intent(args) {
            return Err(CONFLICT.to_owned());
        }
        if self.held.contains_key(key) {
            return Ok(Some(None));
        }
        Ok(Some(created.reply.as_ref().map(|(text, png_base64)| Answer { text: format!("repeated: true\n{text}"), png_base64: png_base64.clone() })))
    }

    pub fn store_created(&mut self, key: String, path: String, args: &Value) {
        self.created = Some(Created { key, path, intent: intent(args), reply: None });
    }

    pub fn store_created_reply(&mut self, text: &str, png_base64: &[String]) {
        if let Some(created) = &mut self.created {
            created.reply = Some(if self.held.contains_key(&created.key) {
                ("replayed: true\napplied: false\nsaved: false\nnext: Inspect the open design before making another change.".to_owned(), Vec::new())
            } else {
                (text.to_owned(), png_base64.to_vec())
            });
        }
    }

    pub(super) fn repeated(&self, key: &str, args: &Value, current: impl FnOnce() -> Result<(Option<u64>, Option<String>), String>) -> Result<Option<Answer>, String> {
        let Some(held) = self.held.get(key) else {
            if self.expired.contains(key) {
                return Err(EXPIRED.to_owned());
            }
            if self.order.iter().any(|used| used == key)
                || self.created.as_ref().is_some_and(|created| created.key == key && (created.reply.is_some() || created.intent != intent(args)))
            {
                return Err(CONFLICT.to_owned());
            }
            return Ok(None);
        };
        if held.intent != intent(args) {
            return Err(CONFLICT.to_owned());
        }
        let (revision, project) = current()?;
        if !self.local && held.project != project {
            return Err(CONFLICT.to_owned());
        }
        let reply = json!({
            "repeated": true, "replayed": true, "applied": false, "saved": false,
            "original_revision": held.revision, "current_revision": revision,
            "original_save_blocked": held.blocked, "original_persisted": args["save"] == true && !held.blocked,
            "persisted": false, "blocked": false,
            "next": "Inspect the open design and the files on disk. This retry made no changes."
        });
        Ok(Some(Answer { text: toon::to_string(&reply), png_base64: Vec::new() }))
    }

    pub(crate) fn repeated_rules(&mut self, project: &str, diff: &Value) -> Option<String> {
        let text = diff.to_string();
        if let Some((owner, id)) = &self.rule_details
            && owner == project && self.kept.get(id) == Some(&text)
        {
            self.kept_order.retain(|entry| entry != id);
            self.kept_order.push_back(id.clone());
            return Some(id.clone());
        }
        self.rule_details = (text.len() > 160).then(|| (project.to_owned(), self.store_kept(text)));
        None
    }

    pub fn store_kept(&mut self, text: String) -> String {
        self.kept_last += 1;
        let id = format!("r{}", self.kept_last);
        self.kept_order.push_back(id.clone());
        self.kept.insert(id.clone(), text);
        while self.kept_order.len() > KEPT_LIMIT {
            if let Some(dropped) = self.kept_order.pop_front() {
                self.kept.remove(&dropped);
                self.details_only.remove(&dropped);
            }
        }
        id
    }

    #[cfg(test)]
    pub(crate) fn kept_page(&self, id: &str, from: usize) -> Result<Value, String> {
        self.read_kept(id, from, None)
    }

    fn kept_text(&self, id: &str) -> Result<&str, String> {
        let Some(text) = self.kept.get(id) else {
            let held: Vec<&str> = self.kept_order.iter().map(String::as_str).collect();
            return Err(format!("no kept result {id}; {}", if held.is_empty() { "no result is kept".to_owned() } else { format!("kept results are {}", held.join(", ")) }));
        };
        Ok(text)
    }

    pub(crate) fn project_reply(&mut self, reply: &mut Value, paths: &Selection) {
        let id = if let Some(id) = reply["result_id"].as_str() {
            id.to_owned()
        } else if reply.get("result_bytes").is_some() || reply.get("detail_bytes").is_some() {
            reply["selection_error"] = json!("The full value exceeded 1 MiB. No selection was made. Filter in a read-only script.");
            return;
        } else if let Some(value) = reply.get("result") {
            self.store_kept(value.to_string())
        } else {
            reply["selection_error"] = json!("The script returned no value. Inspect its effects before continuing.");
            return;
        };
        reply["result_id"] = json!(id);
        match self.read_kept(&id, 0, Some(paths)) {
            Ok(Value::Object(mut page)) => {
                if let Some(fields) = reply.as_object_mut() {
                    for name in ["hint", "summary_cut", "nested_briefs", "result_start", "result_bytes", "from"] {
                        fields.remove(name);
                    }
                    if !page.contains_key("next_from") {
                        page.remove("from");
                        page.remove("result_bytes");
                    }
                    fields.append(&mut page);
                }
            }
            Err(error) => {
                reply["selection_error"] = json!(error);
                reply["hint"] = json!(format!("Select again with job:\"{id}\". The script already ran."));
            }
            Ok(_) => unreachable!(),
        }
    }

    pub(crate) fn snapshot(&self, id: &str) -> Result<Value, String> {
        serde_json::from_str(self.kept_text(id)?).map_err(|_| format!("{id} is plain text. Use job with from to read it."))
    }

    pub(crate) fn read_kept(&self, id: &str, from: usize, select: Option<&Selection>) -> Result<Value, String> {
        let text = self.kept_text(id)?;
        let selected;
        let mut resolved = Map::new();
        let text = if let Some(path) = select {
            let value: Value = serde_json::from_str(text).map_err(|_| format!("{id} is plain text. Omit select to read it."))?;
            let value = embedded_json(&value).unwrap_or(value);
            let mut reader = Reader::new(id, self.details_only.contains(id));
            let fields = match path {
                Selection::One(path) => reader.field(&value, path)?,
                Selection::Many(paths) => {
                    let mut fields = Vec::new();
                    let mut errors = Vec::new();
                    for (index, path) in paths.iter().enumerate() {
                        match reader.field(&value, path) {
                            Ok(field) => fields.push(field),
                            Err(error) => errors.push(format!("select[{index}]: {error}")),
                        }
                    }
                    if !errors.is_empty() {
                        return Err(errors.join("\n"));
                    }
                    Selected::Rows(fields)
                }
            };
            resolved = reader.resolved;
            selected = serde_json::to_string(&fields).expect("JSON values serialize");
            if from == 0 && selected.len() <= REPLY_RESULT_BYTES {
                let mut page = json!({ "result_id": id, "from": 0, "select": path, "result": fields, "result_bytes": selected.len() });
                if !resolved.is_empty() {
                    page["resolved"] = Value::Object(resolved);
                }
                return Ok(page);
            }
            &selected
        } else {
            text
        };
        if from > text.len() {
            return Err(format!("{id} has {} bytes; from: {from} is past the end", text.len()));
        }
        let start = text.floor_char_boundary(from);
        let end = text.floor_char_boundary((start + REPLY_RESULT_BYTES).min(text.len()));
        let mut page = json!({ "result_id": id, "from": start, "result": &text[start..end], "result_bytes": text.len() });
        if let Some(path) = select {
            page["select"] = json!(path);
        }
        if !resolved.is_empty() {
            page["resolved"] = Value::Object(resolved);
        }
        if end < text.len() {
            page["next_from"] = json!(end);
        }
        Ok(page)
    }

    pub(super) fn store(&mut self, key: String, args: &Value, revision: Option<u64>, project: Option<String>, blocked: bool) -> Option<String> {
        if self.held.insert(key.clone(), Held { intent: intent(args), revision, project, blocked }).is_some() {
            return None;
        }
        self.order.push_back(key);
        self.expire()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::do_keys::{Keys, Selection, take_kept};
    use crate::do_tool::{Answer, run};

    struct Fake {
        executes: usize,
    }

    fn fake(state: &mut Fake, tool: &str, args: serde_json::Value) -> Result<Answer, String> {
        let text = match tool {
            "execute" => {
                state.executes += 1;
                let code = args["code"].as_str().unwrap_or_default();
                if code.contains("boom") {
                    return Err("error: boom".to_owned());
                }
                if code == "rows" {
                    json!({"applied":true,"result":[{"ref":"C1","value":"10n"},{"ref":"U2","value":"abc"}]}).to_string()
                } else if code == "read" {
                    json!({ "result": 1 }).to_string()
                } else if code == "nested" {
                    let summary = json!({"check": {"drc": {"errors": 1}}, "parts": 2});
                    let full = json!({"check": {"$falcon": "brief", "summary": {"drc": {"errors": 1}}, "details": {"drc": {"errors": 1, "rules": [{"rule": "clearance"}]}}}, "parts": [{"reference": "R1"}, {"reference": "C1"}]});
                    json!({"applied": true, "result": summary, "result_bytes": 300, "nested_briefs": true, "result_kept": full.to_string()}).to_string()
                } else {
                    json!({ "applied": true, "n": state.executes }).to_string()
                }
            }
            "summary" => json!({ "board": {}, "unsaved": [] }).to_string(),
            "check" => json!({ "errors": 0, "warnings": 0, "rules": [] }).to_string(),
            _ => json!({ "saved": ["a.kicad_pcb"] }).to_string(),
        };
        Ok(Answer { text, png_base64: Vec::new() })
    }

    fn call(state: &mut Fake, keys: &mut Keys, args: serde_json::Value) -> Result<String, String> {
        run(state, keys, fake, args).map(|answer| answer.text)
    }

    #[test]
    fn a_repeated_key_applies_once_and_a_failed_call_is_not_remembered() {
        let mut state = Fake { executes: 0 };
        let mut keys = Keys::default();
        let first = call(&mut state, &mut keys, json!({ "code": "place", "key": "k1", "verify": "none" })).unwrap();
        assert!(!first.contains("repeated") && state.executes == 1, "{first}");
        let again = call(&mut state, &mut keys, json!({ "code": "place", "key": "k1", "verify": "none" })).unwrap();
        assert!(again.contains("repeated: true") && state.executes == 1, "{again}");
        assert!(call(&mut state, &mut keys, json!({ "code": "boom", "key": "k2", "verify": "none" })).is_err());
        assert!(call(&mut state, &mut keys, json!({ "code": "boom", "key": "k2", "verify": "none" })).is_err());
        assert_eq!(state.executes, 3);
        call(&mut state, &mut keys, json!({ "code": "place", "key": "k2", "verify": "none" })).unwrap();
        assert_eq!(state.executes, 4);
        call(&mut state, &mut keys, json!({ "code": "place", "key": "k3", "preview": true, "verify": "none" })).unwrap();
        let stored = call(&mut state, &mut keys, json!({ "code": "place", "key": "k3", "verify": "none" })).unwrap();
        assert!(!stored.contains("repeated") && state.executes == 6, "{stored}");
        let read = call(&mut state, &mut keys, json!({ "code": "read", "key": "k4", "verify": "none" })).unwrap();
        let read_again = call(&mut state, &mut keys, json!({ "code": "read", "key": "k4", "verify": "none" })).unwrap();
        assert!(!read.contains("repeated") && !read_again.contains("repeated") && state.executes == 8, "{read_again}");
    }

    #[test]
    fn a_changed_key_is_refused_before_the_checkpoint_or_script_runs() {
        let mut state = Fake { executes: 0 };
        let mut keys = Keys::default();
        let first = json!({"key": "step", "code": "place", "verify": "none"});
        call(&mut state, &mut keys, first.clone()).unwrap();
        for (name, change) in [("checkpoint", json!("before")), ("code", json!("replace")), ("save", json!(true)), ("verify", json!("both"))] {
            let mut changed = first.clone();
            changed[name] = change;
            assert_eq!(call(&mut state, &mut keys, changed).unwrap_err(), super::CONFLICT);
        }
        let retry = call(&mut state, &mut keys, json!({"verify":"none", "save":false, "key":"step", "code":"place"})).unwrap();
        assert!(retry.lines().any(|line| line == "replayed: true"), "{retry}");
        assert_eq!(state.executes, 1);
    }

    #[test]
    fn a_changed_delivery_or_rule_expectation_is_refused_and_a_retry_reports_the_first_save() {
        let first = json!({ "key": "k", "code": "x", "save": true, "deliver": { "fab": "plain" }, "expected_rules": ["a"] });
        let mut keys = Keys::default();
        keys.store("k".to_owned(), &first, Some(1), None, false);
        for (name, change) in [("deliver", json!(null)), ("deliver", json!({ "fab": "house" })), ("expected_rules", json!(["a", "b"]))] {
            let mut changed = first.clone();
            changed[name] = change;
            assert_eq!(keys.repeated("k", &changed, || panic!("a changed request reads nothing")).unwrap_err(), super::CONFLICT);
        }
        let retry = keys.repeated("k", &first, || Ok((Some(2), None))).unwrap().unwrap().text;
        assert!(retry.lines().any(|line| line == "original_persisted: true"), "{retry}");
    }

    #[test]
    fn a_key_dropped_at_the_limit_is_said_and_never_runs_again() {
        let mut state = Fake { executes: 0 };
        let mut keys = Keys::default();
        for n in 0..200 {
            call(&mut state, &mut keys, json!({ "code": "place", "key": format!("k{n}"), "verify": "none" })).unwrap();
        }
        let overflowing = call(&mut state, &mut keys, json!({ "code": "place", "key": "k200", "verify": "none" })).unwrap();
        assert!(overflowing.contains("dropped_key") && overflowing.contains("k0"), "{overflowing}");
        let expired = call(&mut state, &mut keys, json!({ "code": "place", "key": "k0", "verify": "none" })).unwrap_err();
        assert_eq!((expired.as_str(), state.executes), (super::EXPIRED, 201));
        let kept = call(&mut state, &mut keys, json!({ "code": "place", "key": "k200", "verify": "none" })).unwrap();
        assert!(kept.contains("repeated: true") && state.executes == 201, "{kept}");
    }

    #[test]
    fn select_reads_a_field_in_stringified_json_and_paging_keeps_the_original_string() {
        let text = json!(r#"{ "parts": [{"reference": "J2"}] }"#).to_string();
        let mut reply = json!({"result_kept":text});
        let mut keys = Keys::default();
        take_kept(&mut reply, &mut keys);
        let selected = keys.read_kept("r1", 0, Some(&Selection::One("/parts/0/reference".into()))).unwrap();
        assert_eq!(selected["result"], "J2");
        assert_eq!(selected["result_bytes"], 4);
        assert_eq!(keys.kept_page("r1", 0).unwrap()["result"], text);
    }

    #[test]
    fn a_stringified_result_offers_paging_without_suggesting_nonexistent_fields() {
        let text = json!("{\"rows\":[".repeat(850)).to_string();
        let mut reply = json!({"result_kept":text});
        let mut keys = Keys::default();
        take_kept(&mut reply, &mut keys);
        let hint = reply["hint"].as_str().unwrap();
        assert!(hint.contains("do {job: \"r1\", from: 0}") && !hint.contains("select"), "{hint}");
        let page = keys.read_kept("r1", 0, None).unwrap();
        assert_eq!(page["result"], &text[..page["next_from"].as_u64().unwrap() as usize]);
        let error = keys.read_kept("r1", 0, Some(&Selection::One("/rows".into()))).unwrap_err();
        assert!(error.contains("do {job:\"r1\",from:0}") && error.contains("without JSON.stringify"), "{error}");
    }

    #[test]
    fn a_cut_script_result_can_be_read_to_the_end() {
        let full = json!({ "refs": (0..2_000).map(|n| format!("R{n}")).collect::<Vec<_>>() }).to_string();
        assert!(full.len() > 6_000 && full.len() <= 24_000, "{}", full.len());
        let mut reply = json!({ "result": "cut", "result_bytes": full.len(), "result_kept": full.clone() });
        let mut keys = Keys::default();
        take_kept(&mut reply, &mut keys);
        assert_eq!(reply["result_id"], json!("r1"));
        assert!(reply.get("result_kept").is_none(), "{reply}");
        assert!(reply["hint"].as_str().is_some_and(|hint| hint.contains("do {job: \"r1\", from: 0}")), "{reply}");
        let mut joined = String::new();
        let mut from = 0;
        loop {
            let page = keys.kept_page("r1", from).unwrap();
            joined.push_str(page["result"].as_str().unwrap());
            match page["next_from"].as_u64() {
                Some(next) => from = next as usize,
                None => break,
            }
        }
        assert_eq!(joined, full);
    }

    #[test]
    fn a_kept_selection_pages_only_the_chosen_subtree_and_cannot_rerun_a_script() {
        let mut keys = Keys::default();
        let full = json!({"A/B": [{"name": "C1", "other": "λ".repeat(4015)}], "unrelated": "R7"});
        let id = keys.store_kept(full.to_string());
        let mut state = Fake { executes: 0 };
        let reply = call(&mut state, &mut keys, json!({"job":id,"select":"/A~1B/0/name"})).unwrap();
        assert!(reply.contains("C1") && !reply.contains("R7") && reply.contains("result_bytes: 4"), "{reply}");
        let one = Selection::One("/A~1B/0".into());
        let path = Some(&one);
        let first = keys.read_kept(&id, 0, path).unwrap();
        let next = keys.read_kept(&id, first["next_from"].as_u64().unwrap() as usize, path).unwrap();
        assert_eq!(format!("{}{}", first["result"].as_str().unwrap(), next["result"].as_str().unwrap()), full["A/B"][0].to_string());
        for args in [json!({"job":id,"select":"/bad"}), json!({"job":id,"select":"/~2"}), json!({"job":id,"select":"/A~1B","save":true}), json!({"code":"return 1","select":"invalid"})] {
            assert!(call(&mut state, &mut keys, args).is_err());
        }
        assert_eq!(state.executes, 0);
        keys.leave_project();
        assert!(keys.read_kept(&id, 0, path).is_err());
    }

    #[test]
    fn first_read_selects_columns_and_a_miss_never_replays_an_edit() {
        let mut state = Fake { executes: 0 };
        let mut keys = Keys::default();
        let result = call(&mut state, &mut keys, json!({"code":"rows","select":"/*/ref"})).unwrap();
        assert!(result.contains("C1,U2") && !result.contains("10n"), "{result}");
        let edit = json!({"code":"rows","key":"once","select":"/*/missing","save":true});
        let miss = call(&mut state, &mut keys, edit.clone()).unwrap();
        assert!(miss.contains("selection_error:") && miss.contains("persisted: true"), "{miss}");
        let read = call(&mut state, &mut keys, json!({"job":"r2","select":"/0/value"})).unwrap();
        assert!(read.contains("10n"), "{read}");
        assert!(call(&mut state, &mut keys, edit).unwrap().contains("replayed: true"));
        assert_eq!(state.executes, 2);
    }

    #[test]
    fn a_batch_reads_in_request_order_and_names_the_nearest_fields_on_a_miss() {
        let mut keys = Keys::default();
        let id = keys.store_kept(json!({"A/B":[{"~name":"R1","mm":2.5}],"other":"secret"}).to_string());
        let mut state = Fake { executes: 0 };
        let paths = json!(["/A~1B/0/~0name","/A~1B/0/mm"]);
        let selection = Selection::parse(&paths).unwrap();
        let page = keys.read_kept(&id, 0, Some(&selection)).unwrap();
        assert_eq!(page["result"], json!(["R1",2.5]));
        assert_eq!(page["select"], paths);
        let data = keys.store_kept(json!({"reading": "42", "diagnosis": {"id":"U1","pins":[2,3]}}).to_string());
        for (name, expected) in [("reading", json!("42")), ("diagnosis", json!({"id":"U1","pins":[2,3]}))] {
            let selection = Selection::One(format!("/{name}"));
            let page = keys.read_kept(&data, 0, Some(&selection)).unwrap();
            assert_eq!(page["result"], expected);
            assert_eq!(page["result_bytes"], expected.to_string().len());
        }
        let large = keys.store_kept(json!({"label":"µF".repeat(2600),"n":7}).to_string());
        let both = Selection::parse(&json!(["/label", "/n"])).unwrap();
        let start = keys.read_kept(&large, 0, Some(&both)).unwrap();
        let end = keys.read_kept(&large, start["next_from"].as_u64().unwrap() as usize, Some(&both)).unwrap();
        let joined = format!("{}{}", start["result"].as_str().unwrap(), end["result"].as_str().unwrap());
        assert_eq!(joined, json!(["µF".repeat(2600), 7]).to_string());
        let bad = call(&mut state, &mut keys, json!({"job":id,"select":["/other","/A~1B/0/name"]})).unwrap_err();
        assert!(bad.contains("At /A~1B/0:") && bad.contains("~0name") && !bad.contains("secret"), "{bad}");
        let bad = call(&mut state, &mut keys, json!({"job":id,"select":"/A~1B/2"})).unwrap_err();
        assert!(bad.contains("At /A~1B: array indices 0 through 0"), "{bad}");
        for select in [json!([]), json!(vec!["/other"; 9]), json!(["/other", 0]), json!(["/~3"])] {
            assert!(call(&mut state, &mut keys, json!({"job":id,"select":select})).is_err());
        }
        assert_eq!(state.executes, 0);
    }

    #[test]
    fn array_selection_preserves_row_order_empty_groups_and_literal_object_stars() {
        let mut keys = Keys::default();
        let rows = json!({"*":5,"a/b":[[{"~id":"U2"},{"~id":null}],[],[{"~id":"U1"}]]});
        let id = keys.store_kept(rows.to_string());
        let paths = Selection::parse(&json!(["/a~1b/*/*/~0id","/*","/a~1b/2/*"])).unwrap();
        let page = keys.read_kept(&id, 0, Some(&paths)).unwrap();
        assert_eq!(page["result"], json!([[["U2",null],[],["U1"]],5,[{"~id":"U1"}]]));
        let long = keys.store_kept(json!([{"name":"Ω".repeat(3100)},{"name":"R1"}]).to_string());
        let column = Selection::One("/*/name".to_string());
        let first = keys.read_kept(&long, 0, Some(&column)).unwrap();
        let next = first["next_from"].as_u64().unwrap() as usize;
        let last = keys.read_kept(&long, next, Some(&column)).unwrap();
        assert_eq!(format!("{}{}", first["result"].as_str().unwrap(), last["result"].as_str().unwrap()), json!(["Ω".repeat(3100),"R1"]).to_string());
    }

    #[test]
    fn a_failed_selection_names_each_bad_path_and_the_first_incomplete_row_without_leaking_values() {
        let mut keys = Keys::default();
        let id = keys.store_kept(json!({"rows":[{"net":"sensitive"},{"name":"R3"}],("x".repeat(5000)):17}).to_string());
        let mut state = Fake { executes: 0 };
        let error = call(&mut state, &mut keys, json!({"job":id,"select":["/rows/0/net","/rows/*/net","/missing"]})).unwrap_err();
        assert!(error.contains("select[1]: r1 has no /rows/1/net. At /rows/1: name") && error.contains("select[2]: r1 has no /missing."), "{error}");
        assert!(!error.contains("sensitive") && error.len() < 400, "{error}");
        let syntax = call(&mut state, &mut keys, json!({"job":id,"select":["rows", "/rows", "/~2"]})).unwrap_err();
        assert!(syntax.contains("invalid select indices [0, 2]"), "{syntax}");
        assert_eq!(state.executes, 0);
    }

    #[test]
    fn a_first_call_selects_with_the_path_the_reply_showed_and_says_which_path_it_read() {
        let mut state = Fake { executes: 0 };
        let mut keys = Keys::default();
        let shown = call(&mut state, &mut keys, json!({"code": "nested", "verify": "none"})).unwrap();
        assert!(shown.contains("result_id: r1") && shown.contains("/check is a brief") && shown.contains("params.snapshot.check.details"), "{shown}");
        let first = call(&mut state, &mut keys, json!({"code": "nested", "select": "/check/drc/rules", "verify": "none"})).unwrap();
        assert!(first.contains("clearance") && first.contains("/check/details/drc/rules") && first.contains("resolved"), "{first}");
        let later = call(&mut state, &mut keys, json!({"job": "r2", "select": ["/drc/rules", "/parts/*/reference"]})).unwrap();
        assert!(later.contains("clearance") && later.contains("R1") && later.contains("C1") && later.contains("/check/details/drc/rules") && !later.contains("selection_error"), "{later}");
        let dotted = call(&mut state, &mut keys, json!({"code": "nested", "select": "params.snapshot.check.drc", "verify": "none"})).unwrap_err();
        assert!(dotted.contains("Try /check/drc."), "{dotted}");
        assert_eq!(state.executes, 2, "a refused select never runs the script");
    }

    #[test]
    fn kept_results_keep_only_the_last_eight_and_name_the_held_ones() {
        let mut keys = Keys::default();
        for n in 0..9 {
            assert_eq!(keys.store_kept(format!("result {n}")), format!("r{}", n + 1));
        }
        let dropped = keys.kept_page("r1", 0).unwrap_err();
        assert!(dropped.contains("no kept result r1") && dropped.contains("r2") && dropped.contains("r9"), "{dropped}");
        assert_eq!(keys.kept_page("r9", 0).unwrap()["result"], json!("result 8"));
        let past = keys.kept_page("r9", 99).unwrap_err();
        assert!(past.contains("past the end"), "{past}");
    }
}
