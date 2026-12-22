use std::path::Path;

use super::keymap::Action;
use super::palette::menu::{Pick, Row, target_of};
use super::palette::{Target, disabled};
use super::{State, View, open};

use crate::test_ref::pic_project as pic_path;

const TABLE_SELECTION_IDS: [&str; 3] = ["common.InteractiveSelection.SelectColumns", "common.InteractiveSelection.Rows", "common.InteractiveSelection.SelectTable"];

fn command_target(s: &State, id: &str) -> Target {
    target_of(s, id).unwrap_or_else(|| panic!("{id} has no target"))
}

fn collect_picks(rows: &[Row], picks: &mut Vec<Target>) {
    for row in rows {
        match row {
            Row::Item { pick: Pick::Run(target), .. } => picks.push(target.clone()),
            Row::Submenu { rows, .. } => collect_picks(rows, picks),
            _ => {}
        }
    }
}

#[test]
fn zoom_in_of_the_view_menu_zooms_in_every_editor() {
    for view in [View::Board, View::Schematic, View::Symbol, View::Footprint, View::Gerber] {
        let mut s = State::blank();
        s.ui.view = view;
        let canvas = s.ui.view.canvas();
        s.canvases[canvas].set_viewport([1000.0, 800.0]);
        let (_, before) = s.canvases[canvas].destination();
        let factor_in = s.zoom_step_factor(true);
        let Target::Command(action) = command_target(&s, "common.Control.zoomInCenter") else { panic!("{view:?}: Zoom In of the View menu resolves to no command") };
        s.run(action);
        let (_, after) = s.canvases[canvas].destination();
        assert!((after - before * factor_in).abs() <= before * factor_in * 1e-9, "{view:?}: Zoom In grows the zoom by one step: {before} -> {after}");
        let landed = s.canvases[canvas].destination();
        s.canvases[canvas].jump_to(landed);
        let factor_out = s.zoom_step_factor(false);
        let Target::Command(action) = command_target(&s, "common.Control.zoomOutCenter") else { panic!("{view:?}: Zoom Out of the View menu resolves to no command") };
        s.run(action);
        let (_, out) = s.canvases[canvas].destination();
        assert!((out - after * factor_out).abs() <= after * factor_out * 1e-9, "{view:?}: Zoom Out shrinks the zoom by one step: {after} -> {out}");
    }
    let mut s = State::blank();
    s.ui.view = View::Board3d;
    let zoom_before = s.viewer3d.camera.zoom;
    s.run(Action::V3dZoomInCenter);
    s.viewer3d.camera.interpolate(1.0);
    assert!(s.viewer3d.camera.zoom < zoom_before, "the 3D viewer still zooms in: {zoom_before} -> {}", s.viewer3d.camera.zoom);
}

#[test]
fn zoom_in_of_the_menu_keeps_the_view_centre() {
    let mut s = State::blank();
    s.ui.view = View::Board;
    let canvas = s.ui.view.canvas();
    s.canvases[canvas].set_viewport([1000.0, 800.0]);
    s.ui.pointer = Some([200.0, 150.0]);
    for center_on_zoom in [false, true] {
        s.ui.common.input_center_on_zoom = center_on_zoom;
        let (centre, _) = s.canvases[canvas].destination();
        s.run(Action::V3dZoomInCenter);
        s.run(Action::V3dZoomOutCenter);
        let (moved, _) = s.canvases[canvas].destination();
        assert_eq!(moved, centre, "zooming about the centre keeps the centre (input_center_on_zoom={center_on_zoom})");
        assert_eq!(s.pointer_warp, None, "the centre zoom never warps the pointer");
    }
}

#[test]
fn refresh_in_the_3d_viewer_rebuilds_the_model() {
    let mut s = State::blank();
    s.ui.view = View::Board3d;
    s.viewer3d.stale = false;
    s.run(Action::ZoomRedraw);
    assert!(s.viewer3d.stale, "Refresh marks the 3D model for a rebuild");
}

#[test]
fn a_command_with_no_effect_in_a_view_says_why() {
    let mut s = State::blank();
    s.ui.view = View::Board3d;
    assert_eq!(disabled(&s, &Target::Command(Action::ZoomSelection)), Some("The 3D viewer has no selection."));
    s.ui.view = View::Gerber;
    assert_eq!(disabled(&s, &Target::Command(Action::ZoomSelection)), Some("The Gerber viewer has no selection."));
    s.ui.view = View::Board;
    assert_eq!(disabled(&s, &Target::Command(Action::FootprintExportView)), Some("Open a footprint in the footprint editor first."));
}

#[test]
fn the_table_selection_commands_have_a_target() {
    let mut s = State::blank();
    for view in [View::Board, View::Schematic] {
        s.ui.view = view;
        for id in TABLE_SELECTION_IDS {
            assert_eq!(command_target(&s, id), Target::Command(Action::Command(id)), "{view:?}: {id}");
        }
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Board);
    super::tools::table_cells_scene(&mut s);
    let cell = s.engine.as_ref().unwrap().design().pcb().drawings.iter().rev().find_map(|drawing| match drawing {
        falcon_engine::pcb::item::Drawing::Table(table) => table.cells.first().map(|cell| cell.textbox.uuid),
        _ => None,
    }).expect("the scene adds a table");
    s.set_selection([cell].into_iter().collect());
    let mut picks = Vec::new();
    collect_picks(&super::palette::menu::rows(&s), &mut picks);
    for id in TABLE_SELECTION_IDS {
        assert!(picks.contains(&Target::Command(Action::Command(id))), "the context menu of a selected cell lists {id}");
    }
}

fn pic_board() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Board);
    s
}

fn with_copper_layers(s: &mut State, copper: usize) {
    s.doc.layers = (0..copper).map(|i| super::model::LayerRow { id: super::model::LayerId(2 * i as u8), name: format!("L{i}"), visible: true, opacity: 255 }).collect();
}

fn refused(s: &State, action: Action) -> bool {
    disabled(s, &Target::Command(action)).is_some()
}

#[test]
fn an_inner_layer_command_of_a_two_layer_board_is_disabled_with_a_reason() {
    let mut s = State::blank();
    s.ui.view = View::Board;
    with_copper_layers(&mut s, 2);
    assert_eq!(disabled(&s, &Target::Command(Action::LayerInner(1))), Some("The board has no such inner layer."));
    with_copper_layers(&mut s, 4);
    assert_eq!(disabled(&s, &Target::Command(Action::LayerInner(1))), None);
    s.run(Action::LayerInner(1));
    assert_eq!(s.doc.active_layer, super::model::LayerId(4));
}

#[test]
fn swap_of_one_item_is_disabled() {
    let mut s = pic_board();
    let items: Vec<_> = s.engine.as_ref().unwrap().design().pcb().footprints.iter().take(2).map(|footprint| footprint.uuid).collect();
    assert!(items.len() == 2, "the board has two footprints to select");
    s.set_selection(Default::default());
    assert_eq!(disabled(&s, &Target::Command(Action::Swap)), Some("Select two or more items first."));
    s.set_selection(items[..1].iter().copied().collect());
    assert_eq!(disabled(&s, &Target::Command(Action::Swap)), Some("Select two or more items first."));
    s.set_selection(items.iter().copied().collect());
    assert_eq!(disabled(&s, &Target::Command(Action::Swap)), None);
}

#[test]
fn a_drawing_tool_reports_the_commands_that_do_not_fit_its_shape() {
    let mut s = pic_board();
    s.run(Action::DrawLine);
    assert!(refused(&s, Action::DrawArcPosture), "line tool: arc posture");
    assert!(!refused(&s, Action::DrawWidthUp), "line tool: line width");
    assert!(refused(&s, Action::DrawCloseOutline), "line tool: close outline");
    assert!(refused(&s, Action::DrawDimensionArrows), "line tool: dimension arrows");
    assert!(!refused(&s, Action::DrawDeleteLastPoint), "line tool: delete last point");
    s.run(Action::DrawArc);
    assert!(!refused(&s, Action::DrawArcPosture), "arc tool: arc posture");
    s.run(Action::DrawAlignedDimension);
    assert!(refused(&s, Action::DrawWidthUp), "aligned dimension: line width");
    assert!(!refused(&s, Action::DrawDimensionArrows), "aligned dimension: dimension arrows");
    s.run(Action::DrawPolygon);
    assert!(!refused(&s, Action::DrawCloseOutline), "polygon tool: close outline");
    assert!(refused(&s, Action::DrawDimensionArrows), "polygon tool: dimension arrows");
    s.run(Action::DrawVia);
    assert!(refused(&s, Action::DrawWidthUp), "via tool: line width");
}

#[test]
fn highlight_net_and_footprint_diff_name_what_to_select() {
    let mut s = pic_board();
    s.set_selection(Default::default());
    assert_eq!(disabled(&s, &Target::Command(Action::HighlightNetSelection)), Some("Select a pad, track, via or zone first."));
    assert_eq!(disabled(&s, &Target::Command(Action::DiffFootprint)), Some("Select a footprint first."));
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.first().expect("the board has a footprint").uuid;
    s.set_selection([footprint].into_iter().collect());
    assert_eq!(disabled(&s, &Target::Command(Action::HighlightNetSelection)), None);
    assert_eq!(disabled(&s, &Target::Command(Action::DiffFootprint)), None);
}

#[test]
fn autoplace_fields_without_a_selection_or_pointer_says_why() {
    let mut s = pic_board();
    s.set_view(View::Schematic);
    s.set_selection(Default::default());
    s.ui.pointer = None;
    let autoplace = Action::BoardEdit(super::tools::edit_keys::Edit::AutoplaceFields);
    assert_eq!(disabled(&s, &Target::Command(autoplace)), Some("Select a symbol, sheet or label first."));
    let symbol = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
            falcon_engine::sch::screen::SchItem::Symbol(symbol) => Some(symbol.uuid),
            _ => None,
        }).expect("the schematic has a symbol")
    };
    s.set_selection([symbol].into_iter().collect());
    assert_eq!(disabled(&s, &Target::Command(autoplace)), None);
}

#[test]
fn the_rule_area_commands_are_disabled_in_the_wire_tool() {
    let mut s = pic_board();
    s.set_view(View::Schematic);
    super::tools::sheet_draw_scene(&mut s, super::tools::SheetDrawKind::Wire, &[(50_800, 50_800), (76_200, 76_200)], (76_200, 76_200), false);
    assert!(super::tools::sheet_drawing(&s), "the rigged wire has a segment");
    assert_eq!(disabled(&s, &Target::Command(Action::SheetCloseOutline)), Some("The rule area tool has points to delete and an outline to close."));
    assert_eq!(disabled(&s, &Target::Command(Action::SheetDeleteLastPoint)), Some("The rule area tool has points to delete and an outline to close."));
    assert_eq!(disabled(&s, &Target::Command(Action::SheetPosture)), None);
    super::tools::sheet_draw_scene(&mut s, super::tools::SheetDrawKind::RuleArea, &[(50_800, 50_800), (76_200, 76_200)], (76_200, 76_200), false);
    assert_eq!(disabled(&s, &Target::Command(Action::SheetCloseOutline)), None);
    assert_eq!(disabled(&s, &Target::Command(Action::SheetDeleteLastPoint)), None);
    assert_eq!(disabled(&s, &Target::Command(Action::SheetPosture)), None);
}

#[test]
fn diff_symbol_without_a_selection_says_why() {
    let mut s = pic_board();
    s.set_view(View::Schematic);
    s.set_selection(Default::default());
    assert_eq!(disabled(&s, &Target::Command(Action::DiffSymbol)), Some("Select a symbol first."));
    let symbol = s.doc.components.iter().find_map(|component| component.symbols.first().map(|symbol| symbol.id)).expect("the schematic has a symbol");
    s.set_selection([symbol].into_iter().collect());
    assert_eq!(disabled(&s, &Target::Command(Action::DiffSymbol)), None);
}

#[test]
fn refresh_plugins_and_draw_bezier_appear_in_the_palette_of_their_menus() {
    let mut s = State::blank();
    s.set_view(View::Schematic);
    s.ui.query = rune::TextEdit::new("Refresh Plugins");
    let hits = super::palette::hits(&s);
    assert!(hits.iter().any(|hit| hit.target == Target::Command(Action::RefreshPlugins) && hit.disabled.is_none()), "Refresh Plugins is offered, enabled, in the schematic palette");
    let mut s = State::blank();
    s.set_view(View::Symbol);
    s.ui.query = rune::TextEdit::new("Bezier");
    let hits = super::palette::hits(&s);
    assert!(hits.iter().any(|hit| hit.target == Target::Command(Action::DrawBezier) && hit.disabled.is_none()), "Draw Bezier is offered, enabled, in the symbol palette");
}

#[test]
fn rescue_says_what_falcon_does() {
    let s = State::blank();
    assert_eq!(disabled(&s, &Target::Menu("pcbnew.EditorControl.rescueAutosave")), Some("Falcon offers to recover a newer autosave when you open the project."));
}

#[test]
fn compare_footprint_takes_the_footprint_the_inspector_selects() {
    let mut s = pic_board();
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.first().expect("the board has a footprint").uuid;
    s.set_selection([footprint].into_iter().collect());
    s.diff_selected_footprint();
    assert!(s.checks.inspection.is_some(), "the comparison opens: {:?}", s.ui.toasts.iter().map(|toast| toast.detail.clone()).collect::<Vec<_>>());
}
