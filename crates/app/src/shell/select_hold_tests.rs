use std::collections::HashSet;
use std::path::Path;

use falcon_engine::geom::V2;
use falcon_engine::kiid::Kiid;
use falcon_engine::pcb::layer::{B_CU, F_CU};
use falcon_engine::pcb::track::BoardTrack;
use rune::{Drag, Key, KeyEvent, Mods, Phase, Tx};

use super::tools::{Active, board, per_point, screen, select};
use super::{LayerId, State, View, open};

use crate::test_ref::pic_project as pic_path;

fn board_state() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s
}

fn drag_at(phase: Phase, x: f32, y: f32, start_x: f32, start_y: f32, clicks: u32) -> Drag {
    let mut drag = Drag::at_point(phase, x, y, 0.0, 0.0, clicks);
    drag.start_x = start_x;
    drag.start_y = start_y;
    drag.dx = x - start_x;
    drag.dy = y - start_y;
    drag
}

fn footprint_pos(s: &State, id: Kiid) -> V2 {
    s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.uuid == id).unwrap().pos
}

fn two_footprints(s: &State) -> (Kiid, Kiid) {
    let mut footprints = s.engine.as_ref().unwrap().design().pcb().footprints.iter().map(|f| f.uuid);
    (footprints.next().expect("a first footprint"), footprints.next().expect("a second footprint"))
}

fn track_ids(s: &State) -> HashSet<Kiid> {
    s.engine.as_ref().unwrap().design().pcb().tracks.iter().map(|t| t.uuid()).collect()
}

fn lone_footprint_point(s: &mut State) -> (Kiid, [f32; 2]) {
    s.canvases[super::BOARD].points_per_nm = 4e-5;
    let mods = select::Modifiers { skip_heuristics: true, ..select::Modifiers::default() };
    let accuracy = select::ACCURACY_PIXELS * per_point(s);
    let beside = [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];
    for footprint in &s.engine.as_ref().unwrap().design().pcb().footprints {
        for pad in &footprint.pads {
            for (dx, dy) in beside {
                let at = pad.pos + V2::new(dx * 600_000, dy * 600_000);
                let picked = board::point(s, at, accuracy, mods);
                if picked.kept.len() == 1 && picked.kept[0].id == footprint.uuid {
                    s.canvases[super::BOARD].center = [f64::from(at.x), f64::from(at.y)];
                    return (footprint.uuid, screen(s, at));
                }
            }
        }
    }
    panic!("a footprint point that picks only its footprint");
}

fn lone_track_point(s: &State) -> (Kiid, [f32; 2]) {
    let accuracy = select::ACCURACY_PIXELS * per_point(s);
    for track in &s.engine.as_ref().unwrap().design().pcb().tracks {
        let BoardTrack::Track(track) = track else { continue };
        let at = V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2);
        let picked = board::point(s, at, accuracy, select::Modifiers::default());
        if picked.kept.len() == 1 && picked.kept[0].id == track.uuid {
            return (track.uuid, screen(s, at));
        }
    }
    panic!("a track midpoint that picks only the track");
}

fn overlapping_tracks(s: &State) -> (V2, Vec<Kiid>) {
    let segments: Vec<(V2, V2, bool, i32, Kiid)> = s
        .engine
        .as_ref()
        .unwrap()
        .design()
        .pcb()
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(track) if track.layer == F_CU || track.layer == B_CU => Some((track.start, track.end, track.layer == F_CU, track.width, track.uuid)),
            _ => None,
        })
        .collect();
    let orient = |a: V2, b: V2, c: V2| (i128::from(b.x - a.x) * i128::from(c.y - a.y) - i128::from(b.y - a.y) * i128::from(c.x - a.x)).signum();
    let accuracy = select::ACCURACY_PIXELS * per_point(s);
    for (i, a) in segments.iter().enumerate() {
        for b in &segments[i + 1..] {
            if a.2 == b.2 || a.3 != b.3 {
                continue;
            }
            if orient(a.0, a.1, b.0) * orient(a.0, a.1, b.1) >= 0 || orient(b.0, b.1, a.0) * orient(b.0, b.1, a.1) >= 0 {
                continue;
            }
            let (x1, y1, x2, y2) = (f64::from(a.0.x), f64::from(a.0.y), f64::from(a.1.x), f64::from(a.1.y));
            let (x3, y3, x4, y4) = (f64::from(b.0.x), f64::from(b.0.y), f64::from(b.1.x), f64::from(b.1.y));
            let den = (x2 - x1) * (y4 - y3) - (y2 - y1) * (x4 - x3);
            if den == 0.0 {
                continue;
            }
            let t = ((x3 - x1) * (y4 - y3) - (y3 - y1) * (x4 - x3)) / den;
            let at = V2::new((x1 + t * (x2 - x1)).round() as i32, (y1 + t * (y2 - y1)).round() as i32);
            let kept: Vec<Kiid> = board::point(s, at, accuracy, select::Modifiers::default()).kept.iter().map(|c| c.id).collect();
            if kept.len() == 2 && kept.contains(&a.4) && kept.contains(&b.4) {
                return (at, kept);
            }
        }
    }
    panic!("a crossing of two copper tracks that picks only the two tracks");
}

#[test]
fn a_drag_after_the_timer_still_starts_the_move() {
    let mut s = board_state();
    let (footprint, at) = lone_footprint_point(&mut s);
    let mut tx = Tx::default();
    select::primary(&mut s, &drag_at(Phase::Down, at[0], at[1], at[0], at[1], 1), &mut tx);
    let due = s.tools.select.press_due().expect("the press waits for the timer");
    assert!(select::poll(&mut s, due + 0.01), "the timer selects the footprint");
    assert_eq!(s.shown_selection(), vec![footprint], "the timer selection is the footprint");
    let before = footprint_pos(&s, footprint);
    let to = [at[0] + 60.0, at[1] + 40.0];
    select::primary(&mut s, &drag_at(Phase::Move, to[0], to[1], at[0], at[1], 1), &mut tx);
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the held press still starts the move");
    super::tools::commit_move(&mut s);
    assert_ne!(footprint_pos(&s, footprint), before, "the footprint followed the drag");
}

#[test]
fn a_drag_after_the_timer_moves_every_selected_item() {
    let mut s = board_state();
    let (first, at) = lone_footprint_point(&mut s);
    let (one, two) = two_footprints(&s);
    let second = if one == first { two } else { one };
    s.set_selection([first, second].into_iter().collect());
    let (first_before, second_before) = (footprint_pos(&s, first), footprint_pos(&s, second));
    let selected_before = (*s.selected).clone();
    let mut tx = Tx::default();
    select::primary(&mut s, &drag_at(Phase::Down, at[0], at[1], at[0], at[1], 1), &mut tx);
    let due = s.tools.select.press_due().expect("the press waits for the timer");
    assert!(!select::poll(&mut s, due + 0.01), "the timer keeps a multi-selection");
    assert_eq!(*s.selected, selected_before, "the timer does not reduce the selection");
    let to = [at[0] + 60.0, at[1] + 40.0];
    select::primary(&mut s, &drag_at(Phase::Move, to[0], to[1], at[0], at[1], 1), &mut tx);
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the held press still starts the move");
    super::tools::commit_move(&mut s);
    let (first_delta, second_delta) = (footprint_pos(&s, first) - first_before, footprint_pos(&s, second) - second_before);
    assert_ne!(first_delta, V2::ZERO, "the pressed footprint moved");
    assert_eq!(first_delta, second_delta, "both selected footprints moved by the same offset");
}

#[test]
fn a_drag_on_empty_space_after_the_timer_draws_the_marquee() {
    let mut s = board_state();
    let at = screen(&s, V2::new(-50_000_000, -50_000_000));
    let mut tx = Tx::default();
    select::primary(&mut s, &drag_at(Phase::Down, at[0], at[1], at[0], at[1], 1), &mut tx);
    let due = s.tools.select.press_due().expect("the press waits for the timer");
    assert!(select::poll(&mut s, due + 0.01), "the timer fires on empty space");
    assert!(s.tools.select.press_due().is_none(), "a fired press asks for no more wake-ups");
    assert!(s.tools.select.clarify.is_none(), "empty space opens no menu");
    let to = [at[0] + 60.0, at[1] + 40.0];
    select::primary(&mut s, &drag_at(Phase::Move, to[0], to[1], at[0], at[1], 1), &mut tx);
    assert!(s.ui.marquee.is_some(), "the held press still draws the marquee");
}

#[test]
fn a_release_after_the_timer_does_not_pick_again() {
    let mut s = board_state();
    let (_, at) = lone_track_point(&s);
    let (one, two) = two_footprints(&s);
    s.set_selection([one, two].into_iter().collect());
    let selected_before = (*s.selected).clone();
    let mut tx = Tx::default();
    select::primary(&mut s, &drag_at(Phase::Down, at[0], at[1], at[0], at[1], 1), &mut tx);
    let due = s.tools.select.press_due().expect("the press waits for the timer");
    assert!(!select::poll(&mut s, due + 0.01), "the timer keeps a multi-selection");
    select::primary(&mut s, &drag_at(Phase::Up, at[0], at[1], at[0], at[1], 1), &mut tx);
    assert_eq!(*s.selected, selected_before, "the release does not pick the track");
    assert!(s.tools.select.clarify.is_none(), "the release opens no menu");
    assert!(s.ui.toasts.is_empty(), "the release shows no toast");
}

#[test]
fn the_delete_tool_asks_when_two_items_overlap() {
    let mut s = board_state();
    s.doc.active_layer = LayerId::F_SILKS;
    let (at, kept) = overlapping_tracks(&s);
    assert_eq!(kept.len(), 2, "two candidates overlap at the crossing");
    super::tools::start_delete_tool(&mut s);
    assert!(matches!(s.tools.active, Some(Active::Delete)), "the delete tool runs");
    let click = screen(&s, at);
    assert!(super::tools::delete_at_for_tests(&mut s, click), "the click asks which item");
    assert!(s.tools.select.clarify.is_some(), "two kept candidates open the menu");
    let ev = KeyEvent { key: Key::Text("1".to_owned()), mods: Mods::default() };
    assert!(super::tools::on_key(&mut s, &ev, &mut Tx::default()), "the digit chooses the first item");
    assert!(s.tools.select.clarify.is_none(), "the choice closes the menu");
    assert!(matches!(s.tools.active, Some(Active::Delete)), "the delete tool stays active");
    assert!(!track_ids(&s).contains(&kept[0]), "the chosen track is deleted");
    assert!(track_ids(&s).contains(&kept[1]), "the other track stays");
    s.history_apply(false).expect("one undo restores the deleted track");
    assert!(track_ids(&s).contains(&kept[0]), "undo brings the chosen track back");
}

#[test]
fn the_delete_tool_deletes_a_lone_item_without_a_menu() {
    let mut s = board_state();
    let (track, at) = lone_track_point(&s);
    super::tools::start_delete_tool(&mut s);
    assert!(super::tools::delete_at_for_tests(&mut s, at), "the lone track is deleted");
    assert!(s.tools.select.clarify.is_none(), "one candidate needs no menu");
    assert!(matches!(s.tools.active, Some(Active::Delete)), "the delete tool stays active");
    assert!(!track_ids(&s).contains(&track), "the track is gone");
    s.history_apply(false).expect("one undo restores the track");
    assert!(track_ids(&s).contains(&track), "undo brings the track back");
}

#[test]
fn a_second_click_dismisses_the_delete_menu() {
    let mut s = board_state();
    s.doc.active_layer = LayerId::F_SILKS;
    let (at, _) = overlapping_tracks(&s);
    super::tools::start_delete_tool(&mut s);
    let point = screen(&s, at);
    let tracks = track_ids(&s);
    assert!(super::tools::delete_at_for_tests(&mut s, point), "the click asks which item");
    super::tools::primary(&mut s, &drag_at(Phase::Up, point[0], point[1], point[0], point[1], 1), &mut Tx::default());
    assert!(s.tools.select.clarify.is_none(), "a second click dismisses the menu");
    assert_eq!(track_ids(&s), tracks, "and deletes nothing");
}

#[test]
fn the_delete_menu_closes_with_its_tool() {
    let mut s = board_state();
    s.doc.active_layer = LayerId::F_SILKS;
    let (at, _) = overlapping_tracks(&s);
    super::tools::start_delete_tool(&mut s);
    let point = screen(&s, at);
    assert!(super::tools::delete_at_for_tests(&mut s, point), "the click asks which item");
    s.set_view(View::Schematic);
    assert!(s.tools.select.clarify.is_none(), "a choice made later would delete after the tool ended");
}
