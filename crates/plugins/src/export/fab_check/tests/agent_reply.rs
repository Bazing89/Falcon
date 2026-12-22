use std::path::PathBuf;

use super::*;

fn ask(engine: &mut Engine, options: &str) -> Value {
    value(go(engine, &format!("return falcon.fab.check({{folder: 'fab'{options}}})"), Mode::Apply))
}

fn gerber(dir: &Path, part: &str) -> PathBuf {
    std::fs::read_dir(dir.join("fab"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.file_name().unwrap().to_string_lossy().contains(part))
        .unwrap_or_else(|| panic!("no {part} file"))
}

fn problem_of<'a>(reply: &'a Value, check: &str) -> &'a Value {
    reply["problems"].as_array().expect("problems").iter().find(|one| one["check"] == check).unwrap_or_else(|| panic!("no {check} problem in {reply:#}"))
}

fn names(list: &Value) -> Vec<&str> {
    list.as_array().expect("a list of names").iter().filter_map(Value::as_str).collect()
}

#[test]
fn the_default_reply_is_compact_and_all_files_or_compact_false_returns_every_row() {
    let (mut engine, _dir) = packaged("fab-agent-default");
    let plain = ask(&mut engine, "");
    let full = ask(&mut engine, ", all_files: true");
    let legacy = ask(&mut engine, ", compact: false");
    assert_eq!(plain["files"], json!([]), "{plain:#}");
    assert!(plain["other_files"].is_object(), "{plain:#}");
    let rows = full["files"].as_array().expect("rows");
    assert!(rows.len() >= 4 && rows.iter().all(|row| row["bytes"].is_u64() && row["kind"].is_string()), "{full:#}");
    assert_eq!(full["files"], legacy["files"], "compact: false is the old full reply");
    assert!(full.get("other_files").is_none() && full.get("not_checked_files").is_none(), "{full:#}");
    let refused = error(go(&mut engine, "return falcon.fab.check({folder: 'fab', compact: true, all_files: true})", Mode::Apply));
    assert!(refused.contains("opposite replies"), "{refused}");
}

#[test]
fn files_the_checks_do_not_parse_are_named_with_a_cap_and_never_fail_the_package() {
    let (mut engine, dir) = packaged("fab-agent-unparsed");
    for number in 0..12 {
        std::fs::write(dir.join(format!("fab/note-{number:02}.txt")), "x").unwrap();
    }
    let reply = ask(&mut engine, "");
    assert_eq!((&reply["ok"], &reply["problems"]), (&json!(true), &json!([])), "{reply:#}");
    let shown = names(&reply["not_checked_files"]);
    let more = reply["not_checked_more"].as_u64().expect("the rest is counted");
    assert_eq!(shown.len(), 8, "{reply:#}");
    assert_eq!(shown.len() as u64 + more, reply["other_files"]["not_checked"].as_u64().unwrap(), "{reply:#}");
    assert!(shown.windows(2).all(|pair| pair[0] < pair[1]), "{shown:?}");
    assert!(shown.iter().all(|name| dir.join("fab").join(name).is_file()), "{shown:?}");
    let full = ask(&mut engine, ", all_files: true");
    let others = full["files"].as_array().unwrap().iter().filter(|row| row["kind"] == "other").count() as u64;
    assert_eq!((others, &full["ok"]), (reply["other_files"]["not_checked"].as_u64().unwrap(), &json!(true)), "{full:#}");
}

#[test]
fn a_problem_names_its_files_and_only_the_compact_reply_caps_them() {
    let (mut engine, dir) = packaged("fab-agent-named");
    let copper = gerber(&dir, "F_Cu");
    for number in 0..9 {
        std::fs::copy(&copper, dir.join(format!("fab/copy-{number}.gbr"))).unwrap();
    }
    let compact = ask(&mut engine, "");
    let capped = problem_of(&compact, "copper_layer_duplicate");
    let expected: Vec<String> = (0..8).map(|number| format!("copy-{number}.gbr")).collect();
    assert_eq!(names(&capped["files"]), expected, "{compact:#}");
    assert_eq!(capped["files_more"], json!(2), "{compact:#}");
    assert_eq!(compact["files"].as_array().unwrap().len(), 10, "the flagged list is not capped: {compact:#}");
    let full = ask(&mut engine, ", all_files: true");
    let listed = problem_of(&full, "copper_layer_duplicate");
    let original = copper.file_name().unwrap().to_string_lossy().into_owned();
    assert!(names(&listed["files"]).contains(&original.as_str()) && names(&listed["files"]).len() == 10, "{full:#}");
    assert!(listed.get("files_more").is_none(), "{full:#}");
}

#[test]
fn a_missing_layer_names_the_expected_file_and_claims_no_file_that_exists() {
    let (mut engine, dir) = packaged("fab-agent-missing");
    std::fs::remove_file(gerber(&dir, "B_Cu")).unwrap();
    let reply = ask(&mut engine, "");
    let missing = problem_of(&reply, "copper_layer_missing");
    assert!(missing["detail"].as_str().unwrap().contains("B.Cu") && missing["detail"].as_str().unwrap().contains("t-B_Cu.gbl"), "{reply:#}");
    assert!(missing.get("files").is_none() && missing["fix"].as_str().is_some_and(|fix| !fix.is_empty()), "{reply:#}");
}

#[test]
fn a_changed_house_gerber_is_named_on_the_folder_problem() {
    let mut engine = seeded("fab-agent-folder");
    value(go(&mut engine, "return falcon.fab({folder: 'fab', house: 'jlcpcb', drc: false, refill: false})", Mode::Apply));
    let loose = engine.design().dir.join("fab/gerbers");
    let copper = std::fs::read_dir(&loose).unwrap().map(|entry| entry.unwrap().path()).find(|path| std::fs::read_to_string(path).is_ok_and(|text| text.contains("Copper,L1,Top") && text.contains("M02*"))).expect("the top copper Gerber");
    let text = std::fs::read_to_string(&copper).unwrap();
    let edited = text.replace("M02*", "G04 edited*\nM02*");
    assert_ne!(edited, text);
    std::fs::write(&copper, edited).unwrap();
    let reply = ask(&mut engine, "");
    let differs = problem_of(&reply, "folder_differs");
    let wanted = format!("gerbers/{}", copper.file_name().unwrap().to_string_lossy());
    assert_eq!(names(&differs["files"]), [wanted.as_str()], "{reply:#}");
    assert!(differs["detail"].as_str().unwrap().starts_with("1 file(s)"), "{reply:#}");
    assert_eq!((&reply["folder_check"], &reply["zip_check"]), (&json!("failed"), &json!("passed")), "{reply:#}");
}

#[test]
fn packages_without_a_receipt_say_why_their_preflight_is_unverified_and_never_pass_it() {
    let (mut engine, _dir) = packaged("fab-agent-loose");
    let loose = ask(&mut engine, "");
    assert_eq!((&loose["ok"], &loose["board_preflight"]), (&json!(true), &json!("unchecked")), "{loose:#}");
    let rows = loose["unverified"].as_array().expect("unverified rows");
    assert_eq!(rows.len(), 1, "{loose:#}");
    assert_eq!(rows[0]["what"], "board_preflight");
    assert!(rows[0]["why"].as_str().unwrap().contains("loose files"), "{loose:#}");
    assert!(rows[0]["fix"].as_str().unwrap().contains("deliver"), "{loose:#}");

    let mut house = seeded("fab-agent-report-only");
    value(go(&mut house, "return falcon.fab({folder: 'fab', house: 'jlcpcb', drc: false, refill: false})", Mode::Apply));
    let reported = ask(&mut house, "");
    assert_eq!((&reported["problems"], &reported["board_preflight"]), (&json!([]), &json!("unchecked")), "{reported:#}");
    assert!(reported["unverified"][0]["why"].as_str().unwrap().contains("export report"), "{reported:#}");
}

#[test]
fn an_unverified_row_is_not_repeated_when_a_problem_already_explains_it() {
    let mut engine = seeded("fab-agent-explained");
    value(go(&mut engine, "return falcon.fab({folder: 'fab', house: 'jlcpcb', drc: false, refill: false})", Mode::Apply));
    edit(&mut engine, "board.set_page_settings", json!({ "title": "edited" }));
    let reply = ask(&mut engine, "");
    assert!(checks(&reply).contains(&"unsaved_design".to_string()), "{reply:#}");
    assert!(reply.get("unverified").is_none(), "{reply:#}");
}
