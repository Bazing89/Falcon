use std::collections::HashSet;

use falcon_engine::core::Call;
use falcon_engine::settings::toolbar_settings::ToolbarConfiguration;
use serde_json::json;

use super::keymap::Action;
use super::layout_tests::{open_pic, rect_of};
use super::palette::menu::{Pick, Row};
use super::toolbar_config::ToolbarEditor;
use super::{State, View, tools};

const VIA: &str = "pcbnew.InteractiveDrawing.via";
const SINGLE_TRACK: &str = "pcbnew.InteractiveRouter.SingleTrack";

#[test]
fn the_toolbar_of_the_app_is_written_in_the_file_of_its_editor_and_read_back_and_a_reset_removes_it() {
    let directory = crate::test_ref::scratch("app-toolbars");
    let mut custom = ToolbarConfiguration::default();
    custom.append_action(VIA).append_spacer(30).append_action(SINGLE_TRACK);
    let mut written = super::toolbar_config::Toolbars::default();
    written.set_stored(ToolbarEditor::Board, Some(custom.clone()));
    written.set_stored(ToolbarEditor::Gerber, Some(custom.clone()));
    written.save_to(&directory, ToolbarEditor::Board);
    written.save_to(&directory, ToolbarEditor::Gerber);
    let text = std::fs::read_to_string(directory.join("pcbnew-toolbars.json")).expect("the board toolbar has its file");
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!((json["toolbars"][0]["name"].as_str(), json["toolbars"][0]["contents"][1]["type"].as_str()), (Some("RIGHT"), Some("SPACER")));
    assert!(directory.join("gerbview-toolbars.json").is_file());
    let mut read = super::toolbar_config::Toolbars::default();
    read.load_stored(&directory);
    assert_eq!(read.stored(ToolbarEditor::Board), Some(&custom));
    assert_eq!(read.stored(ToolbarEditor::Gerber), Some(&custom));
    assert_eq!(read.stored(ToolbarEditor::Schematic), None, "an editor without a file keeps the default");
    written.set_stored(ToolbarEditor::Board, None);
    written.save_to(&directory, ToolbarEditor::Board);
    let mut again = super::toolbar_config::Toolbars::default();
    again.load_stored(&directory);
    assert_eq!((again.stored(ToolbarEditor::Board), again.stored(ToolbarEditor::Gerber)), (None, Some(&custom)), "a reset drops the toolbar of one editor only");
    let _ = std::fs::remove_dir_all(&directory);
}


const PALETTE: [&str; 6] = ["board-tool-select", "board-tool-place", "board-tool-route", "board-tool-zone", "board-tool-draw", "board-tool-more"];

fn settle(rt: &mut rune::Runtime<State>) {
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
}

fn palette_rects(rt: &rune::Runtime<State>) -> [[f32; 4]; 6] {
    PALETTE.map(|key| rect_of(rt, key))
}

#[test]
fn a_tool_change_leaves_every_board_palette_button_where_it_was() {
    let mut rt = open_pic(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.set_view(View::Board);
    });
    settle(&mut rt);
    for (key, name) in [("board-tool-place", "Place"), ("board-tool-route", "Route")] {
        let [x, _, w, _] = rect_of(&rt, key);
        let [mx, _, mw, mh] = rect_of(&rt, &format!("{key}-menu"));
        let label = rt.elements().iter().find(|e| e.text.as_deref() == Some(name) && e.rect[0] >= x && e.rect[0] < mx).unwrap().rect;
        let gap = mx - label[0] - label[2];
        assert!((0.0..=6.0).contains(&gap), "{name} leaves {gap} pt before the menu");
        assert_eq!(x + w, mx);
        assert!(mw >= 28.0 && mh >= 28.0, "{name} menu measures {mw} by {mh}");
    }
    let before = palette_rects(&rt);
    for action in [Action::RouteSingleTrack, Action::RouteDiffPair, Action::Measure, Action::DrawLine] {
        rt.update(move |s: &mut State, _| {
            s.run(action);
        });
        settle(&mut rt);
        assert_eq!(palette_rects(&rt), before, "{action:?} moved a palette button");
    }
    rt.update(|s: &mut State, _| {
        tools::selection_tool(s);
    });
    settle(&mut rt);
    assert_eq!(palette_rects(&rt), before, "Select moved a palette button");
    assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("board-tool-chip")), "no chip with the tool name is inserted");
}

#[test]
fn a_running_tool_that_overflowed_into_more_is_checked_in_that_menu() {
    let mut rt = open_pic(640.0, 800.0);
    rt.update(|s: &mut State, _| {
        s.set_view(View::Board);
        s.run(Action::Measure);
    });
    settle(&mut rt);
    assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("board-tool-draw")), "at this width the Draw button has overflowed");
    let [x, y, w, h] = rect_of(&rt, "board-tool-more");
    rt.pointer_down(x + w / 2.0, y + h / 2.0);
    rt.pointer_up(x + w / 2.0, y + h / 2.0);
    settle(&mut rt);
    let mut checked: Vec<String> = Vec::new();
    rt.update(|s: &mut State, _| {
        checked = s.palette.menu.as_ref().map(|menu| menu.rows.iter().filter_map(|row| match row { Row::Item { label, checked: Some(true), .. } => Some(label.clone()), _ => None }).collect()).unwrap_or_default();
    });
    assert_eq!(checked.len(), 1, "More names the running tool once: {checked:?}");
}

#[test]
fn a_personal_toolbar_replaces_the_curated_palette_in_its_own_order() {
    let mut rt = open_pic(1440.0, 900.0);
    let mut keys = (String::new(), String::new());
    rt.update(|s: &mut State, _| {
        s.set_view(View::Board);
        let mut custom = ToolbarConfiguration::default();
        custom.append_action(VIA).append_separator().append_action(SINGLE_TRACK);
        s.ui.toolbars.set_stored(ToolbarEditor::Board, Some(custom));
        s.ui.toolbars.set_custom(ToolbarEditor::Board, true);
        keys = (format!("board-tool-{}", s.keymap.binding(Action::DrawVia).name), format!("board-tool-{}", s.keymap.binding(Action::RouteSingleTrack).name));
    });
    settle(&mut rt);
    assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("board-tool-place")), "the curated Place button is gone");
    assert!(rect_of(&rt, &keys.0)[0] < rect_of(&rt, &keys.1)[0], "the via comes before the track as the user ordered them");
    assert!(rect_of(&rt, "board-tool-select")[0] < rect_of(&rt, &keys.0)[0], "Select stays first");
}

#[test]
fn the_menu_of_a_pad_starts_with_route_and_it_starts_a_track_at_the_pad_or_stops_when_the_pad_is_gone() {
    let mut s = State::blank();
    s.install(crate::shell::open::open(std::path::Path::new(crate::test_ref::pic_project()), s.look(), None).unwrap());
    s.ui.view = View::Board;
    let (footprint, pad) = {
        let board = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).map(|(_, board)| &**board).unwrap();
        let footprint = board.footprints.iter().find(|footprint| !footprint.pads.is_empty()).unwrap();
        (footprint.uuid, footprint.pads[0].uuid)
    };
    s.set_selection(HashSet::from([pad]));
    let rows = super::palette::menu::rows(&s);
    assert!(matches!(rows.first(), Some(Row::Item { label, pick: Pick::RoutePad(id), keys, .. }) if label == "Route" && *id == pad && !keys.is_empty()), "Route leads the menu of a pad with the shortcut of the single track");
    super::palette::menu::pick(&mut s, &Pick::RoutePad(pad), &mut rune::Tx::default());
    assert!(tools::routing_now(&s), "the track starts at the captured pad");
    tools::selection_tool(&mut s);
    s.engine_call(Call { command: "item.delete".into(), args: json!({ "ids": [footprint.to_string()] }) });
    super::palette::menu::pick(&mut s, &Pick::RoutePad(pad), &mut rune::Tx::default());
    assert!(!tools::routing_now(&s) && !tools::any_active(&s), "a pad that is gone starts nothing");
}
