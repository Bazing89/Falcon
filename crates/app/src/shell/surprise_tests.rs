use serde_json::json;

use super::{State, View};

#[test]
fn a_footprint_edited_in_the_library_counts_as_unsaved_work() {
    let mut s = State::blank();
    s.install(super::open::open(std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    assert!(!s.unsaved_work(), "nothing is edited yet");
    let pad = s.footprint_editor.board.as_ref().unwrap().footprints[0].pads[1].uuid;
    s.engine_call(falcon_engine::core::Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
    assert!(s.unsaved_work(), "the edit of a library footprint is unsaved work");
    assert!(super::hud::unsaved(&s), "the status line says so");
}

