use std::fs;
use std::path::PathBuf;

use falcon_engine::jobs::RPT_SEVERITY_EXCLUSION;
use serde_json::json;

use super::super::super::keymap::Action;
use super::super::super::open;
use super::super::super::{State, View};
use super::super::edit::{CheckPick, exclude, marker_menu, pick_now, press_row};
use super::{Checker, Section, Severity};
use crate::test_ref::reference;

fn opened(name: &str) -> (State, PathBuf) {
    let dir = crate::test_ref::scratch(&format!("checks-panel-{name}"));
    crate::test_ref::copy_dir(&reference("kicad/demos/pic_programmer"), &dir);
    let mut s = State::blank();
    s.install(open::open(&dir.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    (s, dir)
}

fn finish(s: &mut State) {
    let result = s.checks.running.as_ref().expect("a check runs").result.recv().expect("the check thread answers");
    s.finish_check(result);
}

fn counts(s: &State) -> [usize; 3] {
    let badges = s.checks.badges().unwrap();
    [badges[0].0, badges[1].0, badges[2].0]
}

fn first(s: &State) -> u32 {
    s.doc.violations.first().expect("the run lists a violation").id
}

#[test]
fn an_exclusion_with_a_comment_moves_the_badges_survives_undo_and_redo_and_is_in_the_project_file() {
    let (mut s, dir) = opened("exclude");
    super::super::remove_power_flags(&mut s);
    s.run(Action::RunErc);
    finish(&mut s);
    let before = counts(&s);
    let id = first(&s);
    let key = s.checks.subject(id).unwrap().key;
    let was_warning = s.doc.violations[0].severity == Severity::Warning;

    exclude(&mut s, id, "checked by hand");
    let after = counts(&s);
    assert_eq!(after[2], before[2] + 1);
    assert_eq!(after[0] + after[1] + 1, before[0] + before[1]);
    assert!(s.checks.severities() & RPT_SEVERITY_EXCLUSION == 0, "the default filter hides the exclusion");
    assert!(!s.doc.violations.iter().any(|v| v.id == id) || s.doc.violations.iter().find(|v| v.id == id).unwrap().severity != Severity::Exclusion);

    s.toggle_severity(RPT_SEVERITY_EXCLUSION);
    let marker = s.checks.erc.as_ref().unwrap().markers.markers.iter().find(|m| m.node.key == key).unwrap();
    assert!(marker.node.is_excluded());
    assert_eq!(marker.node.comment.as_deref(), Some("checked by hand"));
    assert!(marker.node.text.starts_with(if was_warning { "Excluded warning: " } else { "Excluded error: " }), "{}", marker.node.text);
    assert_eq!(s.checks.erc_screen().len(), s.checks.erc_drawn.iter().flatten().count());
    let drawn = s.sheets.as_ref().unwrap().markers.iter().filter(|m| m.marker.layer == falcon_engine::settings::layer_ids::LAYER_ERC_EXCLUSION).count();
    assert_eq!(drawn, after[2], "the sheet draws each exclusion with the exclusion colour");

    let project = fs::read_to_string(dir.join("pic_programmer.kicad_pro")).unwrap();
    assert!(!project.contains("checked by hand"), "the project file changes on save");
    s.run(Action::Save);
    let project = fs::read_to_string(dir.join("pic_programmer.kicad_pro")).unwrap();
    assert!(project.contains("checked by hand") && project.contains("erc_exclusions"));

    s.run(Action::Undo);
    assert_eq!(counts(&s), before);
    let marker = s.checks.erc.as_ref().unwrap().markers.markers.iter().find(|m| m.node.key == key).unwrap();
    assert!(!marker.node.is_excluded() && marker.node.comment.is_none());
    s.run(Action::Redo);
    assert_eq!(counts(&s), after);

    let at_index = s.checks.erc.as_ref().unwrap().markers.markers.iter().position(|m| m.node.key == key).unwrap();
    let at = s.checks.id_at(Checker::Electrical, at_index).unwrap();
    pick_now(&mut s, CheckPick::RemoveExclusion(at));
    assert_eq!(counts(&s), before);
    let _ = fs::remove_dir_all(dir);
}




#[test]
fn an_injected_marker_is_listed_on_the_violations_page_with_the_text_of_its_item() {
    let (directory, mut s) = crate::shell::plot_board_tests::board_copy("inject-drc");
    let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[0].uuid;
    let args = serde_json::json!({ "severity": "error", "message": "Injected by a plugin", "items": [footprint.to_string()], "point": [1_000_000, 2_000_000] });
    s.engine_apply(falcon_engine::core::Call { command: "board.inject_marker".into(), args }).unwrap();
    let injected = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.markers.clone();
    assert_eq!(injected.len(), 1);
    s.list_injected_markers(injected);
    let drc = s.checks.drc.as_ref().expect("the list exists without a run");
    assert_eq!((drc.markers.markers.len(), drc.markers.errors, drc.markers.warnings), (1, 1, 0));
    let node = &drc.markers.markers[0].node;
    assert_eq!(node.text, "Error: Injected by a plugin");
    assert_eq!(node.items.len(), 1);
    assert!(!node.items[0].1.is_empty(), "the item has the description of the footprint");
    s.show_checker(Checker::Design);
    assert_eq!(s.doc.violations.len(), 1);
    let _ = std::fs::remove_dir_all(&directory);
}

fn listed_markers(s: &State) -> Vec<u32> {
    s.checks.rows.iter().filter_map(|row| if let super::Row::Marker(id) = row { Some(*id) } else { None }).collect()
}

fn menu_pick(s: &State, label: &str) -> CheckPick {
    let rows = &s.palette.menu.as_ref().expect("a menu opens").rows;
    rows.iter()
        .find_map(|row| match row {
            super::super::super::palette::menu::Row::Item { label: l, pick: super::super::super::palette::menu::Pick::Check(pick), .. } if l == label => Some(pick.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the menu lists {label}"))
}

#[test]
fn ctrl_and_shift_pick_several_rows_and_one_menu_choice_excludes_them_all_as_one_undo_step() {
    let (mut s, dir) = opened("many");
    super::super::remove_power_flags(&mut s);
    s.run(Action::RunErc);
    finish(&mut s);
    let rows = listed_markers(&s);
    assert!(rows.len() >= 4, "{rows:?}");
    let before = counts(&s);

    press_row(&mut s, rows[0], false, false);
    press_row(&mut s, rows[2], true, false);
    assert_eq!(s.checks.picked, vec![rows[0], rows[2]]);
    press_row(&mut s, rows[2], true, false);
    assert_eq!(s.checks.picked, vec![rows[0]]);
    press_row(&mut s, rows[1], false, false);
    press_row(&mut s, rows[3], false, true);
    assert_eq!(s.checks.picked, rows[1..=3].to_vec());

    marker_menu(&mut s, rows[2], [0.0; 4]);
    let pick = menu_pick(&s, "Exclude 3 violations");
    pick_now(&mut s, pick);
    let after = counts(&s);
    assert_eq!(after[2], before[2] + 3);
    s.run(Action::Undo);
    assert_eq!(counts(&s), before, "one undo takes back every exclusion of the choice");
    press_row(&mut s, rows[0], false, false);
    assert!(s.checks.picked.is_empty(), "a plain click picks one row again");
    let _ = fs::remove_dir_all(dir);
}



#[test]
fn the_marker_menu_offers_the_flag_only_for_power_pin_not_driven() {
    use falcon_engine::sch::erc::item::ErcCode;
    use falcon_engine::sch::screen::SchItem;
    let (mut s, dir) = opened("power-flag");
    super::super::remove_power_flags(&mut s);
    s.run(Action::RunErc);
    finish(&mut s);
    let Some(index) = s.checks.erc.as_ref().unwrap().markers.markers.iter().position(|marker| marker.code == ErcCode::PowerpinNotDriven) else {
        panic!("deleting every PWR_FLAG leaves an undriven power pin");
    };
    let id = s.checks.id_at(Checker::Electrical, index).unwrap();
    let position = s.checks.erc.as_ref().unwrap().markers.markers[index].position;
    marker_menu(&mut s, id, [0.0; 4]);
    let pick = menu_pick(&s, "Add PWR_FLAG to this net");
    assert_eq!(pick, CheckPick::AddPowerFlag(id));

    for other in [ErcCode::PinNotDriven, ErcCode::PinToPinWarning] {
        s.checks.erc.as_mut().unwrap().markers.markers[index].code = other;
        marker_menu(&mut s, id, [0.0; 4]);
        assert!(!s.palette.menu.as_ref().unwrap().rows.iter().any(|row| matches!(row,
            super::super::super::palette::menu::Row::Item { label, .. } if label == "Add PWR_FLAG to this net"
        )), "{other:?}");
    }
    s.checks.erc.as_mut().unwrap().markers.markers[index].code = ErcCode::PowerpinNotDriven;
    marker_menu(&mut s, id, [0.0; 4]);
    let pick = menu_pick(&s, "Add PWR_FLAG to this net");
    let before: Vec<u32> = s.doc.violations.iter().map(|violation| violation.id).collect();
    pick_now(&mut s, pick);
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "PWR_FLAG added" && toast.detail.contains("on net")), "{:?}", s.ui.toasts);
    let after: Vec<u32> = s.doc.violations.iter().map(|violation| violation.id).collect();
    assert_eq!(before, after, "the marker list keeps its order until ERC runs again");
    let flag_at = |s: &State| {
        let design = s.engine.as_ref().unwrap().design();
        design.documents().into_iter().filter(|doc| matches!(doc, falcon_engine::core::DocId::Screen(_))).any(|doc| {
            let screen = design.screen(doc);
            screen.items.iter().any(|item| match item {
                SchItem::Symbol(symbol) if symbol.lib_id.item_name.eq_ignore_ascii_case("PWR_FLAG") => falcon_engine::sch::wires::symbol_pins(symbol, screen.lib_symbols.get(&symbol.sch_symbol_library_name())).iter().any(|pin| pin.position == position),
                _ => false,
            })
        })
    };
    assert!(flag_at(&s), "the flag lands on the marked pin");

    s.run(Action::RunErc);
    finish(&mut s);
    assert!(!s.checks.erc.as_ref().unwrap().markers.markers.iter().any(|marker| marker.code == ErcCode::PowerpinNotDriven && marker.position == position), "ERC no longer lists that pin");
    s.run(Action::Undo);
    assert!(!flag_at(&s), "one undo removes the flag");
    let _ = fs::remove_dir_all(dir);
}

fn kux_drawn(s: &State) -> Vec<u64> {
    s.canvases[crate::shell::SHEET].scene.digest_drawn()
}

fn kux_built_new(s: &mut State) -> Vec<u64> {
    s.sheets.as_mut().unwrap().forget_visits();
    s.rebuild_sheet();
    kux_drawn(s)
}

#[test]
fn kux_after_every_marker_path_the_shown_sheet_equals_a_sheet_built_new() {
    let (mut s, dir) = opened("kux-fresh");
    super::super::remove_power_flags(&mut s);
    super::super::break_traces(&mut s);
    s.set_view(View::Schematic);
    kux_built_new(&mut s);
    let mut differing = Vec::new();
    let mut check = |s: &mut State, what: &str| {
        let kept = kux_drawn(s);
        if kept != kux_built_new(s) {
            differing.push(what.to_owned());
        }
    };
    s.run(Action::RunDrc);
    finish(&mut s);
    check(&mut s, "first DRC, no ERC yet");
    s.run(Action::RunErc);
    finish(&mut s);
    check(&mut s, "ERC");
    s.run(Action::RunErc);
    finish(&mut s);
    check(&mut s, "ERC again");
    let current = s.sheets.as_ref().unwrap().current;
    let symbol = s.doc.components.iter().flat_map(|c| &c.symbols).find(|r| r.sheet == current).unwrap().id;
    s.set_selection([symbol].into_iter().collect());
    s.run(Action::RunDrc);
    finish(&mut s);
    s.set_view(View::Schematic);
    s.catch_up_sheet_emphasis();
    check(&mut s, "DRC with a symbol selected");
    s.delete_board_markers();
    check(&mut s, "board markers deleted");
    s.show_checker(Checker::Electrical);
    let id = first(&s);
    exclude(&mut s, id, "kux");
    check(&mut s, "ERC exclusion");
    s.go_to_sheet(1);
    s.go_to_sheet(0);
    s.run(Action::RunDrc);
    finish(&mut s);
    s.go_to_sheet(1);
    check(&mut s, "visited sheet after a DRC");
    s.go_to_sheet(0);
    s.run(Action::RunErc);
    finish(&mut s);
    s.go_to_sheet(1);
    check(&mut s, "visited sheet after an ERC");
    s.set_view(View::Board);
    s.run(Action::RunErc);
    finish(&mut s);
    s.set_view(View::Schematic);
    s.catch_up_sheet_emphasis();
    check(&mut s, "ERC from the board, then the sheet");
    s.set_view(View::Board);
    s.run(Action::RunDrc);
    finish(&mut s);
    s.set_view(View::Schematic);
    s.catch_up_sheet_emphasis();
    check(&mut s, "DRC from the board, then the sheet");
    assert!(differing.is_empty(), "{differing:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn kux_a_board_check_that_ends_under_a_sheet_tool_preview_leaves_the_preview_or_the_sheet() {
    use falcon_render::Emphasis;
    let (mut s, dir) = opened("kux-preview");
    s.set_view(View::Schematic);
    let colors = crate::theme::schematic::sheet_colors(s.ui.layer_colors, &s.theme.c, s.ui.user_theme.as_deref());
    let mut built = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().scene_of(schematic, colors, &s.ui.eeschema)
    };
    let marked: Vec<_> = built.items.iter().flat_map(|item| item.handles.iter().copied()).filter(|h| !built.backgrounds.contains(h)).collect();
    marked.iter().for_each(|&h| built.scene.set_emphasis(h, Emphasis::Highlight));
    s.canvases[crate::shell::SHEET].scene = built.scene;
    let lit = |s: &State| marked.iter().filter(|&&h| s.canvases[crate::shell::SHEET].scene.emphasis(h) == Emphasis::Highlight).count();
    let (preview, _before) = (kux_drawn(&s), lit(&s));
    s.delete_board_markers();
    let (after, _still, _serial) = (kux_drawn(&s), lit(&s), s.canvases[crate::shell::SHEET].scene.serial());
    let sheet = kux_built_new(&mut s);
    assert!(after == preview || after == sheet, "the sheet's highlight was written over the tool preview by the handles of another scene");
    let _ = fs::remove_dir_all(&dir);
}


fn probe_the_sheet_scene(s: &mut State) -> usize {
    use falcon_engine::geom::V2;
    use falcon_render::{LayerStyle, Shape};
    let scene = &mut s.canvases[crate::shell::SHEET].scene;
    let layer = scene.add_layer(LayerStyle { color: [1.0; 3], opacity: 1.0, visible: true });
    for k in 0..1_000 {
        scene.insert(layer, &Shape::Circle { center: V2::new(k * 1_000, 0), radius: 100 });
    }
    scene.primitive_count()
}

#[test]
fn a_check_rebuilds_the_sheet_only_when_the_sheet_markers_change() {
    let (mut s, dir) = opened("sheet-rebuild");
    super::super::remove_power_flags(&mut s);
    let count = |s: &State| s.canvases[crate::shell::SHEET].scene.primitive_count();
    let probed = probe_the_sheet_scene(&mut s);
    s.run(Action::RunDrc);
    finish(&mut s);
    assert!(s.checks.drc.is_some());
    assert_eq!(count(&s), probed, "a board check draws no sheet marker, so the sheet is not built again");
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(!s.sheets.as_ref().unwrap().markers.is_empty(), "the schematic of the demo has findings");
    assert!(count(&s) < probed, "new sheet markers are drawn");
    let probed = probe_the_sheet_scene(&mut s);
    s.delete_board_markers();
    assert_eq!(count(&s), probed, "deleting the board markers leaves the sheet");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_saved_drc_report_lists_the_markers_of_the_dialog_without_running_the_check_again() {
    let (mut s, dir) = opened("drc-report");
    super::super::break_traces(&mut s);
    s.run(Action::RunDrc);
    finish(&mut s);
    s.show_checker(Checker::Design);
    let mask = |text: &str| text.lines().filter(|l| !l.contains("\"date\"") && !l.contains("Created on") && !l.contains("report (20")).collect::<Vec<_>>().join("\n");
    let save = |s: &mut State, name: &str| {
        let path = dir.join(name);
        s.save_report(Checker::Design, path.clone());
        s.wait_for_check();
        fs::read_to_string(path).expect("the report is written")
    };
    let query = |s: &State, format: &str, severities: &[&str]| s.engine.as_ref().unwrap().query("drc.report", &json!({ "format": format, "severities": severities })).unwrap()["text"].as_str().unwrap().to_owned();
    for (name, format) in [("DRC.rpt", "report"), ("DRC.json", "json")] {
        assert_eq!(mask(&save(&mut s, name)), mask(&query(&s, format, &["error", "warning"])), "{format}");
    }

    let id = first(&s);
    let before = s.checks.drc.as_ref().unwrap().markers.clone();
    pick_now(&mut s, CheckPick::Delete(id));
    assert_eq!(s.checks.drc.as_ref().unwrap().markers.markers.len() + 1, before.markers.len());
    s.run(Action::Undo);
    assert_eq!(s.checks.drc.as_ref().unwrap().markers, before);
    exclude(&mut s, id, "checked by hand");
    s.toggle_severity(RPT_SEVERITY_EXCLUSION);
    let excluded = save(&mut s, "excluded.rpt");
    assert!(excluded.contains("checked by hand"), "{excluded}");
    assert_eq!(mask(&excluded), mask(&query(&s, "report", &["error", "warning", "exclusion"])));

    pick_now(&mut s, CheckPick::DeleteAll(true));
    let emptied = save(&mut s, "deleted.rpt");
    assert!(emptied.contains("** Found 0 DRC violations **") && emptied.contains("** Found 0 unconnected pads **"), "{emptied}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_saved_report_is_the_report_of_the_checker_in_the_format_of_the_file() {
    let (mut s, dir) = opened("report");
    super::super::remove_power_flags(&mut s);
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(!s.doc.violations.is_empty(), "the report has findings to list");
    s.show_checker(Checker::Electrical);
    let text = dir.join("ERC.rpt");
    let json = dir.join("ERC.json");
    s.save_report(Checker::Electrical, text.clone());
    s.save_report(Checker::Electrical, json.clone());
    s.wait_for_check();
    let engine = s.engine.as_ref().unwrap();
    let query = |format: &str| engine.query("erc.report", &json!({ "format": format, "severities": ["error", "warning"] })).unwrap()["text"].as_str().unwrap().to_owned();
    let mask = |text: &str| text.lines().filter(|l| !l.contains("\"date\"") && !l.contains("Created on") && !l.contains("report (20")).collect::<Vec<_>>().join("\n");
    assert_eq!(mask(&fs::read_to_string(&text).unwrap()), mask(&query("report")));
    assert_eq!(mask(&fs::read_to_string(&json).unwrap()), mask(&query("json")));
    s.save_report(Checker::Electrical, dir.join("ERC"));
    s.wait_for_check();
    assert!(dir.join("ERC.rpt").exists());
    assert_eq!(s.checks.page(), Section::Violations);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn marker_ids_survive_deletion_and_rerun() {
    let (mut s, dir) = opened("stable-ids");
    super::super::remove_power_flags(&mut s);
    s.set_view(View::Schematic);
    super::super::seed_erc_error(&mut s, "stable-ids");
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(s.doc.violations.len() > 5, "the ERC lists more than five markers");
    let third = s.doc.violations[2].clone();
    let fifth = s.doc.violations[4].clone();
    assert_ne!(third.id, fifth.id);
    let before = (listed_markers(&s), counts(&s), s.checks.erc_drawn.clone());
    s.checks.picked = vec![third.id, fifth.id];
    pick_now(&mut s, CheckPick::Delete(third.id));
    assert_eq!(s.checks.picked, vec![fifth.id], "deleting the third marker keeps the pick on the fifth");
    let kept = s.doc.violations.iter().find(|v| v.id == fifth.id).expect("the fifth marker is still listed");
    assert_eq!(kept.message, fifth.message);
    s.run(Action::Undo);
    assert_eq!((listed_markers(&s), counts(&s), s.checks.erc_drawn.clone()), before);
    pick_now(&mut s, CheckPick::Delete(third.id));
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(!s.can_restore_marker());
    assert!(s.checks.picked.contains(&fifth.id), "a marker whose key reappears stays picked after a re-run");
    assert_eq!(s.doc.violations.iter().find(|v| v.id == fifth.id).map(|v| &v.message), Some(&fifth.message));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_reopen_clears_the_check_results() {
    let (mut s, dir) = opened("reopen");
    super::super::remove_power_flags(&mut s);
    s.checks.test_footprints = true;
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(s.checks.erc.is_some() && !s.doc.violations.is_empty());
    s.reopen();
    assert!(s.doc.violations.is_empty(), "the reopened document carries no old markers");
    assert!(s.checks.erc.is_none() && s.checks.drc.is_none());
    assert!(s.checks.problem.is_none());
    assert_eq!(s.ui.selected_violation, None);
    assert!(s.checks.test_footprints, "the user's options survive the reopen");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_fix_clears_the_finding_on_a_rerun_and_undoing_the_fix_brings_it_back_on_the_next_rerun() {
    use falcon_engine::sch::erc::item::ErcCode;
    let (mut s, dir) = opened("fix-rerun");
    super::super::remove_power_flags(&mut s);
    let undriven = |s: &State| s.checks.erc.as_ref().unwrap().markers.markers.iter().filter(|m| m.code == ErcCode::PowerpinNotDriven).count();
    s.run(Action::RunErc);
    finish(&mut s);
    let broken = undriven(&s);
    assert!(broken > 0, "without its flags the design has undriven power pins");
    let index = s.checks.erc.as_ref().unwrap().markers.markers.iter().position(|m| m.code == ErcCode::PowerpinNotDriven).unwrap();
    let position = s.checks.erc.as_ref().unwrap().markers.markers[index].position;
    let id = s.checks.id_at(Checker::Electrical, index).unwrap();

    pick_now(&mut s, CheckPick::AddPowerFlag(id));
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(undriven(&s) < broken, "the flag drives its net, so the rerun lists fewer undriven pins");
    assert!(!s.checks.erc.as_ref().unwrap().markers.markers.iter().any(|m| m.code == ErcCode::PowerpinNotDriven && m.position == position));

    s.run(Action::Undo);
    s.run(Action::RunErc);
    finish(&mut s);
    assert_eq!(undriven(&s), broken, "the undone fix leaves the finding as it was");
    assert!(s.checks.erc.as_ref().unwrap().markers.markers.iter().any(|m| m.code == ErcCode::PowerpinNotDriven && m.position == position));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_late_result_is_discarded_when_the_same_folder_was_opened_again_with_a_new_engine() {
    let (mut s, dir) = opened("late-result");
    super::super::remove_power_flags(&mut s);
    s.run(Action::RunErc);
    let late = s.checks.running.take().expect("a check runs");
    let nonce = s.engine_nonce;
    s.install(open::open(&dir.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    assert_ne!(s.engine_nonce, nonce, "the reopened folder has a new engine");
    assert!(s.checks.running.is_none());
    let result = late.result.recv().expect("the check thread answers");
    s.checks.running = Some(late);
    s.finish_check(result);
    assert!(s.checks.erc.is_none() && s.doc.violations.is_empty(), "the old engine's findings do not show on the new document");
    assert!(s.checks.running.is_none());
    assert!(s.ui.toasts.iter().any(|toast| toast.title == "ERC result discarded"), "{:?}", s.ui.toasts);

    super::super::remove_power_flags(&mut s);
    s.run(Action::RunErc);
    finish(&mut s);
    assert!(!s.doc.violations.is_empty(), "a run on the new engine lists its findings");
    let _ = fs::remove_dir_all(dir);
}
