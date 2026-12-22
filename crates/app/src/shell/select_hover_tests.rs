use std::path::Path;

use falcon_engine::geom::V2;
use falcon_engine::kiid::Kiid;
use falcon_engine::pcb::track::BoardTrack;
use falcon_engine::sch::screen::SchItem;

use super::clipboard::Clip;
use super::keymap::Action;
use super::tools::{screen, select};
use super::{State, View, open};

use crate::test_ref::pic_project as pic_path;

fn board() -> State {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s
}

fn footprint(s: &State, reference: &str) -> falcon_engine::pcb::footprint::Footprint {
    let found = s
        .engine
        .as_ref()
        .unwrap()
        .design()
        .pcb()
        .footprints
        .iter()
        .find(|footprint| footprint.reference() == reference)
        .expect("the footprint is on the test board");
    falcon_engine::pcb::footprint::Footprint::clone(found)
}

fn hover_point(s: &mut State, id: Kiid, at: V2, step: i32) -> [f32; 2] {
    for dx in [0, 1, -1, 2, -2, 3, -3, 5, -5] {
        for dy in [0, 1, -1, 2, -2, 3, -3, 5, -5] {
            let point = screen(s, V2::new(at.x + dx * step, at.y + dy * step));
            s.set_selection(Default::default());
            select::select_point(s, point, select::Modifiers::default());
            if s.shown_selection().as_slice() == [id] {
                s.tools.select.clarify = None;
                return point;
            }
        }
    }
    panic!("no point near {at:?} picks the item alone");
}

#[test]
fn properties_on_the_hovered_footprint_opens_its_dialog() {
    let mut s = board();
    let c1 = footprint(&s, "C1");
    let point = hover_point(&mut s, c1.uuid, c1.pos, 1_000_000);
    s.set_selection(Default::default());
    assert!(s.shown_selection().is_empty());
    s.ui.pointer = Some(point);
    s.run(Action::Properties);
    assert!(s.shown_selection().contains(&c1.uuid), "E selects the item under the pointer");
    let form = s.palette.form.as_ref().expect("the footprint properties dialog is open");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Footprint Properties"));
}

#[test]
fn delete_on_the_hovered_track_deletes_it_and_undo_restores_it() {
    let mut s = board();
    let tracks: Vec<(Kiid, V2)> = s
        .engine
        .as_ref()
        .unwrap()
        .design()
        .pcb()
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(track) => Some((track.uuid, V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2))),
            _ => None,
        })
        .collect();
    let mut chosen = None;
    for (id, middle) in &tracks {
        s.set_selection(Default::default());
        let point = screen(&s, *middle);
        s.ui.pointer = Some(point);
        select::select_point(&mut s, point, select::Modifiers::default());
        if s.shown_selection().as_slice() == [*id] {
            chosen = Some(*id);
            break;
        }
    }
    let id = chosen.expect("a track whose midpoint picks the track");
    let present = |s: &State| s.engine.as_ref().unwrap().design().pcb().tracks.iter().any(|track| track.uuid() == id);
    s.set_selection(Default::default());
    assert!(s.shown_selection().is_empty());
    s.run(Action::Delete);
    assert!(!present(&s), "Delete on the hovered track deletes it");
    s.run(Action::Undo);
    assert!(present(&s), "undo restores the track");
}

#[test]
fn copy_on_the_hovered_item_puts_it_on_the_clipboard() {
    let mut rt = rune::Runtime::new(State::blank(), |_, _| rune::el(), (100.0, 100.0), rune::Env::default());
    let memory = rune::clipboard::memory();
    rt.use_clipboard(&memory);
    rt.update(|s: &mut State, _| {
        let path = Path::new(pic_path());
        s.install(open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        let c1 = footprint(s, "C1");
        let point = hover_point(s, c1.uuid, c1.pos, 1_000_000);
        s.set_selection(Default::default());
        s.ui.pointer = Some(point);
        s.run(Action::Copy);
        assert_eq!(s.clipboard, Some(Clip::Copy), "Copy on the hovered footprint queues the footprint");
    });
    rt.update(|s: &mut State, tx| assert!(s.take_clipboard(tx)));
    let copied = memory.text().expect("the footprint text reaches the clipboard").to_string();
    assert!(copied.starts_with("(footprint"), "{copied}");
}

#[test]
fn double_click_on_a_footprint_opens_what_e_opens() {
    let mut s = board();
    let c1 = footprint(&s, "C1");
    let point = hover_point(&mut s, c1.uuid, c1.pos, 1_000_000);
    s.set_selection(Default::default());
    s.ui.pointer = Some(point);
    select::click(&mut s, point, true);
    let form = s.palette.form.as_ref().expect("double-click opens the footprint properties dialog, as E does");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Footprint Properties"));

    let mut s = board();
    s.set_view(View::Schematic);
    let (symbol, at) = {
        let design = s.engine.as_ref().unwrap().design();
        let schematic = design.schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if !symbol.prefix.starts_with('#') => Some((symbol.uuid, symbol.position)),
            _ => None,
        }).expect("a symbol on the test sheet")
    };
    let point = hover_point(&mut s, symbol, at, 10_000);
    s.set_selection(Default::default());
    s.ui.inspector_open = false;
    s.ui.focus_properties = false;
    s.ui.pointer = Some(point);
    select::click(&mut s, point, true);
    assert!(s.palette.form.is_none(), "a schematic symbol has no modal properties dialog");
    assert!(s.shown_selection().contains(&symbol), "double-click selects the symbol");
    assert!(s.ui.inspector_open && s.ui.focus_properties, "the focused Properties panel opens, as with E");
}
