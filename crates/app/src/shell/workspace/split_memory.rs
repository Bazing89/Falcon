use std::path::Path;

use serde_json::{Value, json};

use super::split::{self, Split};
use super::{State, View};
use crate::falcon_json;
use crate::shell::dock;

const LIMIT: usize = 50;

fn project_key(s: &State) -> Option<String> {
    let path = &s.engine.as_ref()?.project.as_ref()?.path;
    let path = path.canonicalize().unwrap_or_else(|_| path.clone());
    path.into_os_string().into_string().ok()
}

fn settings_dir() -> Option<std::path::PathBuf> {
    if crate::dialogs::session_only() { None } else { falcon_engine::project::user_settings_dir() }
}

pub(super) fn save(s: &State) {
    let Some(dir) = settings_dir() else { return };
    let Some(key) = project_key(s) else { return };
    if let Err(error) = write(&dir, key, *s.split) {
        eprintln!("falcon: could not save the split view to kelvin.json: {error}");
    }
}

fn write(dir: &Path, key: String, pair: Split) -> Result<(), String> {
    falcon_json::update(dir, |settings| {
        let mut order: Vec<String> = settings["split_order"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        let mut splits = settings["splits"].as_object().cloned().unwrap_or_default();
        order.retain(|path| splits.contains_key(path) && path != &key);
        let mut entry = splits.remove(&key).and_then(|value| value.as_object().cloned()).unwrap_or_default();
        entry.insert("on".into(), json!(pair.on));
        entry.insert("left".into(), json!(pair.left.name().to_ascii_lowercase()));
        entry.insert("right".into(), json!(pair.right.name().to_ascii_lowercase()));
        entry.insert("share".into(), json!(pair.share));
        entry.insert("linked".into(), json!(pair.linked));
        while splits.len() >= LIMIT {
            let oldest = splits.keys().find(|path| !order.contains(path)).cloned().unwrap_or_else(|| order.remove(0));
            splits.remove(&oldest);
        }
        order.push(key.clone());
        splits.insert(key, Value::Object(entry));
        settings["splits"] = Value::Object(splits);
        settings["split_order"] = json!(order);
    })
}

fn read(s: &State, value: &Value) -> Option<Split> {
    let view = |key: &str| match value[key].as_str()? {
        "board" => Some(View::Board),
        "schematic" => Some(View::Schematic),
        "3d" => Some(View::Board3d),
        _ => None,
    };
    let (left, right) = (view("left")?, view("right")?);
    let share = value["share"].as_f64()? as f32;
    if left == right || !(0.0 < share && share < 1.0) || !split::available(s, left) || !split::available(s, right) {
        return None;
    }
    Some(Split { left, right, on: value["on"].as_bool()?, share, linked: value["linked"].as_bool().unwrap_or(true), ..Split::default() })
}

pub(crate) fn restore(s: &mut State) {
    *s.split = Split::default();
    let Some(dir) = settings_dir() else { return };
    restore_in(s, &dir);
}

fn restore_in(s: &mut State, dir: &Path) {
    let Some(key) = project_key(s) else { return };
    let Some(pair) = read(s, &falcon_json::read(dir)["splits"][&key]) else { return };
    *s.split = pair;
    if pair.on {
        if !pair.holds(s.ui.view) {
            s.ui.view = pair.left;
        }
        dock::seed_split_layout(s);
        split::settle(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_remembered_split_round_trips_and_is_ignored_when_a_view_is_missing() {
        let dir = crate::test_ref::scratch("split-memory");
        let mut s = crate::test_ref::installed_pic();
        let key = project_key(&s).unwrap();
        let pair = Split { share: 0.3, ..Split::open(View::Board, View::Board3d) };
        let file = dir.join("kelvin.json");
        std::fs::write(&file, r#"{"other":7,"docks":{"split":{"sidebar_w":288}}}"#).unwrap();
        write(&dir, key.clone(), pair).unwrap();
        let settings = falcon_json::read(&dir);
        let saved = &settings["splits"][&key];
        assert_eq!(saved["left"], "board");
        assert_eq!(saved["right"], "3d");
        assert_eq!(saved["on"], true);
        assert!((saved["share"].as_f64().unwrap() - 0.3).abs() < 1e-6);
        assert_eq!(settings["other"], 7);
        dock::load(&mut s, &dir);
        restore_in(&mut s, &dir);
        assert_eq!(*s.split, pair);
        assert_eq!(dock::layout_of(&s).sidebar_w, 288.0);
        let unlinked = Split { linked: false, ..pair };
        write(&dir, key.clone(), unlinked).unwrap();
        restore_in(&mut s, &dir);
        assert_eq!(*s.split, unlinked, "an unlinked split comes back unlinked");
        assert_eq!(falcon_json::read(&dir)["splits"][&key]["linked"], false);
        std::fs::write(&file, r#"{"splits":{"KEY":{"on":true,"left":"board","right":"3d","share":0.3}}}"#.replace("KEY", &key.replace('\\', "\\\\"))).unwrap();
        restore_in(&mut s, &dir);
        assert!(s.split.linked, "a split saved before linking existed comes back linked");
        write(&dir, key.clone(), Split::open(View::Board, View::Schematic)).unwrap();
        let before = std::fs::read(&file).unwrap();
        *s.split = Split::default();
        s.sheets = None;
        restore_in(&mut s, &dir);
        assert!(!s.split.on);
        assert_eq!(std::fs::read(&file).unwrap(), before);
        for n in 0..49 { write(&dir, format!("project-{n}"), pair).unwrap(); }
        write(&dir, key.clone(), pair).unwrap();
        write(&dir, "last".into(), pair).unwrap();
        let settings = falcon_json::read(&dir);
        let entries = settings["splits"].as_object().unwrap();
        assert_eq!(entries.len(), 50);
        assert!(entries.contains_key(&key) && entries.contains_key("last") && !entries.contains_key("project-0"));
    }
}
