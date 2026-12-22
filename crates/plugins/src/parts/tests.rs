use std::collections::BTreeSet;

use serde_json::json;

use super::*;
use crate::Mode;
use crate::tests::{BOARD, error, go, value};

fn project(name: &str) -> Engine {
    let folder = crate::testing::scratch(name);
    std::fs::write(folder.join("t.kicad_pro"), "{}").unwrap();
    std::fs::write(folder.join("t.kicad_pcb"), BOARD).unwrap();
    Engine::open(&folder.join("t.kicad_pcb")).unwrap()
}

const CONNECTOR: &str = "{type:'connector', rows:1, columns:2, pitch:2.54, body:[5,3], pad:[1.7,1.7], drill:1}";

#[test]
fn a_dry_create_shows_the_planned_part_and_writes_nothing() {
    let folder = crate::testing::scratch("part-preview");
    std::fs::write(folder.join("t.kicad_pro"), "{}").unwrap();
    std::fs::write(folder.join("t.kicad_pcb"), BOARD).unwrap();
    let mut engine = Engine::open(&folder.join("t.kicad_pcb")).unwrap();
    let mut spec: Value = serde_json::from_str(include_str!("../../../engine/src/parts/create/example.json")).unwrap();
    let mut run = |spec: &Value, dry: bool| {
        let mut written = Outputs::default();
        let reach = Reach { external: false, dry, reads: Vec::new() };
        create(&mut engine, &reach, &mut written, CreateArgs { spec: spec.clone(), replace: true, checked: false, picture: None, brief: false }).unwrap();
        written
    };

    let fresh = run(&spec, true);
    assert!(fresh.asked_to_show && fresh.picture.is_some());
    assert!(fresh.files.is_empty() && !folder.join("libs").exists() && !folder.join("sym-lib-table").exists());

    let first = run(&spec, false).picture;
    assert_eq!(fresh.picture, first);

    spec["pins"][2]["name"] = json!("OUTPUT_OF_THE_TIMER");
    let library = PartLibrary::open(&folder).unwrap();
    let kept = std::fs::read(library.symbol_file()).unwrap();
    let preview = run(&spec, true).picture;
    assert_eq!(std::fs::read(library.symbol_file()).unwrap(), kept);
    assert_ne!(preview, first);
    assert_eq!(preview, run(&spec, false).picture);
    let mut written = Outputs::default();
    let reach = Reach { external: false, dry: true, reads: Vec::new() };
    let result = create(&mut engine, &reach, &mut written, CreateArgs { spec, replace: true, checked: false, picture: Some(false), brief: false }).unwrap();
    assert_eq!(result["verification"]["pins"], 8);
    assert!(written.picture.is_none() && written.files.is_empty());
}

const MINIMAL: [(&str, usize, &str); 8] = [
    ("chip", 2, r#"{"type":"chip","length":1.6,"width":0.8,"terminal":0.35}"#),
    ("soic", 8, r#"{"type":"soic","pins":8,"pitch":1.27,"body":[3.9,4.9],"span":6.0,"lead_length":0.6,"lead_width":0.45}"#),
    ("sot", 3, r#"{"type":"sot","pins":3,"pitch":0.95,"body":[1.3,2.9],"span":2.4,"lead_length":0.5,"lead_width":0.4}"#),
    ("qfp", 32, r#"{"type":"qfp","pins":32,"pitch":0.8,"span":9.0,"body":[7,7],"lead_length":0.6,"lead_width":0.35}"#),
    ("qfn", 16, r#"{"type":"qfn","pins":16,"pitch":0.5,"span":3.0,"lead_length":0.4,"lead_width":0.25}"#),
    ("bga", 4, r#"{"type":"bga","rows":2,"columns":2,"pitch":0.8,"body":[3,3],"ball":0.4}"#),
    ("dip", 8, r#"{"type":"dip","pins":8,"pitch":2.54,"row_spacing":7.62,"body":[6.4,9.8],"pad":[1.6,1.6],"drill":0.8}"#),
    ("connector", 2, r#"{"type":"connector","rows":1,"columns":2,"pitch":2.54,"body":[5,3],"pad":[1.7,1.7]}"#),
];

fn refused_by_engine(engine: &mut Engine, package: &Value, pins: usize) -> bool {
    let spec = json!({"name": "S", "package": package, "pins": vec![json!({"type": "passive"}); pins]});
    let reach = Reach { external: false, dry: true, reads: Vec::new() };
    create(engine, &reach, &mut Outputs::default(), CreateArgs { spec, replace: true, checked: false, picture: Some(false), brief: false }).is_err()
}

#[test]
fn the_package_fields_that_lib_create_checks_are_the_ones_the_engine_reads_so_a_valid_spec_is_never_refused() {
    let mut engine = project("package-table");
    for (kind, pins, text) in MINIMAL {
        let package: Value = serde_json::from_str(text).unwrap();
        assert!(!refused_by_engine(&mut engine, &package, pins), "{kind}: the sample is valid");
        let probe = json!({"name": "S", "package": {"type": kind, "zz_probe": 1}, "pins": []});
        let said = parse_spec(&probe.to_string()).unwrap_err().to_string();
        let engine_known: BTreeSet<String> = said.split("expected one of ").nth(1).expect("serde lists the fields").split('`').skip(1).step_by(2).map(str::to_string).collect();
        let asked = go(&mut engine, &format!("try {{ falcon.lib.create({{register: true, name: 'S', pin_type: 'passive', pins: ['A'], package: {{type: '{kind}', zz_probe: 1}}}}) }} catch (e) {{ return e.problems }}"), Mode::Apply);
        let problems = value(asked);
        let problems = problems.as_array().unwrap();
        let pick = |reason: &str| problems.iter().filter(|problem| problem["reason"] == reason).collect::<Vec<_>>();
        let script_known: BTreeSet<String> = pick("unknown_key")[0]["allowed"].as_array().unwrap().iter().map(|name| name.as_str().unwrap().to_string()).collect();
        assert_eq!(script_known, engine_known, "{kind}: known fields");
        let script_required: BTreeSet<String> = pick("missing").iter().map(|problem| problem["path"].as_str().unwrap().trim_start_matches("package.").to_string()).collect();
        let sample_keys: BTreeSet<String> = package.as_object().unwrap().keys().filter(|key| *key != "type").cloned().collect();
        assert_eq!(script_required, sample_keys, "{kind}: required fields");
        for key in &sample_keys {
            let mut without = package.clone();
            without.as_object_mut().unwrap().remove(key);
            assert!(refused_by_engine(&mut engine, &without, pins), "{kind}: the engine accepts a package without {key}");
        }
    }
}

#[test]
fn an_aliased_package_is_built_like_the_bare_one_and_a_conflicting_one_writes_nothing() {
    let mut engine = project("package-alias");
    let folder = engine.design().dir.clone();
    let made = value(go(&mut engine, "return [falcon.parts.create({spec: {name: 'A', package: {kind: 'connector', rows: 1, columns: 2, pitch_mm: 2.54, body_mm: [5, 3], pad_mm: [1.7, 1.7], drill_mm: 1}, pins: [{type: 'passive'}, {type: 'passive'}]}}).footprint_id, falcon.parts.create({spec: {name: 'B', package: {type: 'connector', rows: 1, columns: 2, pitch: 2.54, body: [5, 3], pad: [1.7, 1.7], drill: 1}, pins: [{type: 'passive'}, {type: 'passive'}]}}).footprint_id]", Mode::Preview));
    assert_eq!(made[0], made[1]);
    let conflict = error(go(&mut engine, "return falcon.lib.create({register: true, name: 'A', pin_type: 'passive', pins: ['A', 'B'], package: {type: 'connector', rows: 1, columns: 2, pitch: 2.54, pitch_mm: 2.54, body: [5, 3], pad: [1.7, 1.7]}})", Mode::Apply));
    assert!(conflict.contains("package.pitch and package.pitch_mm both set pitch"), "{conflict}");
    assert!(!folder.join("libs").exists() && !folder.join("sym-lib-table").exists() && !folder.join("fp-lib-table").exists());
}

#[test]
fn independent_invalid_fields_of_one_call_are_reported_together_through_the_script_boundary() {
    let mut engine = project("package-problems");
    let source = "return falcon.lib.create({register: true, footprint_library: 'Local', name: 'A', value: 'x', pin_type: 'passive', pins: ['A'], package: {kind: 'soic', pins: 8, pitch_mm: 1.27, body_width: 4}})";
    let failure = go(&mut engine, source, Mode::Apply).result.expect_err("the call is refused");
    assert!(failure.cause.starts_with("7 problems: "), "{}", failure.cause);
    let detail = failure.detail.expect("structured detail");
    assert_eq!(detail.total, Some(7));
    assert_eq!(
        detail.problems.iter().map(|problem| problem.path.as_str()).collect::<Vec<_>>(),
        ["value", "package.body_width", "package.body", "package.span", "package.lead_length", "package.lead_width", "footprint_library"]
    );
}

#[test]
fn a_library_the_project_does_not_register_is_refused_with_the_deliberate_route_and_nothing_is_written() {
    let mut engine = project("fresh-project");
    let folder = engine.design().dir.clone();
    let source = format!("return falcon.lib.create({{library: 'Local', name: 'X', package: {CONNECTOR}, pin_type: 'passive', pins: ['A', 'B']}})");
    let text = error(go(&mut engine, &source, Mode::Apply));
    assert!(text.contains("does not register a library named \"Local\", so nothing was created"), "{text}");
    assert!(text.contains("repeat the call with register:true and without library"), "{text}");
    assert!(!folder.join("libs").exists() && !folder.join("sym-lib-table").exists() && !folder.join("fp-lib-table").exists());
    let made = value(go(&mut engine, &format!("return falcon.lib.create({{register: true, name: 'X', package: {CONNECTOR}, pin_type: 'passive', pins: ['A', 'B']}}).symbol_id"), Mode::Apply));
    assert_eq!(made, "falcon-parts:X");
    assert!(folder.join("sym-lib-table").is_file() && folder.join("fp-lib-table").is_file());
}

#[test]
fn brief_gives_the_written_files_relative_to_the_project_and_the_default_keeps_them_absolute() {
    let mut engine = project("brief-written");
    let folder = engine.design().dir.clone();
    let both = value(go(&mut engine, &format!("return [falcon.lib.create({{register: true, name: 'A', package: {CONNECTOR}, pin_type: 'passive', pins: ['A', 'B']}}).written, falcon.lib.create({{register: true, name: 'B', brief: true, package: {{type: 'connector', rows: 1, columns: 2, pitch: 3.5, body: [6, 3], pad: [1.7, 1.7], drill: 1}}, pin_type: 'passive', pins: ['A', 'B']}}).written]"), Mode::Apply));
    for file in both[0].as_array().unwrap() {
        assert!(Path::new(file.as_str().unwrap()).is_absolute(), "{file}");
    }
    let brief = both[1].as_array().unwrap();
    assert!(!brief.is_empty());
    for file in brief {
        let relative = Path::new(file.as_str().unwrap());
        assert!(relative.is_relative() && folder.join(relative).is_file(), "{file}");
    }
}
