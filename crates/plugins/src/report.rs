use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use falcon_engine::core::{Diff, ItemChange, autoroute_digest};
use serde_json::{Map, Value, json};

use crate::manifest::{FILE_NAME, Runtime};
use crate::registry::Registry;
use crate::run::{Outcome, Report};
use crate::trust;

const RESULT_LIMIT: usize = 24_000;
const KEPT_BYTES: usize = 1024 * 1024;
pub(crate) const AUTOROUTE_ROWS: usize = 20;
const REPLY_ROUTE_ROWS: usize = 3;
const LISTED_FILES: usize = 100;
const REPLY_CHANGE_ROWS: usize = 8;
const REPLY_ROUTE_FIELDS: &[&str] = &[
    "run_id", "status", "stopped", "routed", "of", "failed_total", "not_tried_count", "open_by", "board_opens", "net_opens", "board_copper", "vias", "length_mm", "seconds", "held", "continue_id",
    "continue_max_seconds", "retry", "repair", "warnings", "warnings_omitted", "narrowed", "narrowed_omitted", "not_applied", "not_applied_omitted",
];
const REPLY_ROW_FIELDS: [&str; 9] = ["net", "from", "to", "why", "kind", "blocker", "fix", "at_mm", "layer"];
pub const REPLY_RESULT_BYTES: usize = falcon_engine::ax::budget::SCRIPT_BYTES;
const LONGEST_TEXT: usize = 160;
const MARKER_ROOM: usize = 32;
const TOO_LARGE: &str = "only the start of the result is shown; filter, slice or count in the script for the rest";

struct Measured {
    head: Vec<u8>,
    keep: usize,
    bytes: usize,
    limit: usize,
}

impl Write for Measured {
    fn write(&mut self, part: &[u8]) -> std::io::Result<usize> {
        self.bytes += part.len();
        if self.bytes > self.limit {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        let room = self.keep.saturating_sub(self.head.len()).min(part.len());
        self.head.extend_from_slice(&part[..room]);
        Ok(part.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn measure(value: &Value, keep: usize) -> (usize, Vec<u8>) {
    let mut sink = Measured { head: Vec::new(), keep, bytes: 0, limit: usize::MAX };
    serde_json::to_writer(&mut sink, value).expect("a JSON value serializes");
    (sink.bytes, sink.head)
}

fn fits(value: &Value, limit: usize) -> bool {
    serde_json::to_writer(Measured { head: Vec::new(), keep: 0, bytes: 0, limit }, value).is_ok()
}

enum Step {
    Index(usize),
    Key(String),
}

struct Biggest {
    size: usize,
    path: Vec<Step>,
}

fn cuttable(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.len() >= 4 && !(items.len() <= 4 && items.iter().all(Value::is_number)),
        Value::String(text) => text.len() > LONGEST_TEXT + MARKER_ROOM,
        _ => false,
    }
}

fn weigh(value: &Value, path: &mut Vec<Step>, best: &mut Option<Biggest>) -> usize {
    let size = match value {
        Value::Array(items) => {
            let mut sum = 1 + items.len();
            for (index, item) in items.iter().enumerate() {
                path.push(Step::Index(index));
                sum += weigh(item, path, best);
                path.pop();
            }
            sum
        }
        Value::Object(fields) => {
            let mut sum = 1 + fields.len();
            for (key, field) in fields {
                path.push(Step::Key(key.clone()));
                sum += key.len() + 3 + weigh(field, path, best);
                path.pop();
            }
            sum
        }
        Value::String(text) => text.len() + 2,
        other => other.to_string().len(),
    };
    if cuttable(value) && best.as_ref().is_none_or(|held| size > held.size) {
        let path = path.iter().map(|step| match step {
            Step::Index(index) => Step::Index(*index),
            Step::Key(key) => Step::Key(key.clone()),
        });
        *best = Some(Biggest { size, path: path.collect() });
    }
    size
}

fn shorten(value: &mut Value) {
    match value {
        Value::Array(items) => {
            let earlier = items.last().and_then(Value::as_str).and_then(|text| text.strip_prefix('+')?.split_once(" more of ")).and_then(|(dropped, total)| Some((dropped.parse::<usize>().ok()?, total.parse::<usize>().ok()?))).filter(|&(dropped, total)| dropped.checked_add(items.len() - 1) == Some(total));
            if earlier.is_some() {
                items.pop();
            }
            let total = earlier.map_or(items.len(), |(_, total)| total);
            let keep = (items.len() / 2).max(2);
            items.truncate(keep);
            items.push(json!(format!("+{} more of {total}", total - keep)));
        }
        Value::String(text) => {
            let mut end = (text.len() / 2).max(LONGEST_TEXT);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            let rest = text.len() - end;
            text.truncate(end);
            text.push_str(&format!("... (+{rest} chars)"));
        }
        _ => {}
    }
}

fn within<'a>(value: &'a mut Value, path: &[Step]) -> &'a mut Value {
    match path.split_first() {
        None => value,
        Some((Step::Index(index), rest)) => within(&mut value.as_array_mut().expect("the path leads through an array")[*index], rest),
        Some((Step::Key(key), rest)) => within(value.get_mut(key.as_str()).expect("the path leads through an object"), rest),
    }
}

fn cut_to(value: &Value, limit: usize) -> Option<Value> {
    let mut shorter = value.clone();
    while !fits(&shorter, limit) {
        let mut best = None;
        weigh(&shorter, &mut Vec::new(), &mut best);
        shorten(within(&mut shorter, &best?.path));
    }
    Some(shorter)
}

fn started(value: &Value, out: &mut Map<String, Value>) {
    let (bytes, head) = measure(value, RESULT_LIMIT / 4);
    if bytes <= RESULT_LIMIT {
        out.insert("result".into(), value.clone());
        return;
    }
    let start = head.utf8_chunks().next().map_or("", |chunk| chunk.valid());
    out.insert("result_start".into(), json!(start));
    out.insert("result_bytes".into(), json!(bytes));
    out.insert("hint".into(), json!(TOO_LARGE));
}

fn is_brief(value: &Value) -> bool {
    value["$falcon"] == "brief" && value.get("summary").is_some() && value.get("details").is_some() && value.as_object().is_some_and(|map| map.len() == 3)
}

fn fold_briefs(value: &mut Value) -> bool {
    if is_brief(value) {
        *value = value["summary"].take();
        return true;
    }
    match value {
        Value::Object(map) => map.values_mut().fold(false, |any, child| fold_briefs(child) | any),
        Value::Array(items) => items.iter_mut().fold(false, |any, child| fold_briefs(child) | any),
        _ => false,
    }
}

fn compacted(value: &Value, routes: &[&Value], outcome: &Outcome, out: &mut Map<String, Value>) {
    if is_brief(value) {
        let (bytes, _) = measure(&value["details"], 0);
        out.insert("detail_bytes".into(), json!(bytes));
        if bytes <= KEPT_BYTES {
            out.insert("result_kept".into(), json!(value["details"].to_string()));
        } else {
            out.insert("hint".into(), json!("Details exceed 1 MiB and were not kept. Filter them inside the script."));
        }
        let summary = &value["summary"];
        if !fits(summary, REPLY_RESULT_BYTES) {
            out.insert("summary_cut".into(), json!(true));
        }
        out.insert("result".into(), cut_to(summary, REPLY_RESULT_BYTES).unwrap_or_else(|| json!("Summary too large. Return fewer fields.")));
        return;
    }
    let (bytes, _) = measure(value, 0);
    let mut slim = value.clone();
    let nested = fold_briefs(&mut slim);
    if !nested && bytes <= REPLY_RESULT_BYTES {
        out.insert("result".into(), slim);
        return;
    }
    out.insert("result_bytes".into(), json!(bytes));
    let kept = bytes <= KEPT_BYTES;
    if nested {
        out.insert("nested_briefs".into(), json!(true));
    }
    if kept {
        out.insert("result_kept".into(), json!(value.to_string()));
    }
    let summed: Vec<&Value> = routes
        .iter()
        .copied()
        .filter(|route| route["run_id"].is_string() && (kept || route["pairs"].is_null()) && outcome.outputs.autoroute.iter().any(|digest| digest["run_id"] == route["run_id"]))
        .collect();
    let pointed = !summed.is_empty() && point_at(&mut slim, &summed, (!outcome.diff.is_empty()).then(|| json!(outcome.diff)).as_ref(), kept);
    let cut = !fits(&slim, REPLY_RESULT_BYTES);
    let rows = slim.is_array() || slim.as_object().is_some_and(|fields| fields.values().any(Value::is_array));
    let preview = if kept && cut && rows && !nested && !pointed { cut_to(&slim, REPLY_RESULT_BYTES / 3) } else { None };
    match preview.or_else(|| cut_to(&slim, REPLY_RESULT_BYTES)) {
        Some(shorter) => {
            out.insert("result".into(), shorter);
            if kept {
                out.insert("hint".into(), json!("long lists and texts are cut; filter or count in the script for the rest"));
            } else if cut || !pointed {
                out.insert("hint".into(), json!("too large to keep: slice in the script"));
            }
        }
        None => {
            let (_, head) = measure(&slim, REPLY_RESULT_BYTES);
            out.insert("result_start".into(), json!(head.utf8_chunks().next().map_or("", |chunk| chunk.valid())));
            out.insert("hint".into(), json!(TOO_LARGE));
        }
    }
}

fn point_at(value: &mut Value, routes: &[&Value], diff: Option<&Value>, kept: bool) -> bool {
    if let Some(route) = routes.iter().find(|route| same(value, route)) {
        *value = json!({"run_id": route["run_id"], "details": "see autoroute"});
        return true;
    }
    match value {
        Value::Array(items) => items.iter_mut().fold(false, |any, item| point_at(item, routes, diff, kept) | any),
        Value::Object(fields) => {
            let (mut any, mut applied) = (false, false);
            for (key, field) in fields.iter_mut() {
                let hit = point_at(field, routes, diff, kept);
                any |= hit;
                applied |= hit && key == "output";
            }
            if applied && diff.is_some_and(|diff| fields.get("diff").is_some_and(|own| same(own, diff))) {
                fields.remove("diff");
            } else if applied
                && kept
                && fields.get("revision").is_some_and(Value::is_u64)
                && let Some(own) = fields.get_mut("diff")
            {
                count_changes(own);
            }
            any
        }
        _ => false,
    }
}

fn count_changes(diff: &mut Value) {
    let item = |row: &Value| row.as_object().is_some_and(|row| row.len() == 3 && ["document", "id", "kind"].iter().all(|&key| row.get(key).is_some_and(Value::is_string)));
    for key in ["added", "modified", "removed"] {
        let Some(list) = diff.get_mut(key) else { continue };
        let Some(count) = list.as_array().filter(|rows| rows.len() > REPLY_CHANGE_ROWS && rows.iter().all(item)).map(Vec::len) else { continue };
        *list = json!({"count": count, "details": "see result_id"});
    }
}

pub fn changes(diff: &Diff) -> Value {
    let count = |changes: &[ItemChange]| {
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for change in changes {
            *kinds.entry(change.kind).or_default() += 1;
        }
        kinds
    };
    let mut out = Map::new();
    for (name, list) in [("added", &diff.added), ("modified", &diff.modified), ("removed", &diff.removed)] {
        if !list.is_empty() {
            out.insert(name.to_string(), json!(count(list)));
        }
    }
    Value::Object(out)
}

pub fn outcome(outcome: &Outcome) -> Value {
    reported(outcome, started, None)
}

pub fn reply(outcome: &Outcome) -> Value {
    let routes = returned_autoroutes(outcome);
    reported(outcome, |value, out| compacted(value, &routes, outcome, out), Some(&routes))
}

fn brief_route(digest: &Value) -> Value {
    let (Some(id), Some(rows)) = (digest["run_id"].as_str(), digest["failed"].as_array()) else { return digest.clone() };
    let mut out: Map<String, Value> = REPLY_ROUTE_FIELDS.iter().filter_map(|&key| Some((key.to_string(), digest.get(key)?.clone()))).collect();
    let shown: Vec<Value> = rows
        .iter()
        .take(REPLY_ROUTE_ROWS)
        .map(|row| Value::Object(REPLY_ROW_FIELDS.iter().filter_map(|&key| Some((key.to_string(), row.get(key)?.clone()))).collect()))
        .collect();
    let more = digest["failed_total"].as_u64().is_some_and(|total| total > shown.len() as u64);
    let cursor = more.then(|| format!("f_{}", shown.len()));
    let mut next: Vec<Value> = digest["next"].as_array().into_iter().flatten().filter(|call| call["query"].is_null()).cloned().collect();
    if let Some(cursor) = &cursor {
        next.push(json!({"query":"board.autoroute_failed", "args":{"run_id":id, "cursor":cursor}}));
    }
    out.insert("failed".into(), json!(shown));
    out.insert("failed_cursor".into(), json!(cursor));
    out.insert("next".into(), json!(next));
    for (group, keys) in [("summary", ["plane_splits", "drc_errors"]), ("intent", ["relaxed", "analog_close"])] {
        let said: Map<String, Value> = keys
            .iter()
            .filter_map(|&key| {
                let value = digest[group].get(key)?;
                let empty = value.is_null() || value.as_u64() == Some(0) || value.as_array().is_some_and(Vec::is_empty) || value.as_object().is_some_and(Map::is_empty);
                (!empty).then(|| (key.to_string(), value.clone()))
            })
            .collect();
        if !said.is_empty() {
            out.insert(group.into(), Value::Object(said));
        }
    }
    if digest["intent_omitted"] == true {
        out.insert("intent_omitted".into(), json!(true));
    }
    Value::Object(out)
}

fn returned_autoroutes(outcome: &Outcome) -> Vec<&Value> {
    let Ok(Some(returned)) = &outcome.result else { return Vec::new() };
    outcome.reports.iter().filter(|report| report.command == "board.autoroute" && holds(returned, &report.output)).map(|report| &report.output).collect()
}

fn holds(value: &Value, output: &Value) -> bool {
    same(value, output)
        || match value {
            Value::Array(items) => items.iter().any(|item| holds(item, output)),
            Value::Object(fields) => fields.values().any(|field| holds(field, output)),
            _ => false,
        }
}

fn same(script: &Value, engine: &Value) -> bool {
    match (script, engine) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(key, a)| b.get(key).is_some_and(|b| same(a, b))),
        _ => script == engine,
    }
}

fn reported(outcome: &Outcome, shown: impl Fn(&Value, &mut Map<String, Value>), replying: Option<&[&Value]>) -> Value {
    let mut out = Map::new();
    out.insert("ok".into(), json!(outcome.result.is_ok()));
    let returned = match &outcome.result {
        Ok(Some(value)) => {
            shown(value, &mut out);
            Some(value.clone())
        }
        Ok(None) => {
            out.insert("result".into(), Value::Null);
            None
        }
        Err(failure) => {
            out.insert("failure".into(), serde_json::to_value(failure).expect("a failure serializes"));
            None
        }
    };
    if !outcome.logs.lines.is_empty() {
        out.insert("logs".into(), json!(outcome.logs.lines));
    }
    if outcome.logs.dropped > 0 {
        out.insert("logs_dropped".into(), json!(outcome.logs.dropped));
    }
    if !outcome.logs.warnings.is_empty() {
        out.insert("warnings".into(), json!(outcome.logs.warnings));
    }
    if outcome.logs.warnings_dropped > 0 {
        out.insert("warnings_dropped".into(), json!(outcome.logs.warnings_dropped));
    }
    for (key, removed) in [("files_written", false), ("files_removed", true)] {
        let paths: Vec<&String> = outcome.logs.files.iter().filter(|(_, gone)| **gone == removed).map(|(path, _)| path).collect();
        if paths.len() > LISTED_FILES {
            out.insert(format!("{key}_total"), json!(paths.len()));
        }
        if !paths.is_empty() {
            out.insert(key.into(), json!(paths[..paths.len().min(LISTED_FILES)]));
        }
    }
    if outcome.logs.files_untracked {
        out.insert("files_untracked".into(), json!(true));
    }
    if !outcome.diff.is_empty() {
        out.insert("changes".into(), changes(&outcome.diff));
    } else if let Some(note) = &outcome.outputs.unchanged_edit {
        out.insert("changes".into(), json!("none"));
        out.insert("undo".into(), json!(note));
    }
    let whole = !out.contains_key("result_bytes");
    let said: Vec<Value> = if whole { replying.unwrap_or_default().iter().map(|output| autoroute_digest(output, AUTOROUTE_ROWS)).collect() } else { Vec::new() };
    let mut autoroute: Vec<Value> = outcome
        .outputs
        .autoroute
        .iter()
        .filter(|digest| !said.contains(digest))
        .map(|digest| if replying.is_some() { brief_route(digest) } else { digest.clone() })
        .collect();
    if let Some(copper) = &outcome.outputs.final_copper {
        out.insert("final_copper".into(), copper.clone());
        if replying.is_some() {
            for route in &mut autoroute {
                if let Some(row) = route.as_object_mut()
                    && row.remove("board_copper").is_some()
                {
                    row.insert("stage".into(), json!("router pass"));
                }
            }
        }
    }
    if !autoroute.is_empty() {
        let autoroute = if autoroute.len() == 1 { autoroute.remove(0) } else { json!(autoroute) };
        out.insert("autoroute".into(), autoroute);
    }
    let repeated = |report: &Report| {
        replying.is_some()
            && report.command == "board.autoroute"
            && (report.output["stopped"].is_null() || report.output["continue_id"].is_string())
            && outcome.outputs.autoroute.contains(&autoroute_digest(&report.output, AUTOROUTE_ROWS))
    };
    let left_entries = |report: &Report| report.digest["left"].as_array().cloned().unwrap_or_default();
    let undone: usize = outcome
        .reports
        .iter()
        .map(|report| left_entries(report).len() + report.digest["left_more"].as_u64().unwrap_or(0) as usize)
        .sum();
    if undone > 0 {
        let left: Vec<Value> = outcome
            .reports
            .iter()
            .filter(|report| !repeated(report))
            .flat_map(|report| {
                left_entries(report).into_iter().map(|entry| {
                    let mut entry = entry.as_object().cloned().unwrap_or_default();
                    entry.insert("command".to_string(), json!(report.command));
                    Value::Object(entry)
                })
            })
            .take(5)
            .collect();
        if !left.is_empty() {
            out.insert("left".into(), json!(left));
        }
        out.insert("left_undone".into(), json!(undone));
    }
    let same_fill = |a: &Report, b: &Report| {
        replying.is_some()
            && a.command == "zone.fill"
            && b.command == a.command
            && a.output["refill_converged"] == true
            && a.digest["refused"] == 0
            && a.output["warnings"].is_null()
            && a.output == b.output
    };
    let reports: Vec<Value> = outcome
        .reports
        .chunk_by(same_fill)
        .filter(|group| !repeated(&group[0]) && returned.as_ref() != Some(&group[0].output))
        .map(|group| {
            let report = &group[0];
            let mut row = json!({ "command": report.command });
            if group.len() > 1 {
                row["times"] = json!(group.len());
            }
            if let Some(fields) = report.digest.as_object() {
                row.as_object_mut().expect("a report row is an object").extend(fields.iter().map(|(key, value)| (key.clone(), value.clone())));
            }
            row
        })
        .collect();
    if !reports.is_empty() {
        out.insert("reports".into(), json!(reports));
    }
    if !outcome.outputs.changed.is_empty() {
        out.insert("changed".into(), json!(outcome.outputs.changed));
    }
    if !outcome.outputs.files.is_empty() {
        out.insert("files".into(), json!(outcome.outputs.files));
    }
    let ms = |spent: std::time::Duration| (spent.as_secs_f64() * 10_000.0).round() / 10.0;
    out.insert("ms".into(), json!({ "script": ms(outcome.timing.script), "engine": ms(outcome.timing.engine) }));
    Value::Object(out)
}

const FOOTPRINT_WIZARD: &str = "footprint wizard: loads, not run by Falcon";
const WIZARD_BASES: [&str; 3] = ["FootprintWizardPlugin", "FootprintWizard", "HelpfulFootprintWizardPlugin"];
const SCANNED_ENTRIES: usize = 500;
const SCANNED_BYTES: u64 = 1 << 20;
const SCANNED_DEPTH: u32 = 3;

fn declares_a_wizard(source: &str) -> bool {
    source.match_indices("class ").any(|(at, keyword)| {
        let indent = source[..at].rsplit('\n').next().unwrap_or_default();
        let Some((name, rest)) = source[at + keyword.len()..].split_once('(') else { return false };
        indent.trim().is_empty()
            && name.trim().chars().all(|c| c.is_alphanumeric() || c == '_')
            && rest.split_once(')').is_some_and(|(bases, _)| bases.split(',').any(|base| WIZARD_BASES.contains(&base.trim().rsplit('.').next().unwrap_or_default())))
    })
}

fn holds_a_wizard(path: &Path, depth: u32, budget: &mut usize) -> bool {
    let Some(left) = budget.checked_sub(1) else { return false };
    *budget = left;
    if path.is_dir() {
        return depth < SCANNED_DEPTH && std::fs::read_dir(path).into_iter().flatten().flatten().any(|entry| holds_a_wizard(&entry.path(), depth + 1, budget));
    }
    path.extension().is_some_and(|extension| extension == "py")
        && path.metadata().is_ok_and(|data| data.len() <= SCANNED_BYTES)
        && std::fs::read_to_string(path).is_ok_and(|source| declares_a_wizard(&source))
}

pub fn footprint_wizard(dir: &Path) -> Option<&'static str> {
    holds_a_wizard(dir, 0, &mut { SCANNED_ENTRIES }).then_some(FOOTPRINT_WIZARD)
}

pub fn listing(registry: &Registry) -> Value {
    let plugins: Vec<Value> = registry
        .plugins()
        .iter()
        .map(|plugin| {
            let manifest = &plugin.manifest;
            let params: Vec<String> = manifest.params.iter().map(|param| format!("{}: {}", param.name, param.kind.name())).collect();
            let mut row = json!({
                "id": manifest.id,
                "name": manifest.name,
                "version": manifest.version,
                "description": manifest.description,
                "runtime": manifest.runtime,
                "mounts": manifest.mounts,
                "scope": plugin.scope.name(),
                "trust": trust::state(plugin).name(),
                "params": params.join(", "),
                "dir": plugin.dir.display().to_string(),
            });
            if manifest.runtime == Runtime::Python
                && let Some(line) = footprint_wizard(&plugin.dir)
            {
                row["footprint_wizard"] = json!(line);
            }
            row
        })
        .collect();
    let mut out = json!({ "count": plugins.len(), "plugins": plugins });
    let broken: Vec<Value> = registry.broken().iter().map(|broken| json!({ "id": broken.id, "dir": broken.dir.display().to_string(), "failure": broken.failure })).collect();
    if !broken.is_empty() {
        out["broken"] = json!(broken);
    }
    let wizards: Vec<Value> = registry
        .roots()
        .flat_map(|root| std::fs::read_dir(root).into_iter().flatten().flatten())
        .map(|entry| entry.path())
        .filter(|path| !path.join(FILE_NAME).is_file())
        .filter_map(|path| footprint_wizard(&path).map(|line| json!({ "path": path.display().to_string(), "footprint_wizard": line })))
        .collect();
    if !wizards.is_empty() {
        out["footprint_wizards"] = json!(wizards);
    }
    if plugins.is_empty() && broken.is_empty() {
        out["folders"] = json!(registry.roots().map(|root| root.display().to_string()).collect::<Vec<_>>());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn returned(value: Value) -> Outcome {
        Outcome { result: Ok(Some(value)), logs: Default::default(), diff: Default::default(), revision: 0, parked: None, timing: Default::default(), outputs: Default::default(), reports: Vec::new() }
    }

    fn bytes_of(value: &Value) -> usize {
        value.to_string().len()
    }

    #[test]
    fn clean_refills_share_a_receipt_without_masking_a_failed_fill_or_changing_the_raw_log() {
        let mut run = returned(json!("done"));
        for complete in [true, true, true, false, false, true] {
            let output = json!({"zones":2, "refill_converged":complete, "refused":[]});
            let (command, digest) = crate::digest::digest("zone.fill", &output).unwrap();
            run.reports.push(Report { command: command.to_owned(), output, digest });
        }
        assert_eq!(outcome(&run)["reports"].as_array().unwrap().len(), 6);
        let rows = &reply(&run)["reports"];
        assert_eq!(rows.as_array().unwrap().len(), 4, "{rows}");
        assert_eq!(rows[0]["times"], 3);
        assert_eq!(rows[1]["refill_converged"], false);
        assert_eq!(rows[2]["refill_converged"], false);
        assert_eq!(rows[3], json!({"command":"zone.fill", "zones":2, "refused":0}));
    }

    #[test]
    fn list_names_a_footprint_wizard_as_loaded_and_not_run() {
        let root = crate::testing::scratch("wizards");
        std::fs::create_dir_all(root.join("w")).unwrap();
        std::fs::write(root.join("w/falcon-plugin.toml"), "id='w'\nname='W'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(root.join("w/p.py"), "import pcbnew\n\nclass Q(pcbnew.FootprintWizardPlugin):\n    pass\n").unwrap();
        std::fs::write(root.join("loose.py"), "class L(\n    FootprintWizardBase.FootprintWizard\n):\n    pass\n").unwrap();
        std::fs::write(root.join("action.py"), "# class X(FootprintWizard)\nclass A(pcbnew.ActionPlugin):\n    pass\n").unwrap();
        let listed = listing(&Registry::at(None, root.clone()));
        assert_eq!(listed["plugins"][0]["footprint_wizard"], FOOTPRINT_WIZARD);
        assert_eq!(listed["footprint_wizards"], json!([{ "path": root.join("loose.py").display().to_string(), "footprint_wizard": FOOTPRINT_WIZARD }]));
    }

    #[test]
    fn a_brief_preserves_exact_evidence_and_does_not_claim_to_keep_oversized_details() {
        let details = json!({"list": ["部品".repeat(5000), {"C1": [1, 2]}]});
        let run = |details| returned(json!({"$falcon":"brief", "summary":{"count":2}, "details": details}));
        let report = reply(&run(details.clone()));
        assert_eq!(report["result"], json!({"count":2}));
        assert_eq!(report["result_kept"], details.to_string());
        let large = json!({"measurements": ["電".repeat(155_000), {"last": [12, 34]}]});
        let report = reply(&run(large.clone()));
        assert_eq!(report["result"], json!({"count":2}));
        assert_eq!(report["result_kept"].as_str().map(str::len), Some(large.to_string().len()));
        assert_eq!(serde_json::from_str::<Value>(report["result_kept"].as_str().unwrap()).unwrap(), large);
        let too_big = reply(&run(json!("x".repeat(1_048_575))));
        assert_eq!(too_big["detail_bytes"], 1_048_577);
        assert!(too_big.get("result_kept").is_none() && too_big["hint"].as_str().unwrap().contains("not kept"), "{too_big}");
    }

    #[test]
    fn nested_briefs_keep_the_original_evidence_and_sibling_results() {
        let brief = json!({"$falcon":"brief", "summary":3, "details":[1,2,3]});
        let full = json!({"one":brief, "others":[brief,42], "field":{"summary":8,"details":9}});
        let shown = reply(&returned(full.clone()));
        assert_eq!(shown["result"], json!({"one":3,"others":[3,42],"field":{"summary":8,"details":9}}));
        assert_eq!(shown["result_kept"], full.to_string());
    }

    #[test]
    fn inspect_links_board_placement_with_pad_assignments_in_mm_without_a_second_script() {
        let path = crate::testing::scratch("inspect-layout").join("a.kicad_pcb");
        let board = crate::tests::BOARD.replace("(net 0 \"\")", "(net 0 \"\") (net 1 \"SIG\")")
            .replace("\n\t)\n)", r#"
        (pad "1" smd rect (at 2 -1) (size 1 1) (layers "F.Cu") (net 1 "SIG") (uuid "aaaa1111-0000-4000-8000-000000000001"))
        (pad "2" smd rect (at -2 1) (size 1 1) (layers "F.Cu") (uuid "aaaa1111-0000-4000-8000-000000000002"))
    )
)"#);
        std::fs::write(&path, board).unwrap();
        let mut engine = falcon_engine::core::Engine::open(&path).unwrap();
        let before = engine.revision();
        let show = |engine: &mut _, options| reply(&crate::tests::go(engine, &format!("return falcon.inspect({options})"), crate::Mode::Apply));
        let plain = show(&mut engine, "{checks:['drc']}");
        let with = show(&mut engine, "{checks:['drc'],layout:true}");
        assert_eq!(with["result"]["layout"]["parts_mm"], json!([["R1","10k",110.13,110.27,"front",0]]));
        assert_eq!(with["result"]["layout"]["board_nets"], json!([["SIG","R1.1"]]));
        assert_eq!(with["result"]["drc"], plain["result"]["drc"]);
        let full: Value = serde_json::from_str(with["result_kept"].as_str().unwrap()).unwrap();
        let layout = &full["layout"];
        assert_eq!(layout["parts"][0]["footprint"], "R");
        assert_eq!(layout["parts"][0]["id"], "22222222-2222-2222-2222-222222222222");
        let pads = layout["pads"].as_array().unwrap();
        assert_eq!(pads.len(), 2);
        assert_eq!(pads[0]["pad"], "R1.1");
        assert_eq!(pads[0]["x"], 112.13);
        assert_eq!(pads[0]["y"], 109.27);
        assert_eq!(pads[1]["pad"], "R1.2");
        assert_eq!(engine.revision(), before);
        assert!(plain["result"].get("layout").is_none());
    }

    #[test]
    fn a_partial_pad_page_never_looks_like_a_complete_netlist() {
        let path = crate::testing::scratch("inspect-layout-cap").join("a.kicad_pcb");
        let mut board = crate::tests::BOARD.split("\n\t)\n)").next().unwrap().replace("(net 0 \"\")", "(net 0 \"\") (net 1 \"VCC\")");
        for i in 1..=201 {
            board.push_str(&format!(r#"
        (pad "{i}" smd rect (at {i} 0) (size 0.3 0.3) (layers "F.Cu") (net 1 "VCC") (uuid "aaaa1111-0000-4000-8000-{i:012}"))"#));
        }
        board.push_str("\n\t)\n)");
        std::fs::write(&path, board).unwrap();
        let mut engine = falcon_engine::core::Engine::open(&path).unwrap();
        let report = reply(&crate::tests::go(&mut engine, "return falcon.inspect({checks:['review'],layout:true})", crate::Mode::Apply));
        let layout = &report["result"]["layout"];
        assert_eq!(layout["pads_more"], 9);
        assert!(layout.get("board_nets").is_none());
        let full: Value = serde_json::from_str(report["result_kept"].as_str().unwrap()).unwrap();
        assert_eq!(full["layout"]["pads"].as_array().unwrap().len(), 192);
        assert_eq!(full["layout"]["pads_more"], 9);
        assert!(report.get("summary_cut").is_none());
    }

    #[test]
    fn a_review_links_rules_on_the_same_piece_of_copper_without_merging_neighbours() {
        let dir = crate::testing::scratch("inspect-related");
        let mut board = crate::tests::BOARD.split("(footprint").next().unwrap().replace("(net 0 \"\")", "(net 0 \"\") (net 1 \"SIG\") (net 2 \"RET\")");
        let thin = "aaaaaaaa-0000-4444-8888-000000000001";
        board.push_str(&format!(r#"
            (segment (start 105 116) (end 125 116) (width 0.1) (layer "F.Cu") (net 1) (uuid "{thin}"))
            (segment (start 105 120) (end 125 120) (width 0.3) (layer "F.Cu") (net 2) (uuid "bbbbbbbb-0000-4444-8888-000000000002")))"#));
        std::fs::write(dir.join("t.kicad_pcb"), board).unwrap();
        let project = dir.join("t.kicad_pro");
        std::fs::write(&project, r#"{"board":{"design_settings":{"rules":{"min_track_width":0.2}}}}"#).unwrap();
        let mut engine = falcon_engine::core::Engine::open(&project).unwrap();
        let mut inspect = |opts: &str| reply(&crate::tests::go(&mut engine, &format!("return falcon.inspect({opts})"), crate::Mode::Apply));
        let result = inspect("{checks:['drc']}");
        let drc = &result["result"]["drc"];
        assert_eq!(drc["related"], json!([{ "id": thin, "net": "SIG", "rules": ["track_width", "track_dangling"] }]));
        let full: Value = serde_json::from_str(result["result_kept"].as_str().unwrap()).unwrap();
        assert_eq!(full["drc"]["track_dangling"].as_array().unwrap().len(), 2);
        assert_eq!(result["result"]["ignored_rules"]["drc"], full["ignored_rules"]["drc"]);
        for request in ["{samples:0}", "{rules:['track_width']}"] {
            let focused = inspect(request);
            assert!(focused["result"]["drc"].get("related").is_none());
            assert_eq!(focused["result"]["drc"]["errors"], drc["errors"]);
        }
    }

    #[test]
    fn inspect_reports_the_marker_not_the_track_start_and_flags_capped_counts() {
        let dir = crate::testing::scratch("inspect-tracks");
        let mut board = crate::tests::BOARD.split("(footprint").next().unwrap().replace("(net 0 \"\")", "(net 0 \"\") (net 1 \"A\")");
        for i in 0..205 {
            let y = 101.0 + i as f64 / 10.0;
            board.push_str(&format!(r#"(segment (start 105 {y}) (end 125 {y}) (width 0.01) (layer "F.Cu") (net 1) (uuid "22222222-2222-2222-2222-{i:012}"))"#));
        }
        board.push(')');
        std::fs::write(dir.join("t.kicad_pcb"), board).unwrap();
        let project = dir.join("t.kicad_pro");
        std::fs::write(&project, r#"{"board":{"design_settings":{"rules":{"min_track_width":0.2}}}}"#).unwrap();
        let mut engine = falcon_engine::core::Engine::open(&project).unwrap();
        let answer = crate::tests::go(&mut engine, r#"
            const checked = falcon.inspect({checks:["drc","routing"],refill:true});
            if (!checked.drc || checked.drc !== checked.summary.drc || Object.keys(checked).includes("drc"))
                throw Error("Direct DRC access must reuse the summary without duplicating it");
            return checked;
        "#, crate::Mode::Apply);
        let report = reply(&answer);
        let drc = &report["result"]["drc"];
        assert_eq!(drc["errors_overflowed"], true);
        assert_eq!(drc["warnings_overflowed"], true);
        let width = drc["rules"].as_array().unwrap().iter().find(|row| row["rule"] == "track_width").unwrap();
        assert_eq!(width["count"], 199);
        assert_eq!(width["nets"], json!(["A"]));
        let identity = width["ids"][0].as_str().expect("the offending track");
        assert!(identity.starts_with("22222222-2222-2222-2222-") && identity[24..].parse::<usize>().is_ok_and(|n| n < 205), "{width}");
        assert_eq!(width["at_mm"][0].as_f64(), Some(115.0));
        let full: Value = serde_json::from_str(report["result_kept"].as_str().unwrap()).unwrap();
        assert_eq!(full["drc"]["track_width"][0]["at"], width["at_mm"]);
        assert_eq!(full["drc"]["track_width"][0]["items"][0]["id"], identity);
        let index = full["drc"]["rules"].as_array().unwrap().iter().find(|row| row["rule"] == "track_width").unwrap();
        assert_eq!(index["nets"], json!(["A"]));
        assert_eq!(full["drc"]["track_width"][0]["items"][0]["layer"], "F.Cu");
        assert_eq!(full["drc"]["zone_fill"]["settings"], "live project");
        assert_eq!(full["routing"]["by_net"][0]["width_mm"], json!([0.01, 0.01]));
        assert_eq!(full["routing"]["by_net"][0]["length_mm"], 4100.0);
        assert_eq!(index["count"], 199);
        assert_eq!(full["drc"]["parity"], json!([]));
        assert_eq!(index["at_mm"], width["at_mm"]);
        assert_eq!(full["drc"]["unconnected"][0]["rule"], "unconnected_items");
        assert_eq!(full["drc"]["unconnected"][0]["at_mm"], full["drc"]["unconnected_items"][0]["at"]);
        assert_eq!(full["ignored_rules"]["drc"].as_array().unwrap().len() as u64, drc["ignored_rules"].as_u64().unwrap());
        let capped = reply(&crate::tests::go(&mut engine, r#"return falcon.inspect({checks:["drc"],samples:50,per_rule:500})"#, crate::Mode::Apply));
        assert_eq!(capped["result"]["limits"], json!({"samples":20,"per_rule":199}));
        assert_eq!(capped["result"]["drc"]["errors_overflowed"], true);
        let markers: Value = serde_json::from_str(capped["result_kept"].as_str().unwrap()).unwrap();
        assert_eq!(markers["drc"]["track_width"].as_array().unwrap().len(), 199);
        let limited = reply(&crate::tests::go(&mut engine, r#"return falcon.inspect({checks:["drc"],per_rule:2})"#, crate::Mode::Apply));
        let evidence: Value = serde_json::from_str(limited["result_kept"].as_str().unwrap()).unwrap();
        assert_eq!(evidence["drc"]["track_width"].as_array().unwrap().len(), 2);
        assert_eq!(limited["result"]["drc"]["rules"], drc["rules"]);
        assert_eq!(limited["result"]["drc"]["omitted"]["track_width"], 197);
        let focused = reply(&crate::tests::go(&mut engine, r#"return falcon.inspect({checks:["drc"],rules:["track_width"],per_rule:2})"#, crate::Mode::Apply));
        let brief = &focused["result"]["drc"];
        assert_eq!(brief["rules"].as_array().unwrap().len(), 1);
        assert_eq!(brief["rules"][0]["nets"], json!(["A"]));
        assert_eq!(brief["rules"][0]["count"], 199);
        assert_eq!(brief["errors"], drc["errors"]);
        assert_eq!(brief["other_groups"], drc["rules"].as_array().unwrap().len() - 1);
        let kept: Value = serde_json::from_str(focused["result_kept"].as_str().unwrap()).unwrap();
        assert_eq!(kept["drc"]["unconnected"][0]["rule"], "unconnected_items");
    }

    #[test]
    fn a_long_net_name_never_pushes_rule_counts_out_of_an_inspection() {
        let dir = crate::testing::scratch("inspect-long-name");
        let net = "电源".repeat(720);
        let mut board = crate::tests::BOARD.split("(footprint").next().unwrap().replace("(net 0 \"\")", &format!("(net 0 \"\") (net 1 \"{net}\")"));
        for i in 0..2 {
            let y = 102 + i;
            board.push_str(&format!(r#"(segment (start 105 {y}) (end 125 {y}) (width 0.01) (layer "F.Cu") (net 1) (uuid "22222222-2222-2222-2222-{i:012}"))"#));
        }
        board.push(')');
        std::fs::write(dir.join("t.kicad_pcb"), board).unwrap();
        let project = dir.join("t.kicad_pro");
        std::fs::write(&project, r#"{"board":{"design_settings":{"rules":{"min_track_width":0.2}}}}"#).unwrap();
        let mut engine = falcon_engine::core::Engine::open(&project).unwrap();
        let result = reply(&crate::tests::go(&mut engine, r#"return falcon.inspect({checks:["drc"]})"#, crate::Mode::Apply));
        let drc = &result["result"]["drc"];
        let counts = drc["rules"].as_array().unwrap().iter().map(|row| (row["rule"].as_str().unwrap(), row["count"].as_u64().unwrap())).collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(counts["track_width"], 2);
        assert_eq!(counts["track_dangling"], 2);
        assert_eq!(counts["unconnected_items"], 1);
        assert!(result.get("summary_cut").is_none());
        assert!(drc["examples_omitted"].as_u64().unwrap() >= 2);
        let retained: Value = serde_json::from_str(result["result_kept"].as_str().unwrap()).unwrap();
        assert_eq!(retained["drc"]["track_width"][0]["items"][0]["net"], net);
    }

    #[test]
    fn inspect_only_runs_requested_checks_and_refuses_conflicting_options() {
        let mut engine = crate::tests::engine("inspect-subset");
        let answer = crate::tests::go(&mut engine, r#"return falcon.inspect({checks:["review"]})"#, crate::Mode::Apply);
        let report = reply(&answer);
        let full: Value = serde_json::from_str(report["result_kept"].as_str().unwrap()).unwrap();
        assert_eq!(report["result"]["checks"], json!(["review"]));
        assert_eq!(full["review"]["findings"], json!([]));
        for key in ["drc", "erc"] {
            assert!(full.get(key).is_none() && report["result"].get(key).is_none());
        }
        for options in ["{checks:[]}", "{checks:['drc','drc']}", "{checks:['erc'],refill:true}", "{checks:['bad']}", "{samples:null}", "{samples:-1}", "{per_rule:0}", "{per_rule:0.5}", "{rules:[]}", "{rules:['']}", "{checks:['review'],rules:['track_width']}"] {
            let answer = crate::tests::go(&mut engine, &format!("return falcon.inspect({options})"), crate::Mode::Apply);
            let failure = answer.result.unwrap_err();
            assert_eq!(failure.error, "bad arguments", "{options}");
            assert_eq!(failure.target.split(',').next(), Some("falcon.inspect"), "{options}");
        }
    }

    #[test]
    fn inspect_reports_board_scope_and_keeps_evidence_without_editing() {
        let mut engine = crate::tests::engine("inspect-scope");
        let before = engine.revision();
        let answer = crate::tests::go(&mut engine, "return falcon.inspect()", crate::Mode::Apply);
        let report = reply(&answer);
        let shown = &report["result"];
        assert_eq!(shown["board"]["parts"], 1, "{report}");
        assert_eq!(shown["erc"], "no readable schematic");
        assert_eq!(shown["drc"]["coverage"]["tracks"], "all");
        assert_eq!(shown["drc"]["coverage"]["zones"], "as_filled");
        let full: Value = serde_json::from_str(report["result_kept"].as_str().unwrap()).unwrap();
        assert_eq!(full["summary"]["board"]["refs"], "R1");
        assert_eq!(engine.revision(), before);
        assert!(answer.diff.is_empty());
    }

    #[test]
    fn a_large_result_is_compacted_to_the_reply_budget_and_says_its_size() {
        let parts: Vec<_> = (0..400).map(|n| json!({ "ref": format!("R{n}"), "at": [n as f64 * 1.27, 2.54] })).collect();
        let result = json!({ "count": 400, "parts": parts });
        let report = reply(&returned(result.clone()));
        assert!(bytes_of(&report["result"]) <= REPLY_RESULT_BYTES, "{report}");
        assert_eq!(report["result_bytes"], json!(bytes_of(&result)));
        assert_eq!(report["result"]["count"], json!(400));
        let shown = report["result"]["parts"].as_array().unwrap();
        assert_eq!(shown[0], json!({ "ref": "R0", "at": [0.0, 2.54] }));
        assert_eq!(shown.last().unwrap(), &json!(format!("+{} more of 400", 400 - (shown.len() - 1))));
        let small = json!({ "count": 3, "refs": ["R1", "R2", "R3"] });
        let report = reply(&returned(small.clone()));
        assert_eq!(report["result"], small);
        assert!(report.get("hint").is_none() && report.get("result_bytes").is_none());
    }

    #[test]
    fn a_compacted_result_keeps_its_points_and_boxes_whole() {
        let zones: Vec<_> = (0..200).map(|n| json!({ "net": format!("N{n}"), "box": [n, n + 1, n + 2, n + 3], "at": [n, n] })).collect();
        let report = reply(&returned(json!({ "zones": zones })));
        let shown = report["result"]["zones"].as_array().unwrap();
        assert!(shown.len() < 200, "{report}");
        assert_eq!(shown[0], json!({ "net": "N0", "box": [0, 1, 2, 3], "at": [0, 0] }));
    }

    #[test]
    fn the_budget_is_spent_on_the_biggest_list_and_leaves_a_short_one_whole() {
        let pads: Vec<_> = (1..=14).map(|n| json!({ "number": n.to_string(), "net": format!("N{n}"), "x": n * 1270, "y": 2540 })).collect();
        let violations: Vec<_> = (0..300).map(|n| json!({ "rule": "clearance", "text": format!("Clearance violation between track {n} and pad {n}"), "at": [n, n] })).collect();
        let result = json!({ "u2_pads": pads, "violations": violations, "errors": 300 });
        let report = reply(&returned(result.clone()));
        assert_eq!(report["result"]["u2_pads"], result["u2_pads"], "{report}");
        assert!(report["result"]["violations"].as_array().unwrap().len() < 300);
        assert!(bytes_of(&report["result"]) <= REPLY_RESULT_BYTES);
    }

    #[test]
    fn a_list_of_the_script_that_ends_like_a_cut_marker_is_cut_as_any_other_list() {
        let mut rows: Vec<Value> = (0..400).map(|n| json!(format!("row {n} of the script's own list"))).collect();
        rows.push(json!("+5 more of 3"));
        let report = reply(&returned(json!({ "rows": rows })));
        let shown = report["result"]["rows"].as_array().unwrap();
        assert_eq!(shown[0], json!("row 0 of the script's own list"));
        assert!(shown.last().unwrap().as_str().unwrap().ends_with("more of 401"), "{report}");
        assert!(bytes_of(&report["result"]) <= REPLY_RESULT_BYTES);
    }

    #[test]
    fn a_long_text_is_cut_only_as_far_as_the_budget_needs() {
        let table = (0..60).map(|n| format!("R{n} {n}.5 {n}.25 0 f")).collect::<Vec<_>>().join("\n");
        assert!(table.len() > 160 && table.len() < REPLY_RESULT_BYTES);
        let report = reply(&returned(json!({ "table": table.clone() })));
        assert_eq!(report["result"]["table"], json!(table));
        let long = "x".repeat(10_000);
        let report = reply(&returned(json!({ "table": long })));
        let shown = report["result"]["table"].as_str().unwrap();
        assert!(shown.len() > 1_000 && shown.len() <= REPLY_RESULT_BYTES && shown.contains("(+"), "{}", shown.len());
    }

    #[test]
    fn a_result_that_cannot_be_cut_to_the_budget_shows_its_start() {
        let wide: Map<String, Value> = (0..2000).map(|n| (format!("key{n}"), json!(n))).collect();
        let result = Value::Object(wide);
        let report = reply(&returned(result.clone()));
        assert!(report.get("result").is_none());
        assert_eq!((&report["result_bytes"], &report["hint"]), (&json!(bytes_of(&result)), &json!(TOO_LARGE)));
        assert_eq!(report["result_start"], json!(&result.to_string()[..REPLY_RESULT_BYTES]));
    }

    #[test]
    fn a_cut_result_keeps_the_full_value_for_the_session_and_a_huge_one_does_not() {
        let parts: Vec<_> = (0..800).map(|n| json!({ "ref": format!("R{n}") })).collect();
        let result = json!({ "parts": parts });
        assert!(bytes_of(&result) > REPLY_RESULT_BYTES && bytes_of(&result) <= RESULT_LIMIT, "{}", bytes_of(&result));
        let report = reply(&returned(result.clone()));
        assert_eq!(report["result_kept"], json!(result.to_string()));
        let refs = |bytes: usize| json!({ "refs": ["R".repeat(bytes - r#"{"refs":[""]}"#.len())] });
        let full = refs(1_048_576);
        let report = reply(&returned(full.clone()));
        assert_eq!(report["result_bytes"], 1_048_576);
        assert_eq!(report["result_kept"], full.to_string());
        let report = reply(&returned(refs(1_048_577)));
        assert_eq!(report["result_bytes"], 1_048_577);
        assert!(report.get("result_kept").is_none(), "{report}");
        assert_eq!(report["hint"], json!("too large to keep: slice in the script"));
    }

    #[test]
    fn the_budgets_hold_to_the_byte() {
        for (limit, shown) in [(REPLY_RESULT_BYTES, reply as fn(&Outcome) -> Value), (RESULT_LIMIT, outcome)] {
            let numbers = |bytes: usize| {
                let mut list = vec![json!(1); (bytes - 1) / 2];
                if bytes % 2 == 0 {
                    list[0] = json!(10);
                }
                Value::Array(list)
            };
            assert_eq!((bytes_of(&numbers(limit)), bytes_of(&numbers(limit + 1))), (limit, limit + 1));
            assert_eq!(shown(&returned(numbers(limit)))["result"], numbers(limit));
            assert_eq!(shown(&returned(numbers(limit + 1)))["result_bytes"], json!(limit + 1));
        }
    }

    #[test]
    fn outside_a_reply_a_result_over_the_limit_keeps_its_start_on_a_character() {
        let text = "é".repeat(20_000);
        let whole = Value::String(text).to_string();
        let report = outcome(&returned(serde_json::from_str(&whole).unwrap()));
        let mut end = RESULT_LIMIT / 4;
        while !whole.is_char_boundary(end) {
            end -= 1;
        }
        assert_eq!(report["result_start"], json!(&whole[..end]));
        assert_eq!(report["result_bytes"], json!(whole.len()));
        assert!(report.get("result").is_none());
    }
}

#[cfg(test)]
#[path = "report_autoroute_tests.rs"]
mod autoroute_tests;
