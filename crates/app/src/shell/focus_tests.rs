use std::collections::HashSet;

use rune::{Key, KeyEvent, Mods};

use super::State;
use super::edit_tail_tests::key_of;
use super::right_drag_tests::board;

pub(super) fn focused(rt: &rune::Runtime<State>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).map(|e| e.path)
}

pub(super) fn frames(rt: &mut rune::Runtime<State>, count: usize) {
    for _ in 0..count {
        rt.frame(1.0 / 60.0);
    }
}

pub(super) fn type_text(rt: &mut rune::Runtime<State>, text: &str) {
    for letter in text.chars() {
        rt.key(KeyEvent { key: Key::Text(letter.to_string()), mods: Mods::default() });
        rt.frame(1.0 / 60.0);
    }
}

fn press(rt: &mut rune::Runtime<State>, key: Key, shift: bool) {
    rt.key(KeyEvent { key, mods: Mods { shift, ..Mods::default() } });
    frames(rt, 2);
}

#[test]
fn ctrl_f_puts_the_focus_in_the_find_field_and_typed_letters_never_reach_the_canvas() {
    let (mut rt, _) = board();
    let footprint = rt.state.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    rt.state.set_selection(HashSet::from([footprint]));
    frames(&mut rt, 2);
    let event = key_of(&rt.state, "common.Interactive.find");
    rt.key(event);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.find_bar.is_some(), "Ctrl+F opens the find bar");
    assert!(focused(&rt).is_some_and(|path| path.ends_with("find-input")), "the find field has the focus in the frame that shows it: {:?}", focused(&rt));
    rt.state.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("");
    rt.state.find_bar.as_mut().unwrap().edit.focused = true;
    frames(&mut rt, 1);
    type_text(&mut rt, "R15");
    assert_eq!(rt.state.find_bar.as_ref().unwrap().text(), "R15", "the letters went into the field");
    assert_eq!(rt.state.engine.as_ref().unwrap().undo_depth(), 0, "R did not rotate the selected footprint");
    press(&mut rt, Key::Escape, false);
    assert!(rt.state.find_bar.is_none(), "Escape closes the bar");
    rt.key(key_of(&rt.state, "common.Interactive.find"));
    rt.frame(1.0 / 60.0);
    assert!(focused(&rt).is_some_and(|path| path.ends_with("find-input")), "the bar takes the focus again when it opens a second time");
}


fn region(path: &str) -> &'static str {
    [("/view-switch", "views"), ("-tools-row", "tools"), ("/search", "search"), ("/layers", "layers"), ("canvas", "canvas"), ("/rail", "status")]
        .into_iter()
        .find(|(part, _)| path.contains(part))
        .map_or("other", |(_, name)| name)
}

fn tab_walk(rt: &mut rune::Runtime<State>, shift: bool, count: usize) -> Vec<String> {
    (0..count).map(|_| {
        press(rt, Key::Tab, shift);
        focused(rt).unwrap_or_default()
    }).collect()
}

#[test]
fn tab_reaches_the_board_chrome_in_reading_order_with_the_canvas_as_one_stop() {
    let (mut rt, _) = board();
    assert!(focused(&rt).is_none_or(|path| path.contains("canvas")), "a project that opens leaves no control of the chrome focused: {:?}", focused(&rt));
    let walk = tab_walk(&mut rt, false, 160);
    let first = |name: &str| walk.iter().position(|path| region(path) == name).unwrap_or_else(|| panic!("Tab reaches the {name} region: {walk:#?}"));
    let order = ["views", "tools", "search", "layers", "canvas"].map(first);
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "reading order: views, tools, search, layers, canvas; first stops at {order:?}");
    let cycle = walk.iter().skip(1).position(|path| *path == walk[0]).map_or(walk.len(), |at| at + 1);
    assert_eq!(walk[..cycle].iter().filter(|path| region(path) == "canvas").count(), 1, "the canvas is one stop");
    assert!(walk[..cycle].iter().any(|path| path.contains("/eye")), "the layer eyes take the focus");
    assert!(rt.elements().into_iter().find(|e| e.focused).is_some_and(|e| e.focus_visible), "Tab shows the focus ring");
    let back = tab_walk(&mut rt, true, 2);
    assert_eq!(back, [walk[158].clone(), walk[157].clone()], "Shift+Tab walks back");
}




fn tab_to(rt: &mut rune::Runtime<State>, needle: &str) -> bool {
    for _ in 0..240 {
        if focused(rt).is_some_and(|path| path.contains(needle)) {
            return true;
        }
        press(rt, Key::Tab, false);
    }
    focused(rt).is_some_and(|path| path.contains(needle))
}

fn await_depth(rt: &mut rune::Runtime<State>, want: usize) -> bool {
    for _ in 0..240 {
        if rt.state.engine.as_ref().is_some_and(|engine| engine.undo_depth() == want) {
            return true;
        }
        rt.frame(1.0 / 60.0);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    false
}

#[test]
fn a_tool_key_reaches_the_canvas_while_a_modeless_dialog_is_open() {
    let (mut rt, _) = board();
    let footprint = rt.state.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    rt.state.set_selection(HashSet::from([footprint]));
    rt.update(|s: &mut State, _| crate::dialogs::open(s, &crate::dialogs::pcb::UPDATE_PCB));
    frames(&mut rt, 3);
    assert!(rt.state.palette.form.is_some(), "the modeless dialog is open");
    let canvas = super::layout_tests::rect_of(&rt, &format!("canvas{}", super::BOARD));
    let dialog = super::layout_tests::rect_of(&rt, "palette");
    let (x, y) = (canvas[0] + 24.0, canvas[1] + 24.0);
    assert!(x < dialog[0] || x > dialog[0] + dialog[2] || y < dialog[1] || y > dialog[1] + dialog[3], "the press point {x},{y} is beside the dialog rect {dialog:?}");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    frames(&mut rt, 3);
    assert!(rt.state.palette.form.is_some(), "a click beside the modeless dialog leaves it open");
    let scale = |rt: &mut rune::Runtime<State>| {
        let mut value = 0.0;
        rt.update(|s: &mut State, _| value = s.canvases[super::BOARD].points_per_nm);
        value
    };
    let before = scale(&mut rt);
    rt.wheel_event(rune::WheelEvent::new(0.0, 10.0).at(x, y));
    frames(&mut rt, 2);
    assert_ne!(scale(&mut rt), before, "the wheel beside the dialog zooms the canvas");
    assert!(rt.state.palette.form.is_some(), "the wheel beside the dialog leaves it open");
    rt.state.set_selection(HashSet::from([footprint]));
    let rotate = key_of(&rt.state, "pcbnew.InteractiveEdit.rotateCcw");
    rt.key(rotate.clone());
    assert!(await_depth(&mut rt, 1), "the rotate key reaches the canvas tool while the dialog is open");
    assert!(rt.state.palette.form.is_some(), "the dialog is still open after the rotate");
    rt.key(key_of(&rt.state, "common.Interactive.undo"));
    assert!(await_depth(&mut rt, 0), "the rotation undoes again");
    assert!(tab_to(&mut rt, "arg-"), "Tab reaches a dialog field: {:?}", focused(&rt));
    rt.key(rotate);
    frames(&mut rt, 10);
    assert_eq!(rt.state.engine.as_ref().unwrap().undo_depth(), 0, "with focus in the dialog the key does not rotate");
    assert!(rt.state.palette.form.is_some(), "the dialog is still open");
}

const DIALOG_SCENES: &[&str] = &[
    "annotate", "symbol-fields-table", "footprint-assignment", "update-pcb", "update-schematic-from-pcb", "schematic-setup", "bom-dialog", "plot-schematic", "print-schematic",
    "export-netlist", "update-symbols", "change-symbols", "page-settings-schematic", "assign-netclass", "sim-model-editor", "board-footprint-properties",
    "pad-properties", "track-properties", "via-properties", "zone-properties", "zone-manager", "board-setup", "rule-editor", "teardrops", "cleanup-tracks",
    "edit-tracks-vias", "delete-items", "swap-layers", "change-footprints", "update-footprints", "import-netlist", "reannotate", "board-statistics", "page-settings-board", "plot-board",
    "drill-files", "placement-files", "generate-bom", "export-ipc2581", "export-odb", "export-vrml", "produce-pcb", "print-board", "preferences", "symbol-libraries", "footprint-libraries",
    "configure-paths", "edit-advanced-config", "pcm", "confirm-unsaved", "confirm-error", "confirm-is-ok", "confirm-revert", "confirm-text-entry", "image-converter",
    "embedded-files", "palette", "sheet-chooser", "move-exact", "create-array",
];

const NO_DEFAULT_ACTION: &[(&str, &str)] = &[
    ("rule-editor", "Save is the default button and is disabled until a rule changes"),
    ("pcm", "Apply Pending Changes is the default button and is disabled until a package is marked"),
    ("image-converter", "Export to File is the default button and is disabled until an image is loaded"),
    ("confirm-revert", "the primary action is Revert, which loses work: Enter must not run it"),
    ("palette", "Enter runs the selected row of the list"),
    ("sheet-chooser", "a chooser: its Enter belongs to the chooser pass of agent PD"),
];

#[test]
#[ignore = "release: 185 s: release run"]
fn every_dialog_has_a_default_action_that_enter_presses_or_a_reason_not_to() {
    crate::test_ref::bom_generators();
    let project = project_copy();
    let mut lacking = Vec::new();
    let mut engine_names: Vec<String> = Vec::new();
    for &name in DIALOG_SCENES {
        let Some(rt) = open_scene(&project, name) else { continue };
        let has = rt.elements().into_iter().any(|e| e.default_button && !e.exiting && !e.path.contains("canvas"));
        let unchanged = matches!(name, "annotate" | "update-pcb" | "delete-items");
        if unchanged {
            assert!(rt.elements().into_iter().any(|e| !e.exiting && e.text.as_deref() == Some("Nothing would change.")), "{name} must explain why the action is disabled on pic_programmer");
        }
        if has == (unchanged || NO_DEFAULT_ACTION.iter().any(|(scene, _)| *scene == name)) {
            lacking.push(name);
        }
        let root = rt.elements().into_iter().find(|e| e.default_button).map(|e| dialog_root(&e.path));
        for element in rt.elements().into_iter().filter(|e| !e.exiting && root.as_ref().is_some_and(|root| e.path.starts_with(root.as_str()))) {
            for shown in element.text.iter().chain(element.label.iter()) {
                if let Some(command) = falcon_engine::core::commands::COMMANDS.iter().find(|command| shown.contains(command.name)) {
                    engine_names.push(format!("{name}: {shown:?} shows {}", command.name));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&project);
    assert!(engine_names.is_empty(), "a dialog shows an engine command name: {engine_names:?}");
    assert!(lacking.is_empty(), "dialogs without a default action: {lacking:?}");
}

fn destructive(label: &str) -> bool {
    ["delete", "remove", "discard", "clear", "erase", "revert", "overwrite"].iter().any(|word| label.to_lowercase().contains(word))
}

fn project_copy() -> std::path::PathBuf {
    let source = std::path::Path::new(crate::test_ref::demo("pic_programmer"));
    let directory = crate::test_ref::scratch("focus-test");
    for entry in std::fs::read_dir(source).unwrap().flatten().filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    directory
}

fn open_scene(project: &std::path::Path, name: &str) -> Option<rune::Runtime<State>> {
    let (_, scene) = super::SCENES.iter().find(|(scene, _)| *scene == name)?;
    let project = project.join("pic_programmer.kicad_pro");
    let mut rt = super::layout_tests::runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(super::open::open(&project, s.look(), None).unwrap());
        s.manager.shown = false;
        scene(s);
    });
    frames(&mut rt, 40);
    Some(rt)
}

fn dialog_root(path: &str) -> String {
    path.split('/').take(2).collect::<Vec<_>>().join("/")
}

#[test]
#[ignore = "release: 228 s: release run"]
fn every_dialog_opens_on_a_field_or_its_main_action_and_escape_closes_it() {
    let mut faults = Vec::new();
    let mut enter_idle = Vec::new();
    let project = project_copy();
    for &name in DIALOG_SCENES {
        let Some(mut rt) = open_scene(&project, name) else {
            faults.push(format!("{name}: no such scene"));
            continue;
        };
        let Some(info) = rt.elements().into_iter().find(|e| e.focused) else {
            faults.push(format!("{name}: nothing has the focus"));
            continue;
        };
        if destructive(info.label.as_deref().unwrap_or_default()) {
            faults.push(format!("{name}: opens with the focus on {:?}", info.label));
        }
        let root = dialog_root(&info.path);
        if info.path.contains("canvas") {
            faults.push(format!("{name}: the canvas has the focus"));
            continue;
        }
        let shown = |rt: &rune::Runtime<State>| rt.elements().into_iter().any(|e| !e.exiting && e.path.starts_with(&root));
        press(&mut rt, Key::Escape, false);
        frames(&mut rt, 20);
        if shown(&rt) {
            faults.push(format!("{name}: Escape leaves {root} open"));
        }
        let Some(mut rt) = open_scene(&project, name) else { continue };
        let before = rt.elements().into_iter().filter(|e| e.path.starts_with(&root)).map(|e| (e.path, e.text)).collect::<Vec<_>>();
        press(&mut rt, Key::Enter, false);
        frames(&mut rt, 20);
        let after = rt.elements().into_iter().filter(|e| !e.exiting && e.path.starts_with(&root)).map(|e| (e.path, e.text)).collect::<Vec<_>>();
        if before == after {
            enter_idle.push(name);
        }
    }
    let _ = std::fs::remove_dir_all(&project);
    assert!(faults.is_empty(), "{faults:#?}");
}


#[test]
fn ctrl_z_in_the_footprint_checker_brings_a_deleted_marker_back() {
    let project = std::path::PathBuf::from(crate::test_ref::demo("pic_programmer"));
    let mut rt = open_scene(&project, "footprint-checker-chosen").unwrap();
    let listed = |rt: &rune::Runtime<State>| rt.state.palette.form.as_ref().unwrap().messages.len();
    let before = listed(&rt);
    rt.update(|s: &mut State, _| {
        let delete = s.palette.form.as_ref().unwrap().dialog.unwrap().buttons.iter().find(|button| button.label == "Delete Marker").unwrap();
        (delete.press)(s);
    });
    frames(&mut rt, 2);
    assert!(listed(&rt) < before, "the chosen marker is deleted");
    let undo = key_of(&rt.state, "common.Interactive.undo");
    rt.key(undo);
    frames(&mut rt, 2);
    assert_eq!(listed(&rt), before, "Ctrl+Z restores the marker that the toast says it can");
}
