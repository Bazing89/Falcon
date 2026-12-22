use std::path::Path;

use super::super::super::dock::{Layout, kind_of, load, reflect};
use super::super::super::keymap::Action;
use super::super::super::layout_tests::runtime;
use super::super::super::open;
use super::super::super::{State, View};
use super::super::editor;
use super::{Row, turn_off};
use crate::test_ref::pic_project as pic_path;

const WIDTH: f32 = 1440.0;

fn open_pic() -> rune::Runtime<State> {
    let mut rt = runtime(WIDTH, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
        s.manager.shown = false;
    });
    frames(&mut rt, 3);
    rt
}

fn frames(rt: &mut rune::Runtime<State>, count: usize) {
    for _ in 0..count {
        rt.frame(1.0 / 60.0);
    }
}

fn keys(rt: &rune::Runtime<State>, key: &str) -> Vec<[f32; 4]> {
    rt.elements().iter().filter(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect).collect()
}

fn texts(rt: &rune::Runtime<State>) -> Vec<String> {
    rt.elements().iter().filter_map(|e| e.text.clone()).collect()
}

#[test]
fn the_selection_filter_is_a_panel_of_the_left_navigator_in_the_board() {
    let mut rt = open_pic();
    frames(&mut rt, 10);
    let dock = keys(&rt, "sidebar");
    let collapsed = keys(&rt, "selection-filter");
    assert_eq!(dock.len(), 1, "the navigator is on screen");
    assert_eq!(collapsed.len(), 1, "one selection filter panel root when collapsed: {collapsed:?}");
    let [dx, dy, dw, dh] = dock[0];
    let [x, y, w, h] = collapsed[0];
    let rect = [x, y, w, h];
    assert!(x >= dx && x + w <= dx + dw + 0.5 && y >= dy && y + h <= dy + dh + 0.5, "the panel {rect:?} sits inside the navigator {dock:?}");
    rt.update(|s: &mut State, _| {
        s.set_view(View::Board);
        s.ui.docks[kind_of(View::Board)].filter_open = true;
    });
    frames(&mut rt, 10);
    let expanded = keys(&rt, "selection-filter");
    assert_eq!(expanded.len(), 1, "one selection filter panel root when expanded, no overlay beside it: {expanded:?}");
    let [x, y, w, h] = expanded[0];
    let rect = [x, y, w, h];
    assert!(x >= dx && x + w <= dx + dw + 0.5 && y >= dy && y + h <= dy + dh + 0.5, "the expanded panel {rect:?} sits inside the navigator");
    assert_eq!(keys(&rt, "filter-Tracks").len(), 1, "the expanded panel shows the board rows");
}

#[test]
fn alt_f_expands_the_panel_and_opens_a_hidden_dock() {
    let mut rt = open_pic();
    let mut seen = (false, false, false);
    rt.update(|s: &mut State, _| {
        s.set_view(View::Board);
        let kind = kind_of(View::Board);
        s.ui.docks[kind].sidebar = false;
        s.ui.docks[kind].filter_open = false;
        reflect(s);
        s.run(Action::SelectionFilter);
        seen = (s.ui.docks[kind].sidebar, s.ui.docks[kind].filter_open, s.ui.panels);
    });
    assert!(seen.0, "Alt+F opens the hidden navigator");
    assert!(seen.1, "Alt+F expands the filter panel");
    assert!(seen.2, "Alt+F leaves focus mode");
    frames(&mut rt, 10);
    assert_eq!(keys(&rt, "selection-filter").len(), 1, "the opened dock shows the panel");
    assert_eq!(keys(&rt, "filter-Tracks").len(), 1, "the expanded panel shows its rows");
    rt.update(|s: &mut State, _| {
        let kind = kind_of(View::Board);
        s.ui.docks[kind].sidebar = false;
        reflect(s);
        s.run(Action::SelectionFilter);
        seen = (s.ui.docks[kind].sidebar, s.ui.docks[kind].filter_open, s.ui.panels);
    });
    assert!(seen.0 && seen.1, "with the panel left expanded in a hidden dock, Alt+F shows it and does not collapse it");
}

#[test]
fn the_filter_state_survives_a_restart() {
    let dir = std::env::temp_dir().join(format!("falcon-filter-dock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let names = ["board", "schematic", "gerber", "viewer3d", "footprint", "symbol"];
    let mut layouts = [Layout::defaults(0); 6];
    for (kind, name) in names.iter().enumerate() {
        layouts[kind].filter_open = kind % 2 == 0;
        crate::update_notice::remember_in(&dir, "docks", name, layouts[kind].to_value());
    }
    let mut rt = open_pic();
    let mut seen = [false; 6];
    rt.update(|s: &mut State, _| {
        *s.ui.docks = Layout::all_defaults();
        load(s, &dir);
        for (kind, slot) in seen.iter_mut().enumerate() {
            *slot = s.ui.docks[kind].filter_open;
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(seen, [true, false, true, false, true, false], "filter_open reloads per editor kind");
}

#[test]
fn a_click_the_filter_rejects_flashes_its_row_in_the_panel() {
    let mut rt = open_pic();
    let mut wanted = rune::Color::TRANSPARENT;
    rt.update(|s: &mut State, _| {
        s.set_view(View::Board);
        let kind = kind_of(View::Board);
        s.ui.docks[kind].sidebar = true;
        s.ui.docks[kind].filter_open = false;
        reflect(s);
        turn_off(s, &[Row::Tracks]);
        wanted = s.theme.c.warning.alpha(0.16);
        let canvas = editor(s).canvas();
        s.tools.select.filter.flash(canvas, vec![Row::Tracks], s.ui.now);
    });
    frames(&mut rt, 2);
    let row = rt.elements().iter().find(|e| e.key.as_deref() == Some("filter-Tracks") && !e.exiting).map(|e| e.fill);
    assert_eq!(row, Some(wanted), "the rejected Tracks row flashes in the panel, which expands for the flash");
    let mut stored = true;
    rt.update(|s: &mut State, _| {
        stored = s.ui.docks[kind_of(View::Board)].filter_open;
    });
    assert!(!stored, "the flash does not change the stored expanded state");
    frames(&mut rt, 130);
    assert!(keys(&rt, "filter-Tracks").is_empty(), "after the flash the panel collapses again");
    assert_eq!(keys(&rt, "selection-filter").len(), 1, "the collapsed panel stays in the dock");
}

#[test]
fn the_collapsed_line_counts_the_rows_that_are_on() {
    let mut rt = open_pic();
    frames(&mut rt, 10);
    let shown = texts(&rt);
    assert!(shown.iter().any(|t| t == "All items"), "every kind on reads All items: {shown:?}");
    rt.update(|s: &mut State, _| {
        s.set_view(View::Board);
        turn_off(s, &[Row::Locked]);
    });
    frames(&mut rt, 10);
    let shown = texts(&rt);
    assert!(shown.iter().any(|t| t == "All items"), "Locked alone off still reads All items, as its checkbox does: {shown:?}");
    rt.update(|s: &mut State, _| turn_off(s, &[Row::Tracks, Row::Vias]));
    frames(&mut rt, 10);
    let shown = texts(&rt);
    assert!(shown.iter().any(|t| t == "9 of 12 kinds"), "three of the twelve board kinds off: {shown:?}");
}
