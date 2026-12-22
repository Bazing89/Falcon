use std::path::Path;

use rune::{AppSpec, Env};

use serde_json::json;

use super::dock::{BottomTab, Layout, MIN_CANVAS_W, Resolved, Side, Via, resolve};
use super::frame::Frame;
use super::{BOARD, State, View, inspector, net_inspector, net_navigator, open, search_pane, space};
use crate::theme;

use crate::test_ref::pic_project as pic_path;
const WIDTH: f32 = 1440.0;


pub(super) fn runtime(width: f32, height: f32) -> rune::Runtime<State> {
    let spec = AppSpec {
        scenes: super::SCENES,
        fonts: theme::text::FONTS,
        families: theme::text::FAMILIES,
        setup: Some(super::setup),
        poll: Some(super::poll),
        on_key: Some(super::on_key),
        hold: Some(super::holds),
        hold_input: Some(super::holds_input),
        ..AppSpec::new("Falcon", (width, height), super::init, super::view)
    };
    let mut rt = rune::App::new(spec).headless_runtime((width, height), Env::default());
    rt.frame(0.0);
    rt
}

pub(super) fn tab_and_return(rt: &mut rune::Runtime<State>, key: &str) {
    let press = |rt: &mut rune::Runtime<State>, pressed| {
        rt.key(rune::KeyEvent { key: pressed, mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
    };
    let reached = (0..200).any(|_| {
        press(rt, rune::Key::Tab);
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && e.focused)
    });
    assert!(reached, "Tab reaches {key}");
    press(rt, rune::Key::Enter);
}

pub(super) fn rect_of(rt: &rune::Runtime<State>, key: &str) -> [f32; 4] {
    rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("{key} is on screen")).rect
}

#[test]
fn a_dialog_taller_than_the_window_scrolls_its_fields_and_keeps_the_report_above_the_footer() {
    let path = Path::new(pic_path());
    let mut rt = runtime(WIDTH, 900.0);
    let scene = super::SCENES.iter().find(|(name, _)| *name == "cleanup-tracks").expect("the scene exists").1;
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        scene(s);
    });
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    let [_, report_y, _, report_h] = rect_of(&rt, "arg-messages");
    let [_, apply_y, _, apply_h] = rect_of(&rt, "dialog-apply");
    let [_, card_y, _, card_h] = rect_of(&rt, "arg-form");
    assert!(report_y + report_h <= apply_y + 0.5, "the report ends at {} and the footer starts at {apply_y}", report_y + report_h);
    assert!(apply_y + apply_h <= card_y + card_h + 0.5, "the footer ends at {} and the dialog at {}", apply_y + apply_h, card_y + card_h);
    assert!(card_y + card_h <= 900.0 - space::STATUS_H + 0.5, "the dialog ends at {}", card_y + card_h);
    assert!(((report_h - 8.0 + 4.0) / 20.0).fract() == 0.0, "the list of changes is {report_h} high: it ends on a whole row of 16 px with a 4 px gap, so that no row is cut");
    assert!(card_y + card_h - (apply_y + apply_h) <= (space::DIALOG_FOOTER_H - apply_h) / 2.0 + 0.5, "the footer ends at {} and the dialog at {}: the dialog has no empty band below the footer bar", apply_y + apply_h, card_y + card_h);
}


#[test]
fn the_traffic_lights_share_the_centre_line_of_the_bar() {
    let lights = rune::Chrome { traffic_lights: super::titlebar::mac_titlebar().traffic_lights_origin(), ..rune::Chrome::DEFAULT };
    let [_, light_y, _, light_h] = lights.traffic_light_rects().expect("the bar places the lights")[0];
    let rt = open_pic(WIDTH, 900.0);
    let [_, bar_y, _, bar_h] = rect_of(&rt, "titlebar");
    assert!((light_y + light_h / 2.0 - (bar_y + bar_h / 2.0)).abs() <= 0.5, "the lights centre at {} and the bar at {}", light_y + light_h / 2.0, bar_y + bar_h / 2.0);
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

pub(super) fn open_pic(width: f32, height: f32) -> rune::Runtime<State> {
    let mut rt = runtime(width, height);
    rt.update(|s: &mut State, _| {
        s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
        s.manager.shown = false;
    });
    rt.frame(1.0 / 60.0);
    rt
}

fn rect_opt(rt: &rune::Runtime<State>, key: &str) -> Option<[f32; 4]> {
    rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect)
}

fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 0.6 && inner[1] >= outer[1] - 0.6 && inner[0] + inner[2] <= outer[0] + outer[2] + 0.6 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.6
}

fn frames(rt: &mut rune::Runtime<State>, count: usize) {
    for _ in 0..count {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn the_canvas_is_the_free_rectangle_at_every_window_size() {
    let views = [View::Board, View::Schematic, View::Gerber, View::Board3d, View::Footprint, View::Symbol];
    for (width, height) in [(1440.0, 900.0), (1280.0, 720.0), (960.0, 640.0)] {
        let mut rt = open_pic(width, height);
        for view in views {
            rt.update(move |s: &mut State, _| {
                s.set_view(view);
            });
            for _ in 0..3 {
                rt.frame(1.0 / 60.0);
            }
            let mut expected = [0.0; 4];
            rt.update(|s: &mut State, _| {
                expected = Frame::of(s, [width, height]).free();
            });
            let canvas = rect_of(&rt, "canvas");
            for i in 0..4 {
                assert!((canvas[i] - expected[i]).abs() <= 0.6, "{view:?} at {width}x{height}: canvas {canvas:?} is not the free rectangle {expected:?}");
            }
            for key in ["sidebar", "inspector-dock", "bottom-dock", "titlebar", "rail", "search", "view-switch", "checks"] {
                if let Some(rect) = rect_opt(&rt, key) {
                    assert!(!overlap(rect, canvas), "{view:?} at {width}: {key} {rect:?} lies over the canvas {canvas:?}");
                }
            }
            for key in ["status-grid", "status-fit", "status-view", "status-zoom", "board-tools-row", "sch-tools-row", "sym-tools-row", "gerber-tools-row", "viewer3d-tools-row"] {
                if let Some(rect) = rect_opt(&rt, key) {
                    let area = if key.starts_with("status-") && !matches!(view, View::Board | View::Schematic) {
                        rect_of(&rt, "rail")
                    } else {
                        canvas
                    };
                    assert!(inside(rect, area), "{view:?} at {width}: {key} {rect:?} leaves its parent {area:?}");
                }
            }
        }
    }
}

#[test]
fn placing_a_footprint_from_the_palette_keeps_the_search_centred_even_after_filtering() {
    for (width, height) in [(1440.0, 900.0), (960.0, 640.0)] {
        let mut rt = open_pic(width, height);
        rt.pointer_move(width * 0.6, height - 32.0);
        rt.update(move |s: &mut State, _| {
            s.ui.pointer_window = Some([width * 0.6, height - 32.0]);
            s.run(super::keymap::Action::PlaceFootprint);
        });
        rt.frame(1.0 / 60.0);
        let [x, y, w, h] = rect_of(&rt, "chooser");
        assert!((x + w / 2.0 - width / 2.0).abs() <= 0.5, "chooser at {x}, width {w}");
        assert!((y + h / 2.0 - height / 2.0).abs() <= 0.5, "chooser at {y}, height {h}");
        assert!(!on_screen(&rt, "tool-hint"));
        let field = rect_of(&rt, "chooser-filter");
        rt.update(|s: &mut State, _| {
            s.chooser.as_mut().unwrap().filter = rune::TextEdit::new("r_0603");
            super::chooser::search_again(s);
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rect_of(&rt, "chooser-filter"), field);
    }
}

#[test]
fn hovering_a_copper_layer_keeps_only_nondefault_opacities_visible() {
    let mut rt = open_pic(960.0, 640.0);
    let [x, y, w, h] = rect_of(&rt, "layer0");
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    rt.frame(0.2);
    let labels: Vec<_> = rt.elements().iter().filter(|e| e.rect[0] < x + w)
        .filter_map(|e| e.text.clone()).filter(|t| t.ends_with('%')).collect();
    assert_eq!(labels, ["30%", "30%"]);
}

#[test]
fn the_editor_switch_never_overlaps_the_title_or_the_right_cluster() {
    for width in [640.0, 700.0, 800.0, 960.0, 1100.0, 1280.0, 1440.0] {
        for name in ["pic_programmer", "a_very_long_project_name_for_the_second_revision_of_the_programmer_board"] {
            let mut rt = open_pic(width, 800.0);
            rt.update(move |s: &mut State, _| {
                s.doc.project = name.to_owned();
                if width == 640.0 && name == "pic_programmer" {
                    s.run_erc();
                    s.wait_for_check();
                }
            });
            for _ in 0..4 {
                rt.frame(1.0 / 60.0);
            }
            let bar = rect_of(&rt, "titlebar");
            let [title, switch, search, checks] = ["project-title", "view-switch", "search", "checks"].map(|key| rect_of(&rt, key));
            for rect in [title, switch, search, checks] {
                assert!(rect[0] >= bar[0] && rect[0] + rect[2] <= bar[0] + bar[2], "{width} {name}: {rect:?} leaves the bar {bar:?}");
            }
            assert!(title[0] + title[2] <= switch[0], "{width} {name}: the title {title:?} runs into the switch {switch:?}");
            if width >= 800.0 {
                let middle = (width >= 960.0).then(|| rect_of(&rt, "view-Schematic"));
                for [x, y, w, h] in std::iter::once(switch).chain(middle) {
                    assert!((x + w / 2.0 - width / 2.0).abs() <= 0.5, "{width} {name}: off centre at {x} + {w}/2");
                    assert!((y + h / 2.0 - bar[1] - bar[3] / 2.0).abs() <= 0.5);
                }
            }
            let split = rect_of(&rt, "view-split");
            assert!(switch[0] + switch[2] <= split[0] && split[0] + split[2] <= search[0], "{width} {name}: the switch {switch:?} runs into the search field {search:?}");
            assert!(search[0] + search[2] <= checks[0], "{width} {name}: the search field runs into Checks");
        }
    }
}

#[test]
fn the_dock_sizes_clamp_and_give_way_to_the_canvas() {
    let content = [true, true, true];
    let layout = Layout::defaults(0);
    let at = |layout: &Layout, w: f32, h: f32| resolve(layout, [w, h], space::STATUS_H, (None, None), content, false, MIN_CANVAS_W);
    assert_eq!(at(&layout, 1440.0, 900.0), Resolved { sidebar: 244.0, inspector: 272.0, dock: 0.0 });
    assert_eq!(at(&layout, 1280.0, 720.0), Resolved { sidebar: 244.0, inspector: 272.0, dock: 0.0 });
    assert_eq!(at(&layout, 2560.0, 900.0), Resolved { sidebar: 244.0, inspector: 272.0, dock: 0.0 });
    assert_eq!(at(&layout, 960.0, 640.0), Resolved { sidebar: 0.0, inspector: 240.0, dock: 0.0 }, "960 wide: the inspector caps at max(240, 960/4)=240, 960-244-240=476 is under 480, so the sidebar gives way");
    assert_eq!(at(&layout, 700.0, 900.0), Resolved { sidebar: 0.0, inspector: 0.0, dock: 0.0 }, "700 wide: the inspector gives way next");
    let mut open_bottom = layout;
    open_bottom.bottom = true;
    assert_eq!(at(&open_bottom, 1440.0, 640.0), Resolved { sidebar: 244.0, inspector: 272.0, dock: 248.0 });
    assert_eq!(at(&open_bottom, 900.0, 500.0), Resolved { sidebar: 0.0, inspector: 240.0, dock: 0.0 }, "500 high: 500-52-26-248=174 is under 240, so the bottom dock gives way; at 900 wide the inspector caps at 240");
    let mut clamped = layout;
    clamped.sidebar_w = 999.0;
    clamped.inspector_w = 999.0;
    assert_eq!(at(&clamped, 1440.0, 900.0), Resolved { sidebar: 360.0, inspector: 400.0, dock: 0.0 });
    clamped.sidebar_w = 10.0;
    clamped.inspector_w = 10.0;
    assert_eq!(at(&clamped, 1440.0, 900.0), Resolved { sidebar: 200.0, inspector: 240.0, dock: 0.0 });
    let mut tall_bottom = open_bottom;
    tall_bottom.bottom_h = 492.0;
    assert_eq!(at(&tall_bottom, 960.0, 600.0).dock, 282.0, "the expanded routing panel must leave 240 points of canvas");
    assert_eq!(at(&tall_bottom, 1440.0, 900.0).dock, 492.0, "restoring the window recovers the requested height");
    tall_bottom.bottom_h = 9999.0;
    let resolved = at(&tall_bottom, 1440.0, 900.0);
    assert!((resolved.dock - 493.2).abs() < 0.01, "the bottom dock clamps to 60% of the height left: {}", resolved.dock);
    let wanted = resolve(&layout, [1440.0, 900.0], space::STATUS_H, (Some(360.0), Some(520.0)), content, false, MIN_CANVAS_W);
    assert_eq!(wanted, Resolved { sidebar: 360.0, inspector: 520.0, dock: 0.0 });
    let wanted_narrow = resolve(&layout, [960.0, 900.0], space::STATUS_H, (None, Some(520.0)), content, false, MIN_CANVAS_W);
    assert_eq!(wanted_narrow, Resolved { sidebar: 0.0, inspector: 384.0, dock: 0.0 }, "want width clamps to 40% of the window");
    assert_eq!(resolve(&layout, [1440.0, 900.0], space::STATUS_H, (None, None), content, true, MIN_CANVAS_W), Resolved { sidebar: 0.0, inspector: 0.0, dock: 0.0 }, "focus closes every dock");
    assert_eq!(resolve(&layout, [1440.0, 900.0], space::STATUS_H, (None, None), [false, true, true], false, MIN_CANVAS_W).sidebar, 0.0, "an editor with no sidebar content collapses it");
    assert_eq!(at(&layout, 1000.0, 900.0), Resolved { sidebar: 244.0, inspector: 250.0, dock: 0.0 }, "1000 wide: the inspector caps at max(240, 1000/4)=250 and 1000-244-250=506 keeps the sidebar");
    let mut wide_stored = layout;
    wide_stored.inspector_w = 400.0;
    assert_eq!(at(&wide_stored, 1000.0, 900.0), Resolved { sidebar: 244.0, inspector: 250.0, dock: 0.0 }, "a stored 400 inspector caps at 250 at 1000 wide");
    assert_eq!(wide_stored.inspector_w, 400.0, "the cap does not change the stored width");
    assert_eq!(at(&wide_stored, 1100.0, 900.0), Resolved { sidebar: 0.0, inspector: 400.0, dock: 0.0 }, "at 1100 wide there is no cap: 1100-244-400=456 is under 480, so the sidebar gives way");
    let wanted_wide = resolve(&wide_stored, [1000.0, 900.0], space::STATUS_H, (None, Some(520.0)), content, false, MIN_CANVAS_W);
    assert_eq!(wanted_wide, Resolved { sidebar: 0.0, inspector: 400.0, dock: 0.0 }, "content that wants its own width is not capped: want 520 takes 40% of 1000");
}

#[test]
fn docks_section_round_trips() {
    for kind in 0..6 {
        let layout = Layout::defaults(kind);
        assert_eq!(Layout::from_value(&layout.to_value(), kind), layout, "kind {kind} round-trips");
    }
    let mut layout = Layout::defaults(0);
    layout.sidebar_w = 300.0;
    layout.bottom = true;
    layout.tab = BottomTab::Search;
    let stored = json!({ "sidebar_w": 300.0, "tab": "search", "bottom": true, "unknown-key": 42 });
    assert_eq!(Layout::from_value(&stored, 0), layout, "unknown keys are ignored");
}

#[test]
fn saved_checks_move_to_the_right_only_when_the_old_tab_was_visible() {
    let old = |tab, bottom| json!({ "bottom": bottom, "tab": tab, "inspector": false, "sidebar_w": 278, "bottom_h": 252 });
    for kind in [0, 1] {
        let open = Layout::from_value(&old("checks", true), kind);
        assert!(open.checks && !open.bottom && !open.inspector);
        assert_eq!((open.sidebar_w, open.bottom_h, open.checks_w), (278.0, 252.0, 320.0));
        assert_eq!(Layout::from_value(&open.to_value(), kind), open);
        assert!(!Layout::from_value(&old("checks", false), kind).checks);
        let search = Layout::from_value(&old("search", true), kind);
        assert!(search.bottom && !search.checks && search.tab == BottomTab::Search);
        let unknown = Layout::from_value(&old("unknown", true), kind);
        assert!(!unknown.bottom && !unknown.checks);
    }
}

#[test]
fn checks_reveals_an_entire_fitted_board_that_still_fits_and_closing_restores_the_camera() {
    let mut rt = open_pic(1440.0, 640.0);
    rt.update(|s: &mut State, _| {
        s.ui.window_size = [1440.0, 640.0];
        s.canvases[BOARD].set_viewport([1196.0, 588.0]);
        s.fit(View::Board, false);
        let start = s.canvases[BOARD].center;
        let zoom = s.canvases[BOARD].points_per_nm;
        let (lo, hi) = s.pcb.as_ref().unwrap().zoom_to_fit_extent();
        assert!(842.0 + (f64::from(hi.x) - start[0]) * zoom > 1120.0);
        super::dock::open_checks(s, Via::Pointer);
        let center = s.canvases[BOARD].center;
        assert_eq!(s.canvases[BOARD].points_per_nm, zoom);
        assert!(682.0 + (f64::from(lo.x) - center[0]) * zoom >= 244.0);
        assert!((682.0 + (f64::from(hi.x) - center[0]) * zoom - 1108.0).abs() < 0.01);
        super::dock::toggle_checks(s);
        for (a, b) in s.canvases[BOARD].center.into_iter().zip(start) {
            assert!((a - b).abs() * zoom < 0.01);
        }
    });
}

#[test]
fn a_split_paused_by_checks_keeps_the_focused_design_in_view() {
    let mut rt = open_pic(960.0, 640.0);
    rt.update(|s: &mut State, _| {
        s.ui.window_size = [960.0, 640.0];
        super::workspace::split::toggle(s);
        assert!(super::workspace::split::showing_both(s));
        let camera = |s: &State| (s.canvases[BOARD].center, s.canvases[BOARD].points_per_nm);
        let before = camera(s);
        super::dock::open_checks(s, Via::Pointer);
        assert!(!super::workspace::split::showing_both(s));
        assert_eq!(camera(s), before);
        super::dock::toggle_checks(s);
        assert!(super::workspace::split::showing_both(s));
        assert_eq!(camera(s), before);
    });
}

#[test]
fn panel_changes_hold_the_same_world_point_at_the_same_window_pixel() {
    for (width, expected_left) in [(1440.0, 244.0), (960.0, 0.0)] {
        for mirrored in [false, true] {
            let mut rt = open_pic(width, 900.0);
            rt.update(|s: &mut State, _| {
                s.ui.window_size = [width, 900.0];
                s.ui.pointer_window = Some([550.0, 370.0]);
                let at = |s: &State| {
                    let [x, y, ..] = Frame::of(s, s.ui.window_size).free();
                    s.canvases[BOARD].world_at([550.0 - f64::from(x), 370.0 - f64::from(y)])
                };
                let [_, _, w, h] = Frame::of(s, s.ui.window_size).free();
                s.canvases[BOARD].set_viewport([f64::from(w), f64::from(h)]);
                s.canvases[BOARD].scene.mirror = mirrored;
                for fitted in [true, false] {
                    s.canvases[BOARD].fitted = fitted;
                    let zoom = s.canvases[BOARD].points_per_nm;
                    let before = at(s);
                    let unchanged = |s: &State| {
                        assert_eq!(s.canvases[BOARD].points_per_nm, zoom);
                        assert!(!s.canvases[BOARD].flying());
                        for (a, b) in at(s).into_iter().zip(before) {
                            assert!((a - b).abs() * zoom < 0.01, "the board drifted at {width}, fitted={fitted}, mirrored={mirrored}");
                        }
                    };
                    super::dock::open_checks(s, Via::Pointer);
                    let frame = Frame::of(s, s.ui.window_size);
                    assert_eq!((frame.sidebar, frame.inspector, frame.dock), (expected_left, 320.0, 0.0));
                    unchanged(s);
                    super::dock::toggle_checks(s);
                    assert_eq!(Frame::of(s, s.ui.window_size).sidebar, 244.0);
                    unchanged(s);
                    for side in [Side::Bottom, Side::Left] {
                        super::dock::toggle(s, side, Via::Key);
                        unchanged(s);
                        super::dock::toggle(s, side, Via::Pointer);
                        unchanged(s);
                    }
                }
            });
        }
    }
}

#[test]
fn the_docks_never_cut_a_panel() {
    let mut rt = open_pic(WIDTH, 900.0);
    rt.update(|s: &mut State, _| {
        inspector::scene(s, "footprint", false);
    });
    frames(&mut rt, 90);
    let dock = rect_of(&rt, "sidebar");
    assert_eq!([dock[0], dock[2]], [0.0, 244.0]);
    let card = rect_of(&rt, "inspector");
    assert!(inside(card, dock), "the inspector card {card:?} leaves its dock {dock:?}");
    let list = rect_of(&rt, "inspector-list");
    assert!(inside(list, card), "the list {list:?} leaves its card {card:?}");
    let visible_rows = rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("prop-")) && inside(e.rect, list)).count();
    assert!(visible_rows >= 4, "the inspector keeps its first four rows: {visible_rows} show");
    for e in rt.elements() {
        let [x, y, w, h] = e.rect;
        let within = x >= card[0] - 0.5 && x + w <= card[0] + card[2] + 0.5 && y >= card[1] - 0.5 && y + h <= card[1] + card[3] + 0.5;
        let shown = e.visible[3];
        if within && h <= space::ROW_H * 2.0 && shown > 0.5 && shown < h - 0.5 && !e.virtual_extent {
            panic!("{} at {y} is cut: {shown} of {h} points show", e.key.as_deref().or(e.text.as_deref()).unwrap_or(e.role));
        }
    }
}

#[test]
fn checks_claim_the_right_edge_only_when_requested() {
    let mut rt = open_pic(1280.0, 720.0);
    assert!(rect_opt(&rt, "inspector-dock").is_none());
    rt.update(|s: &mut State, _| s.run(super::Action::ToggleChecks));
    frames(&mut rt, 3);
    let dock = rect_of(&rt, "inspector-dock");
    assert!((dock[3] - 668.0).abs() <= 0.6, "at 1280x720 with no toast the right dock is 668 high (720-52): {dock:?}");
    assert!((dock[1] - 52.0).abs() <= 0.6, "it starts below the bar: {dock:?}");
    assert_eq!(dock[0] + dock[2], 1280.0);
    assert!(!overlap(dock, rect_of(&rt, "canvas")));
}

#[test]
fn a_panel_never_exceeds_its_dock() {
    let mut rt = open_pic(WIDTH, 900.0);
    rt.update(|s: &mut State, _| s.set_view(View::Board));
    frames(&mut rt, 3);
    assert!(inside(rect_of(&rt, "layers"), rect_of(&rt, "sidebar")), "the layers panel stays in the sidebar");
    rt.update(|s: &mut State, _| {
        s.set_view(View::Schematic);
        net_navigator::toggle(s);
    });
    frames(&mut rt, 10);
    assert!(inside(rect_of(&rt, "net-navigator"), rect_of(&rt, "sidebar")), "the net navigator stays in the sidebar");
    rt.update(|s: &mut State, _| {
        s.set_view(View::Board);
        search_pane::scene(s, View::Board, 0);
    });
    frames(&mut rt, 10);
    let pane = rect_of(&rt, "search-pane");
    assert!(inside(pane, rect_of(&rt, "bottom-dock")), "the search pane {pane:?} stays in the bottom dock");
    assert!(!overlap(pane, rect_of(&rt, "canvas")), "the search pane does not lie over the canvas");
    rt.update(|s: &mut State, _| {
        s.search_pane = None;
        net_inspector::scene(s, false);
    });
    frames(&mut rt, 10);
    let inspector = rect_of(&rt, "net-inspector");
    assert!(inside(inspector, rect_of(&rt, "bottom-dock")), "the net inspector {inspector:?} stays in the bottom dock");
    assert!(!overlap(inspector, rect_of(&rt, "canvas")), "the net inspector does not lie over the canvas");
    let mut narrow = open_pic(960.0, 640.0);
    narrow.update(|s: &mut State, _| {
        s.set_view(View::Schematic);
        net_navigator::toggle(s);
        search_pane::scene(s, View::Schematic, 0);
    });
    frames(&mut narrow, 10);
    let canvas = rect_of(&narrow, "canvas");
    for key in ["search-pane", "net-navigator", "net-inspector"] {
        if let Some(rect) = rect_opt(&narrow, key) {
            assert!(rect[0] >= -0.6 && rect[1] >= -0.6 && rect[0] + rect[2] <= 960.6 && rect[1] + rect[3] <= 640.6, "{key} {rect:?} leaves the window");
            assert!(!overlap(rect, canvas), "{key} {rect:?} lies over the canvas {canvas:?}");
        }
    }
    assert!(rect_opt(&narrow, "search-pane").is_some(), "the search pane shows at 960x640");
}

fn scene_of(name: &str) -> fn(&mut State) {
    super::SCENES.iter().find(|(held, _)| *held == name).expect("the scene exists").1
}

#[test]
fn the_checks_list_stays_while_an_item_is_selected() {
    for (width, height) in [(1440.0, 900.0), (1280.0, 720.0), (960.0, 640.0)] {
        let mut rt = open_pic(width, height);
        let scene = scene_of("checks-drc-selected");
        rt.update(move |s: &mut State, _| scene(s));
        frames(&mut rt, 10);
        let dock = rect_of(&rt, "inspector-dock");
        let header = rect_of(&rt, "checks-header");
        assert!(inside(header, dock), "{width}x{height}: the checks header {header:?} leaves the dock {dock:?}");
        let list = rect_of(&rt, "checks-list");
        assert!(list[3] >= 3.0 * space::ROW_H - 0.6, "{width}x{height}: the checks list {list:?} is shorter than 3 rows");
        let visible = rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("violation")) && inside(e.rect, list)).count();
        assert!(visible >= 3, "{width}x{height}: only {visible} marker rows show while a footprint is selected");
        let mut picked = false;
        rt.update(|s: &mut State, _| picked = s.doc.selection.is_some());
        assert!(picked, "{width}x{height}: the footprint stays selected on the canvas");
    }
}

#[test]
fn the_list_moves_with_the_arrow_keys() {
    let mut rt = open_pic(WIDTH, 900.0);
    let scene = scene_of("checks-drc-selected");
    rt.update(move |s: &mut State, _| scene(s));
    frames(&mut rt, 10);
    let mut rows_before: Vec<super::checks::Row> = Vec::new();
    let mut markers: Vec<u32> = Vec::new();
    rt.update(|s: &mut State, _| {
        rows_before = s.checks.rows.clone();
        markers = s.checks.rows.iter().filter_map(|row| match row { super::checks::Row::Marker(id) => Some(*id), _ => None }).collect();
    });
    assert!(markers.len() >= 2, "the DRC list has at least two markers: {}", markers.len());
    let mut first_footprint = None;
    rt.update(|s: &mut State, _| {
        first_footprint = s.engine.as_ref().and_then(|engine| engine.design().pcb().footprints.first().map(|fp| fp.uuid));
        if let Some(id) = first_footprint {
            s.set_selection(std::iter::once(id).collect());
        }
    });
    frames(&mut rt, 6);
    let mut rows_after: Vec<super::checks::Row> = Vec::new();
    rt.update(|s: &mut State, _| rows_after = s.checks.rows.clone());
    assert_eq!(rows_after, rows_before, "selecting a footprint on the canvas does not rebuild the checks list");
    let press = |rt: &mut rune::Runtime<State>, key: rune::Key| {
        rt.key(rune::KeyEvent { key, mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
    };
    let reached = (0..200).any(|_| {
        press(&mut rt, rune::Key::Tab);
        rt.elements().iter().any(|e| e.key.as_deref() == Some("checks-list") && e.focused)
    });
    assert!(reached, "Tab reaches the checks list");
    press(&mut rt, rune::Key::Down);
    frames(&mut rt, 3);
    rt.update(|s: &mut State, _| assert_eq!(s.ui.selected_violation, Some(markers[0]), "Down starts at the first finding"));
    let second = markers[1];
    press(&mut rt, rune::Key::Down);
    frames(&mut rt, 3);
    let mut seen = (0u32, 0usize);
    rt.update(|s: &mut State, _| seen = (s.ui.selected_violation.unwrap_or(0), s.selected.len()));
    assert_eq!(seen.0, second, "Down selects the next marker");
    assert!(seen.1 > 0, "Down selects the marker items on the canvas");
    press(&mut rt, rune::Key::Enter);
    frames(&mut rt, 3);
    let focused_canvas = rt.elements().iter().any(|e| e.focused && e.key.as_deref().is_some_and(|k| k.starts_with("canvas")));
    assert!(focused_canvas, "Enter returns the focus to the canvas");
}

#[test]
fn the_checks_controls_stay_in_the_panel_at_every_supported_width() {
    for dock_w in [280.0, 320.0, 400.0] {
        let mut rt = open_pic(1280.0, 720.0);
        let scene = scene_of("checks-drc-selected");
        rt.update(move |s: &mut State, _| {
            scene(s);
            super::dock::layout_mut(s).checks_w = dock_w;
        });
        frames(&mut rt, 10);
        let panel = rect_of(&rt, "checks-panel");
        assert!((panel[2] - dock_w).abs() < 1.1, "{panel:?} should have width {dock_w}");
        for key in ["checks-checker", "checks-show-errors", "checks-show-warnings", "checks-stamp", "checks-previous", "checks-next", "checks-run", "checks-more"] {
            let rect = rect_of(&rt, key);
            assert!(inside(rect, panel), "dock {dock_w}: {key} {rect:?} leaves the checks panel {panel:?}");
        }
        assert!(!overlap(rect_of(&rt, "checks-list"), rect_of(&rt, "checks-run-bar")));
    }
}

#[test]
fn the_find_bar_and_the_autoplace_panel_do_not_intersect() {
    let mut rt = open_pic(WIDTH, 900.0);
    rt.update(|s: &mut State, _| {
        s.set_view(View::Board);
        super::find_bar::open(s);
        super::autoplace::progress_scene(s);
    });
    frames(&mut rt, 3);
    let find = rect_of(&rt, "find-bar");
    let autoplace = rect_of(&rt, "autoplace-progress");
    assert!(!overlap(find, autoplace), "the find bar {find:?} and the autoplace panel {autoplace:?} share one anchor row");
}


#[test]
fn a_zoom_warp_without_a_window_pointer_lands_in_the_middle_of_the_canvas_beside_the_sidebar() {
    let mut rt = open_pic(1280.0, 720.0);
    frames(&mut rt, 3);
    let mut warped = None;
    rt.update(|s: &mut State, _| {
        s.canvases[BOARD].set_viewport([764.0, 642.0]);
        s.ui.common.input_center_on_zoom = true;
        s.ui.pointer = Some([200.0, 150.0]);
        s.ui.pointer_window = None;
        s.run(super::keymap::Action::ZoomIn);
        warped = s.pointer_warp;
    });
    assert_eq!(warped, Some([626.0, 373.0]), "244 sidebar and half of the 764 wide canvas; 52 bar and half of the 642 high one");
}

fn open_split_schematic(width: f32, height: f32) -> rune::Runtime<State> {
    let mut rt = open_pic(width, height);
    rt.update(|s: &mut State, _| {
        s.reduced_motion.set(true);
        s.ui.window_size = [width, height];
        s.set_view(View::Schematic);
        super::workspace::split::toggle(s);
    });
    frames(&mut rt, 3);
    rt
}

#[test]
fn the_strip_centres_on_the_focused_half_and_never_crosses_the_divider() {
    let rt = open_split_schematic(WIDTH, 900.0);
    let half = rect_of(&rt, "pane-schematic");
    assert!(half.iter().zip([244.0, 52.0, 594.0, 848.0]).all(|(got, want)| (got - want).abs() <= 0.6), "the schematic half at 1440x900 with only the navigator open is [244, 52, 594, 848]: {half:?}");
    let strip = rect_of(&rt, "sch-tools");
    assert!(inside(strip, half), "the strip {strip:?} leaves the focused half {half:?}");
    let (strip_centre, half_centre) = (strip[0] + strip[2] / 2.0, half[0] + half[2] / 2.0);
    assert!((strip_centre - half_centre).abs() <= 1.0, "the strip centres at {strip_centre} and the half at {half_centre}");
    let board = rect_of(&rt, "pane-board");
    assert!(strip[0] + strip[2] <= board[0] + 0.6, "the strip {strip:?} crosses the divider into the board half {board:?}");
}

#[test]
fn the_docks_keep_their_size_when_the_focus_moves() {
    let mut rt = open_pic(WIDTH, 900.0);
    rt.update(|s: &mut State, _| {
        s.reduced_motion.set(true);
        let board = super::dock::kind_of(View::Board);
        s.ui.docks[board].sidebar_w = 300.0;
        s.ui.docks[board].checks = true;
        s.ui.docks[board].checks_w = 280.0;
        s.ui.docks[board].bottom = true;
        s.ui.docks[board].bottom_h = 200.0;
        let schematic = super::dock::kind_of(View::Schematic);
        s.ui.docks[schematic].sidebar_w = 220.0;
        s.ui.docks[schematic].inspector_w = 360.0;
        s.ui.docks[schematic].bottom = true;
        s.ui.docks[schematic].bottom_h = 300.0;
        s.set_view(View::Board);
        super::workspace::split::toggle(s);
    });
    frames(&mut rt, 3);
    let before: Vec<[f32; 4]> = ["sidebar", "inspector-dock", "bottom-dock"].iter().map(|key| rect_of(&rt, key)).collect();
    assert_eq!(before[0][2], 300.0, "the split opens with the focused board editor's sidebar width: {before:?}");
    assert!(rect_opt(&rt, "board-tools-row").is_some(), "the board strip shows while the board half is focused");
    rt.update(|s: &mut State, _| s.set_view(View::Schematic));
    frames(&mut rt, 3);
    let after: Vec<[f32; 4]> = ["sidebar", "inspector-dock", "bottom-dock"].iter().map(|key| rect_of(&rt, key)).collect();
    assert_eq!(after, before, "moving the focus changes only the dock content, never a dock rectangle");
    assert!(rect_opt(&rt, "sch-tools-row").is_some(), "the schematic strip shows while the schematic half is focused");
}

#[test]
fn the_bottom_dock_keeps_the_stored_tab_while_the_focus_is_elsewhere() {
    let mut rt = open_pic(WIDTH, 900.0);
    let mut stored = super::dock::BottomTab::Search;
    rt.update(|s: &mut State, _| {
        s.reduced_motion.set(true);
        let board = super::dock::kind_of(View::Board);
        s.ui.docks[board].tab = super::dock::BottomTab::Autoroute;
        s.ui.docks[board].bottom = true;
        s.set_view(View::Board);
        super::workspace::split::toggle(s);
    });
    frames(&mut rt, 3);
    assert!(rect_opt(&rt, "bottom-tab-autoroute").is_some(), "the board half shows its stored Autoroute tab");
    rt.update(|s: &mut State, _| s.set_view(View::Schematic));
    frames(&mut rt, 3);
    rt.update(|s: &mut State, _| stored = s.workspace.split_dock.unwrap().tab);
    assert!(rect_opt(&rt, "bottom-tab-search").is_some() && rect_opt(&rt, "bottom-tab-autoroute").is_none(), "the schematic half offers Search first, not the stored Autoroute tab");
    assert_eq!(stored, super::dock::BottomTab::Autoroute, "showing the fallback tab does not rewrite the stored tab");
    rt.update(|s: &mut State, _| s.set_view(View::Board));
    frames(&mut rt, 3);
    assert!(rect_opt(&rt, "bottom-tab-autoroute").is_some(), "the board half shows Autoroute again when the focus returns");
    rt.update(|s: &mut State, _| stored = s.workspace.split_dock.unwrap().tab);
    assert_eq!(stored, super::dock::BottomTab::Autoroute);
}

#[test]
fn a_narrow_window_pauses_the_split_after_the_docks_give_way() {
    for (width, sidebar_w, active) in [(1100.0, 244.0, true), (960.0, 244.0, true), (900.0, 244.0, true), (700.0, 0.0, true), (640.0, 0.0, false)] {
        let mut rt = open_split_schematic(width, 900.0);
        frames(&mut rt, 2);
        let shown = rect_opt(&rt, "sidebar").map_or(0.0, |rect| rect[2]);
        let mut seen = (false, true);
        rt.update(|s: &mut State, _| seen = (s.split.on, super::workspace::split::active(s)));
        assert_eq!(shown, sidebar_w, "navigator width at {width}");
        assert!(rect_opt(&rt, "inspector-dock").is_none());
        assert_eq!(seen, (true, active), "{width} wide: the split stays on and is active={active}");
    }
}

#[test]
fn the_editor_switch_marks_both_halves() {
    let rt = open_split_schematic(WIDTH, 900.0);
    let schematic = rect_of(&rt, "view-Schematic");
    let board = rect_of(&rt, "view-Board");
    let indicator = rect_of(&rt, "view-indicator");
    assert!((indicator[0] + indicator[2] / 2.0 - (schematic[0] + schematic[2] / 2.0)).abs() <= 2.0, "the fill sits on the focused schematic segment {schematic:?}: {indicator:?}");
    let dot = rect_opt(&rt, "view-Board-dot").expect("the other half carries a dot");
    assert!(inside(dot, board), "the dot {dot:?} sits under the board segment {board:?}");
    assert!(rect_opt(&rt, "view-Schematic-dot").is_none(), "the focused segment carries no dot");
    let label = |key: &str| rt.elements().iter().find(|element| element.key.as_deref() == Some(key)).and_then(|element| element.label.clone());
    assert_eq!(label("view-Board").as_deref(), Some("Board, other half"));
    assert_eq!(label("view-Schematic").as_deref(), Some("Schematic"));
}

#[test]
fn the_split_control_toggles_and_its_menu_lists_the_available_partners() {
    let mut rt = open_pic(WIDTH, 900.0);
    rt.update(|s: &mut State, _| {
        s.reduced_motion.set(true);
        s.set_view(View::Board);
        super::workspace::split::toggle(s);
    });
    frames(&mut rt, 3);
    let toggle = rect_of(&rt, "view-split-toggle");
    assert!((toggle[3] - 28.0).abs() <= 0.6, "the split control is 28 high: {toggle:?}");
    let press = |rt: &mut rune::Runtime<State>, rect: [f32; 4]| {
        rt.pointer_move(rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        rt.pointer_down(rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        rt.pointer_up(rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
    };
    press(&mut rt, toggle);
    let mut on = true;
    rt.update(|s: &mut State, _| on = s.split.on);
    assert!(!on, "a press on the split control closes the split");
    frames(&mut rt, 12);
    let [x, y, w, h] = rect_of(&rt, "view-split-toggle");
    rt.secondary_down(x + w / 2.0, y + h / 2.0);
    rt.secondary_up(x + w / 2.0, y + h / 2.0);
    frames(&mut rt, 2);
    let mut rows: Vec<(String, Option<bool>)> = Vec::new();
    rt.update(|s: &mut State, _| {
        if let Some(menu) = &s.palette.menu {
            rows = menu.rows.iter().map(|row| match row {
                super::palette::menu::Row::Item { label, checked, .. } => (label.clone(), *checked),
                super::palette::menu::Row::Separator => ("<sep>".to_owned(), None),
                _ => ("<other>".to_owned(), None),
            }).collect();
        }
    });
    assert_eq!(rows, [
        ("Split with Schematic".to_owned(), Some(false)),
        ("Split with 3D Viewer".to_owned(), Some(false)),
    ], "with no split open the menu lists the available partners and no swap or close row");
}
fn on_screen(rt: &rune::Runtime<State>, key: &str) -> bool {
    rt.elements().iter().any(|element| element.key.as_deref() == Some(key))
}

#[test]
fn the_tool_hint_is_not_drawn_under_an_open_context_menu() {
    let (mut rt, _) = super::right_drag_tests::board();
    rt.update(|s: &mut State, _| super::tools::draw_scene(s, "polygon", "started"));
    rt.frame(1.0 / 60.0);
    assert!(on_screen(&rt, "tool-hint"), "the running tool shows its hint");
    rt.update(|s: &mut State, _| super::palette::menu::open(s, [720.0, 420.0]));
    rt.frame(1.0 / 60.0);
    rt.update(|s: &mut State, _| assert!(s.palette.menu.is_some(), "the context menu is open"));
    assert!(!on_screen(&rt, "tool-hint"), "the hint would show from behind the menu with its first words hidden");
}

#[test]
fn a_history_of_one_step_has_no_timeline() {
    let (mut rt, _) = super::right_drag_tests::board();
    let delete = |s: &mut State| {
        let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid.to_string();
        s.engine_call(falcon_engine::core::Call { command: "item.delete".into(), args: json!({ "ids": [id] }) });
    };
    rt.update(move |s: &mut State, _| {
        delete(s);
        s.ui.feedback.history_open = true;
    });
    rt.frame(1.0 / 60.0);
    assert!(on_screen(&rt, "history-popover"));
    assert!(!on_screen(&rt, "history-track"), "one dot and the marker read as an unlabelled field");
    rt.update(move |s: &mut State, _| delete(s));
    rt.frame(1.0 / 60.0);
    assert!(on_screen(&rt, "history-track"), "two steps have a timeline to drag through");
}

#[test]
fn a_project_plugin_keeps_show_files_and_trust_inside_the_panel() {
    for (w, h) in [(WIDTH, 900.0), (960.0, 640.0)] {
        let mut rt = open_pic(w, h);
        rt.update(|s, _| scene_of("plugin-consent-js")(s));
        frames(&mut rt, 30);
        let panel = rect_of(&rt, "plugin");
        let show = rect_of(&rt, "plugin-show-files");
        let trust = rect_of(&rt, "plugin-trust");
        assert!(inside(show, panel) && inside(trust, panel), "show {show:?}, trust {trust:?}, panel {panel:?}");
        assert!(show[2] > 0.0 && trust[2] > 0.0 && show[0] + show[2] <= trust[0]);
    }
}

#[test]
fn clearance_resolution_opens_with_its_answer_and_close_button_in_view() {
    for (w, h) in [(WIDTH, 900.0), (960.0, 640.0)] {
        let mut rt = open_pic(w, h);
        rt.update(|s, _| scene_of("checks-inspect-clearance")(s));
        frames(&mut rt, 30);
        let pane = rect_of(&rt, "checks-report-scroll");
        let close = rect_of(&rt, "checks-inspection-close");
        let answer = rect_of(&rt, "checks-inspection-answer");
        assert!(inside(close, pane) && inside(answer, pane), "close {close:?}, answer {answer:?}, pane {pane:?}");
    }
}
