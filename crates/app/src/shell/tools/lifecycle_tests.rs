use std::collections::HashSet;
use std::path::Path;

use falcon_engine::core::Call;
use falcon_engine::geom::V2;
use falcon_engine::kiid::Kiid;
use falcon_engine::pcb::footprint::Footprint;
use falcon_engine::pcb::track::BoardTrack;
use falcon_engine::sch::screen::SchItem;
use rune::{Drag, Key, KeyEvent, Mods, Phase, Runtime, Tx};
use serde_json::json;

use super::super::keymap::Action;
use super::super::layout_tests::rect_of;
use super::super::palette::form::sheet_of;
use super::super::right_drag_tests::board as running_board;
use super::super::{BOARD, State, View, open, select_footprints};
use super::{Active, edit, route};

fn board() -> State {
    let path = Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    s
}

fn footprints(s: &State) -> Vec<Footprint> {
    s.engine.as_ref().unwrap().design().pcb().footprints.iter().map(|footprint| Footprint::clone(footprint)).collect()
}

fn named(s: &State, reference: &str) -> Footprint {
    footprints(s).into_iter().find(|footprint| footprint.reference() == reference).unwrap()
}

fn tracks(s: &State) -> Vec<(Kiid, V2, V2)> {
    s.engine.as_ref().unwrap().design().pcb().tracks.iter().filter_map(|t| if let BoardTrack::Track(t) = t { Some((t.uuid, t.start, t.end)) } else { None }).collect()
}

fn long_track(s: &State) -> (Kiid, V2, V2) {
    let id = route::first_long_track(s).expect("the board has a long horizontal track");
    tracks(s).into_iter().find(|(uuid, ..)| *uuid == id).unwrap()
}

fn drawn(s: &State, handles: &[falcon_render::Handle]) -> Vec<(V2, V2)> {
    handles.iter().filter_map(|&h| s.canvases[BOARD].scene.bounds(h)).collect()
}

fn revision(s: &State) -> Option<u64> {
    super::revision(s)
}

fn moving_u1(s: &mut State) -> (Vec<falcon_render::Handle>, Vec<(V2, V2)>) {
    select_footprints(s, &["U1"]);
    let u1 = named(s, "U1");
    s.ui.pointer = Some(super::screen(s, u1.pos));
    let handles = super::editor(s).moving(s).handles;
    let before = drawn(s, &handles);
    super::start_move(s);
    let to = super::screen(s, u1.pos + V2::new(10_000_000, 0));
    edit::moved(s, to, Mods::default());
    assert_ne!(drawn(s, &handles), before, "the footprint follows the pointer");
    (handles, before)
}

fn window_point(rt: &mut Runtime<State>, at: V2) -> (f32, f32) {
    let rect = rect_of(rt, &format!("canvas{BOARD}"));
    rt.update(|s: &mut State, _| {
        s.canvases[BOARD].set_viewport([f64::from(rect[2]), f64::from(rect[3])]);
        s.canvases[BOARD].center = [f64::from(at.x), f64::from(at.y)];
    });
    rt.frame(1.0 / 60.0);
    let mut local = [0.0; 2];
    rt.update(|s: &mut State, _| local = super::screen(s, at));
    (rect[0] + local[0], rect[1] + local[1])
}

fn drag_by(rt: &mut Runtime<State>, from: (f32, f32), by: (f32, f32)) {
    rt.pointer_move(from.0, from.1);
    rt.pointer_down(from.0, from.1);
    rt.frame(1.0 / 60.0);
    for step in 1..=4 {
        let share = step as f32 / 4.0;
        rt.pointer_move(from.0 + by.0 * share, from.1 + by.1 * share);
        rt.frame(1.0 / 60.0);
    }
}

fn escape(rt: &mut Runtime<State>) {
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
}

#[test]
fn esc_during_a_held_move_drag_puts_the_items_back() {
    let (mut rt, _) = running_board();
    let (mut at, mut handles, mut before, mut start) = (V2::ZERO, Vec::new(), Vec::new(), None);
    rt.update(|s: &mut State, _| {
        select_footprints(s, &["U1"]);
        at = named(s, "U1").pos;
        handles = super::editor(s).moving(s).handles;
        before = drawn(s, &handles);
        start = revision(s);
    });
    let from = window_point(&mut rt, at);
    drag_by(&mut rt, from, (60.0, 40.0));
    rt.update(|s: &mut State, _| assert!(matches!(s.tools.active, Some(Active::Move(_))), "the drag started a move"));
    escape(&mut rt);
    rt.pointer_up(from.0 + 60.0, from.1 + 40.0);
    rt.frame(1.0 / 60.0);
    rt.pointer_down(from.0 + 60.0, from.1 + 40.0);
    rt.pointer_up(from.0 + 60.0, from.1 + 40.0);
    rt.frame(1.0 / 60.0);
    rt.update(|s: &mut State, _| {
        assert!(s.tools.active.is_none(), "Esc ends the move");
        assert_eq!(drawn(s, &handles), before, "the footprint is back where it was");
        assert_eq!(revision(s), start, "nothing was committed");
    });
}

#[test]
fn esc_during_a_held_route_drag_restores_the_track() {
    let (mut rt, _) = running_board();
    let (mut middle, mut before) = (V2::ZERO, Vec::new());
    rt.update(|s: &mut State, _| {
        s.ui.pcbnew.editing_track_drag_action = 1;
        let (id, a, b) = long_track(s);
        middle = V2::new((a.x + b.x) / 2, a.y);
        s.set_selection(HashSet::from([id]));
        before = tracks(s);
    });
    let from = window_point(&mut rt, middle);
    drag_by(&mut rt, from, (0.0, 40.0));
    rt.update(|s: &mut State, _| assert!(matches!(&s.tools.active, Some(Active::Route(r)) if r.dragging()), "the drag started a router drag"));
    escape(&mut rt);
    rt.pointer_up(from.0, from.1 + 40.0);
    rt.frame(1.0 / 60.0);
    rt.update(|s: &mut State, _| {
        assert!(s.tools.active.is_none(), "Esc ends the drag");
        assert_eq!(tracks(s), before, "the track is where it was");
    });
}

#[test]
fn a_cancelled_up_does_not_cancel_a_move_started_by_the_m_key() {
    let (mut rt, centre) = running_board();
    let mut at = V2::ZERO;
    rt.update(|s: &mut State, _| {
        select_footprints(s, &["U1"]);
        at = named(s, "U1").pos;
    });
    let from = window_point(&mut rt, at);
    rt.pointer_move(from.0, from.1);
    rt.pointer_down(centre.0, centre.1);
    rt.frame(1.0 / 60.0);
    rt.update(|s: &mut State, _| {
        s.run(Action::Move);
        assert!(matches!(s.tools.active, Some(Active::Move(_))), "the M key started the move");
    });
    escape(&mut rt);
    rt.update(|s: &mut State, _| assert!(matches!(s.tools.active, Some(Active::Move(_))), "the release of an older press leaves the move alone"));
}

#[test]
fn starting_measure_while_moving_restores_the_moved_items() {
    let mut s = board();
    let start = revision(&s);
    let (handles, before) = moving_u1(&mut s);
    super::start_measure(&mut s);
    assert!(matches!(s.tools.active, Some(Active::Measure(_))));
    assert_eq!(drawn(&s, &handles), before, "the footprint is back");
    assert_eq!(revision(&s), start);
}

#[test]
fn starting_measure_while_placing_a_footprint_takes_the_copy_back() {
    let mut s = board();
    let count = footprints(&s).len();
    let at = named(&s, "U1").pos;
    assert!(edit::start_placing(&mut s, "Resistor_SMD:R_0603_1608Metric".into(), at));
    assert_eq!(footprints(&s).len(), count + 1, "the copy follows the pointer");
    super::start_measure(&mut s);
    assert!(matches!(s.tools.active, Some(Active::Measure(_))));
    assert_eq!(footprints(&s).len(), count, "the copy is gone");
}

#[test]
fn pressing_the_route_key_while_moving_switches_to_route() {
    let mut s = board();
    let (handles, before) = moving_u1(&mut s);
    s.run(Action::RouteSingleTrack);
    assert!(matches!(s.tools.active, Some(Active::Route(_))), "the route tool runs");
    assert_eq!(drawn(&s, &handles), before, "the moved footprint is back");
}

#[test]
fn switching_view_ends_local_ratsnest_and_restores_the_global_one() {
    let mut s = board();
    let routed: Vec<String> = tracks(&s).into_iter().map(|(uuid, ..)| uuid.to_string()).collect();
    s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": routed }) }).unwrap();
    s.finish_board_rebuild();
    while s.connecting.is_some() {
        s.take_connected();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let ratsnest = |s: &State| s.pcb.as_ref().unwrap().ratsnest_drawn(&s.canvases[BOARD].scene);
    let global = ratsnest(&s);
    super::start_local_ratsnest(&mut s);
    s.local_ratsnest_click(&[named(&s, "U1").uuid]);
    assert_ne!(ratsnest(&s), global, "the click changes the ratsnest");
    s.set_view(View::Schematic);
    assert_eq!(ratsnest(&s), global);
}

#[test]
fn the_via_net_card_does_not_eat_keys_in_the_schematic() {
    let mut s = board();
    let enter = KeyEvent { key: Key::Enter, mods: Mods::default() };
    super::via_net_card::scene(&mut s);
    assert!(s.tools.via_nets.is_some());
    s.set_view(View::Schematic);
    assert!(s.tools.via_nets.is_none(), "the card closes with its tool");
    s.set_view(View::Board);
    super::via_net_card::scene(&mut s);
    s.ui.view = View::Schematic;
    assert!(!super::via_net_card::on_key(&mut s, &enter, &mut Tx::default()), "the card leaves the keys of another view alone");
}

#[test]
fn undo_while_routing_removes_the_last_segment_only() {
    let mut s = board();
    let (id, start, end) = long_track(&s);
    s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [id.to_string()] }) }).unwrap();
    let before: HashSet<Kiid> = tracks(&s).into_iter().map(|(uuid, ..)| uuid).collect();
    s.ui.pointer = Some(super::screen(&s, start));
    s.run(Action::RouteSingleTrack);
    assert!(super::routing(&s), "a route starts at the free end");
    for quarter in [1, 2] {
        let point = super::screen(&s, V2::new(start.x + (end.x - start.x) / 4 * quarter, start.y));
        route::primary(&mut s, &Drag::at_point(Phase::Up, point[0], point[1], 0.0, 0.0, 1), Mods::default());
    }
    let depth = s.engine.as_ref().unwrap().undo_depth();
    s.run(Action::Undo);
    assert_eq!(s.engine.as_ref().unwrap().undo_depth(), depth, "no older edit is undone");
    assert!(super::routing(&s), "the route goes on");
    super::cancel(&mut s);
    let reach = tracks(&s)
        .into_iter()
        .filter(|(uuid, ..)| !before.contains(uuid))
        .flat_map(|(_, a, b)| [a, b])
        .map(|p| f64::from(p.x - start.x) / f64::from(end.x - start.x))
        .fold(0.0, f64::max);
    assert!(reach > 0.15 && reach < 0.375, "only the first fixed segment stays: it reaches {reach} of the way");
}

#[test]
fn commit_anyway_follows_cmd() {
    let carried = |mods: Mods| route::drag_fix_args(json!([0, 0]), mods)["commit_anyway"].clone();
    assert_eq!(carried(Mods { cmd: true, ..Mods::default() }), json!(true), "Cmd commits a drag that breaks the rules");
    assert_eq!(carried(Mods { ctrl: true, ..Mods::default() }), json!(false), "Control alone does not");
}

#[test]
fn the_selection_drops_ids_of_undone_items() {
    let mut s = board();
    let at = named(&s, "U1").pos;
    s.engine_apply(Call { command: "board.place_footprint".into(), args: json!({ "footprint": "Resistor_SMD:R_0603_1608Metric", "at": [at.x, at.y] }) }).unwrap();
    let placed: HashSet<Kiid> = std::mem::take(&mut s.last_added).into_iter().collect();
    assert!(!placed.is_empty());
    s.set_selection(placed);
    s.run(Action::Undo);
    assert!(s.selected.is_empty(), "the undone footprint is not selected: {:?}", s.selected);
}

#[test]
fn an_edit_elsewhere_keeps_the_selected_pad_and_fields() {
    let mut s = board();
    let (u1, other) = (named(&s, "U1"), named(&s, "J1"));
    let (pad, field) = (u1.pads[0].uuid, u1.fields[0].text.uuid);
    s.set_selection(HashSet::from([pad, field]));
    s.engine_apply(Call { command: "item.move".into(), args: json!({ "ids": [other.uuid.to_string()], "dx": 1_000_000, "dy": 0 }) }).unwrap();
    assert!(s.selected.contains(&pad) && s.selected.contains(&field), "{:?}", s.selected);

    s.set_view(View::Schematic);
    let sheets = s.sheets.as_ref().unwrap();
    let sub = sheets.subs.iter().find(|sub| sub.kind == "symbol field").expect("the sheet has symbol fields");
    let (field, owner) = (sub.id, sheets.items[sub.owner].uuid);
    let design = s.engine.as_ref().unwrap().design();
    let sheet = sheet_of(&s).0.and_then(|name| design.document(&name).ok()).expect("the shown sheet");
    let elsewhere = design.screen(sheet).items.iter().find_map(|item| if let SchItem::Symbol(symbol) = item { (symbol.uuid != owner).then_some(symbol.uuid) } else { None }).expect("another symbol");
    s.set_selection(HashSet::from([field]));
    s.engine_apply(Call { command: "item.move".into(), args: json!({ "ids": [elsewhere.to_string()], "dx": 1_270_000, "dy": 0 }) }).unwrap();
    assert!(s.selected.contains(&field), "{:?}", s.selected);
}

#[test]
fn the_pad_tool_clears_the_inspector_selection() {
    let mut s = board();
    crate::shell::footprint_editor::scene(&mut s, "open");
    let pad = s.footprint_editor.board.as_ref().unwrap().footprints[0].pads[0].uuid;
    s.set_selection(HashSet::from([pad]));
    assert!(s.doc.selection.is_some(), "the inspector describes the pad");
    super::pad_tool::start_place(&mut s);
    assert!(s.doc.selection.is_none());
}
