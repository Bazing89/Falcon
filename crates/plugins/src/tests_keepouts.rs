use falcon_engine::core::Engine;

use super::{Mode, go, project, value};

const SPEC: &str = r##"return falcon.build({
  parts: [{ref: "R1", pick: "res 10k 0603"}, {ref: "R2", pick: "res 1k 0603"}],
  board: {place: "auto", size_mm: [20, 20], keepouts: [{name: "ANT", box_mm: [100, 100, 120, 108], layers: ["F.Cu", "B.Cu"], forbids: ["tracks", "vias", "pads", "copperpour", "footprints"]}]},
})"##;

fn centres_below(engine: &Engine, y: i32) -> bool {
    let footprints = &engine.design().pcb().footprints;
    footprints.len() == 2 && footprints.iter().all(|footprint| footprint.pos.y > y)
}

#[test]
fn a_build_keepout_is_created_placement_stays_out_and_a_repeat_adds_no_second_area() {
    let (_dir, mut engine) = project("keepout-place");
    let first = value(go(&mut engine, SPEC, Mode::Apply));
    assert_eq!(first["board"]["keepouts"]["added"][0], "ANT", "{first}");
    assert!(centres_below(&engine, 108_000_000), "{first}");
    let again = value(go(&mut engine, SPEC, Mode::Apply));
    assert_eq!(again["board"]["keepouts"]["kept"][0], "ANT", "{again}");
    assert_eq!(engine.design().pcb().zones.len(), 1);
    let changed = value(go(&mut engine, &SPEC.replace("120, 108]", "120, 109]"), Mode::Apply));
    assert_eq!(changed["error"], "spec", "{changed}");
    assert_eq!(engine.design().pcb().zones.len(), 1);
}

#[test]
fn auto_placement_does_not_put_a_part_where_no_track_may_run() {
    let (_dir, mut engine) = project("keepout-tracks");
    let reply = value(go(&mut engine, &SPEC.replace(r#""vias", "pads", "copperpour", "footprints""#, r#""vias""#), Mode::Apply));
    assert!(centres_below(&engine, 108_000_000), "{reply}");
}

#[test]
fn a_refused_anchor_or_board_key_keeps_nothing() {
    let (_dir, mut engine) = project("keepout-refused");
    for (from, to, said) in [
        ("place: \"auto\",", "place: \"auto\", anchors_mm: {R1: [105, 104]},", "R1 at its anchor"),
        ("place: \"auto\",", "place: \"auto\", keepout: [],", "board.keepout is not supported"),
        ("box_mm: [100, 100, 120, 108]", "box_mm: [1, 1, 5, 5]", "wholly outside"),
    ] {
        let reply = value(go(&mut engine, &SPEC.replace(from, to), Mode::Apply));
        assert!(reply["problems"][0]["why"].as_str().is_some_and(|why| why.contains(said)), "{said}: {reply}");
        assert!(!engine.can_undo(), "{said} left an edit");
    }
}
