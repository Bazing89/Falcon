use std::path::PathBuf;

use serde_json::json;

use super::sch_import_tests::{call, project, root_items};
use super::Engine;
use crate::sch::screen::SchItem;

fn pic_copy(name: &str) -> PathBuf {
    let source = crate::test_ref::reference("kicad/demos/pic_programmer");
    let dir = crate::test_ref::scratch(&format!("open-{name}"));
    for entry in std::fs::read_dir(&source).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, dir.join(path.file_name().unwrap())).unwrap();
        }
    }
    dir
}

fn board_with_title(dir: &std::path::Path, title: &str) -> PathBuf {
    let mut board = crate::pcb::board::Board::default();
    board.title_block.title = title.to_owned();
    let file = dir.join("p.kicad_pcb");
    std::fs::write(&file, crate::pcb::write_board(&board)).unwrap();
    file
}

#[test]
fn reload_documents_replaces_only_the_requested_document_and_advances_the_revision() {
    let (dir, _) = super::sch_import_tests::project("reload-board");
    let board = board_with_title(&dir, "before");
    let mut engine = Engine::open(&dir.join("p.kicad_pro")).unwrap();
    let revision = engine.revision();
    assert_eq!(engine.design().pcb().title_block.title, "before");

    board_with_title(&dir, "after");
    engine.reload_documents(std::slice::from_ref(&board)).unwrap();

    assert_eq!(engine.design().pcb().title_block.title, "after");
    assert_eq!(engine.design().schematic().screens[0].screen.page.kind, crate::sch::screen::PageType::A4);
    assert_eq!(engine.revision(), revision + 1);
}

#[test]
fn a_failed_multi_document_reload_preserves_both_open_documents() {
    let (dir, _) = super::sch_import_tests::project("reload-atomic");
    let board = board_with_title(&dir, "before");
    let schematic = dir.join("p.kicad_sch");
    let mut engine = Engine::open(&dir.join("p.kicad_pro")).unwrap();
    let revision = engine.revision();

    board_with_title(&dir, "after");
    std::fs::write(&schematic, "(kicad_sch (broken").unwrap();
    assert!(engine.reload_documents(&[board, schematic]).is_err());

    assert_eq!(engine.design().pcb().title_block.title, "before");
    assert_eq!(engine.design().schematic().screens[0].screen.page.kind, crate::sch::screen::PageType::A4);
    assert_eq!(engine.revision(), revision);
}

#[test]
fn reload_documents_updates_a_schematic_without_replacing_the_board() {
    let (dir, _) = super::sch_import_tests::project("reload-schematic");
    let board = board_with_title(&dir, "keep board");
    let mut engine = Engine::open(&dir.join("p.kicad_pro")).unwrap();
    std::fs::write(&dir.join("p.kicad_sch"), "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"eeeeeeee-0000-4000-8000-0000000000ff\") (paper \"A3\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))\n").unwrap();

    engine.reload_documents(&[dir.join("p.kicad_sch")]).unwrap();

    assert_eq!(engine.design().schematic().screens[0].screen.page.kind, crate::sch::screen::PageType::A3);
    assert_eq!(engine.design().pcb().title_block.title, "keep board");
    assert_eq!(engine.design().board.as_ref().unwrap().0, board);
}

#[test]
fn a_damaged_prl_does_not_stop_the_design_opening() {
    let dir = pic_copy("prl");
    let prl = dir.join("pic_programmer.kicad_prl");
    std::fs::write(&prl, "{").unwrap();
    let engine = Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap();
    let errors = engine.load_errors();
    assert_eq!(errors.iter().filter(|error| error.contains(".kicad_prl")).count(), 1, "{errors:?}");
    assert_eq!(std::fs::read_to_string(&prl).unwrap(), "{", "the damaged file is left as it is");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_library_table_does_not_stop_the_design_opening() {
    let dir = pic_copy("table");
    std::fs::write(dir.join("fp-lib-table"), "(garbage").unwrap();
    let engine = Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap();
    let errors = engine.load_errors();
    assert_eq!(errors.iter().filter(|error| error.contains("fp-lib-table")).count(), 1, "{errors:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_project_file_does_not_stop_the_design_opening() {
    let dir = pic_copy("project");
    let pro = dir.join("pic_programmer.kicad_pro");
    std::fs::write(&pro, "{").unwrap();
    for asked in [dir.join("pic_programmer.kicad_pcb"), pro.clone()] {
        let engine = Engine::open(&asked).unwrap();
        assert!(engine.project.is_none(), "opened through {}", asked.display());
        assert!(engine.design().board.is_some(), "opened through {}", asked.display());
        let errors = engine.load_errors();
        assert_eq!(errors.iter().filter(|error| error.contains(".kicad_pro")).count(), 1, "{errors:?}");
    }
    assert_eq!(std::fs::read_to_string(&pro).unwrap(), "{");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_project_file_is_never_rewritten_by_a_save() {
    let dir = pic_copy("never-rewritten");
    let pro = dir.join("pic_programmer.kicad_pro");
    std::fs::write(&pro, "not json at all").unwrap();
    let mut engine = Engine::open(&dir.join("pic_programmer.kicad_pcb")).unwrap();
    let footprint = engine.design().pcb().footprints[0].uuid.to_string();
    engine.apply_batch(&[call("item.move", json!({ "ids": [footprint], "dx": 1_270_000 }))]).unwrap();
    engine.save().unwrap();
    assert_eq!(std::fs::read_to_string(&pro).unwrap(), "not json at all");
    let errors = engine.load_errors();
    assert_eq!(errors.iter().filter(|error| error.contains(".kicad_pro")).count(), 1, "{errors:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rules_file_in_latin_1_is_read() {
    let dir = pic_copy("rules");
    let rules = dir.join("pic_programmer.kicad_dru");
    std::fs::write(&rules, b"(rule (comment caf\xe9))\n").unwrap();
    let engine = Engine::open(&dir.join("pic_programmer.kicad_pcb")).unwrap();
    let text = engine.design().drc_rules.as_deref().expect("the rules are read");
    assert!(text.contains("caf\u{e9}"), "{text}");
    std::fs::remove_file(&rules).unwrap();
    std::fs::create_dir(&rules).unwrap();
    let engine = Engine::open(&dir.join("pic_programmer.kicad_pcb")).unwrap();
    assert!(engine.design().drc_rules.is_none());
    let errors = engine.load_errors();
    assert!(errors.iter().any(|error| error.contains(".kicad_dru") && error.contains("DRC runs without")), "{errors:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn references(engine: &Engine) -> Vec<String> {
    let doc = engine.design().documents()[0];
    root_items(engine)
        .iter()
        .filter_map(|item| match item {
            SchItem::Symbol(symbol) => Some(super::sch_create::shown_reference(engine.design(), doc, symbol)),
            _ => None,
        })
        .collect()
}

#[test]
fn deleted_designators_are_not_reused_after_a_reopen_when_the_project_says_so() {
    let (dir, mut engine) = project("designators");
    engine.apply_batch(&[call("schematic_annotation.set", json!({ "reuse_designators": false }))]).unwrap();
    engine.save().unwrap();
    engine
        .apply_batch(&[
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [25_400_000, 25_400_000] })),
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [50_800_000, 25_400_000] })),
            call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [76_200_000, 25_400_000] })),
        ])
        .unwrap();
    engine.apply_batch(&[call("schematic.annotate", json!({}))]).unwrap();
    assert_eq!(references(&engine), ["R1", "R2", "R3"]);
    let doc = engine.design().documents()[0];
    let third = root_items(&engine)
        .iter()
        .find(|item| matches!(item, SchItem::Symbol(symbol) if super::sch_create::shown_reference(engine.design(), doc, symbol) == "R3"))
        .expect("the third resistor")
        .uuid()
        .to_string();
    engine.apply_batch(&[call("item.delete", json!({ "ids": [third] }))]).unwrap();
    engine.save().unwrap();
    let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("p.kicad_pro")).unwrap()).unwrap();
    assert_eq!(file["schematic"]["used_designators"], json!("R1-3"), "the tracker is written back");
    let mut engine = Engine::open(&dir.join("p.kicad_pro")).unwrap();
    assert!(!engine.design().refdes_tracker.reuse_ref_des);
    assert!(engine.design().refdes_tracker.contains("R3"), "the deleted designator is still known after the reopen");
    engine.apply_batch(&[call("symbol.place", json!({ "document": "p.kicad_sch", "lib_id": "Device:R", "at": [101_600_000, 25_400_000] }))]).unwrap();
    let mut refs = references(&engine);
    refs.sort();
    assert_eq!(refs, ["R1", "R2", "R4"], "the new resistor does not take the deleted R3");
    let _ = std::fs::remove_dir_all(&dir);
}
