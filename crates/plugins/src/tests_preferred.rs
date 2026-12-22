use serde_json::{Value, json};

use super::{Mode, go, project, value};

const KEEP_OUT: &str = r#"keepouts: [{name: "ANT", box_mm: [100, 100, 120, 108], layers: ["F.Cu", "B.Cu"], forbids: ["tracks", "vias", "pads", "copperpour", "footprints"]}]"#;

fn script(parts: &str, board: &str) -> String {
    format!(
        r##"const r = falcon.build({{
  parts: [{parts}],
  board: {{place: "auto", size_mm: [20, 20], {board}}},
}});
const at = Object.fromEntries([...falcon.find({{kind: "part", fields: ["ref", "x", "y", "angle"], limit: 100}})].map((p) => [p.ref, [p.x, p.y, p.angle]]));
return {{r, at}};"##
    )
}

const TRIO: &str = r#"{ref: "R1", pick: "res 10k 0603"}, {ref: "R2", pick: "res 1k 0603"}, {ref: "C1", pick: "cap 100nF 0603"}"#;

fn at(reply: &Value, reference: &str) -> [f64; 3] {
    let row = &reply["at"][reference];
    [row[0].as_f64().unwrap(), row[1].as_f64().unwrap(), row[2].as_f64().unwrap()]
}

fn says(reply: &Value, part: &str, text: &str) -> bool {
    reply["r"]["problems"].as_array().is_some_and(|rows| rows.iter().any(|row| row["part"] == part && row["why"].as_str().is_some_and(|why| why.contains(text))))
}

#[test]
fn a_clear_preferred_point_is_kept_exactly_with_its_rotation_and_an_old_spec_reports_nothing_new() {
    let (_dir, mut engine) = project("preferred-clear");
    let reply = value(go(&mut engine, &script(TRIO, "preferred_mm: {R1: [104, 104], R2: [112, 116, 90]}"), Mode::Apply));
    assert_eq!(reply["r"]["board"]["preferred"], json!({"placed": 2, "exact": 2}), "{reply}");
    assert_eq!(at(&reply, "R1"), [104.0, 104.0, 0.0]);
    assert_eq!(at(&reply, "R2"), [112.0, 116.0, 90.0]);
    assert_eq!(reply["r"]["board"]["courtyard_overlaps"], 0, "{reply}");
    let (_dir, mut old) = project("preferred-old");
    let plain = value(go(&mut old, &script(TRIO, ""), Mode::Apply));
    assert!(plain["r"]["board"].get("preferred").is_none(), "{plain}");
}

#[test]
fn a_blocked_preferred_point_takes_the_nearest_clear_slot_and_never_moves_the_anchored_part() {
    let (_dir, mut engine) = project("preferred-blocked");
    let reply = value(go(&mut engine, &script(TRIO, "anchors_mm: {R1: [110, 110]}, preferred_mm: {R2: [110, 110.2], C1: [110, 110.2]}"), Mode::Apply));
    assert_eq!(at(&reply, "R1"), [110.0, 110.0, 0.0], "{reply}");
    assert_eq!(reply["r"]["board"]["courtyard_overlaps"], 0, "{reply}");
    let shifted = reply["r"]["board"]["preferred"]["shifted"].as_array().unwrap();
    assert_eq!(shifted.len(), 2, "{reply}");
    for row in shifted {
        let name = row["ref"].as_str().unwrap();
        let [x, y, _] = at(&reply, name);
        assert_eq!(x, 110.0, "{name} slid sideways instead of the shorter way: {reply}");
        let moved = (y - 110.2).abs();
        assert!((row["shift_mm"].as_f64().unwrap() - moved).abs() < 0.011, "{name}: {row}");
        assert!((1.35..3.1).contains(&moved), "{name} is not in the nearest slot beside R1: {row}");
        assert_eq!(row["wanted_mm"][1].as_f64(), Some(110.2));
    }
    let worst = shifted.iter().map(|row| row["shift_mm"].as_f64().unwrap()).collect::<Vec<_>>();
    assert!(worst[0] >= worst[1], "shifts are listed largest first: {reply}");
}

#[test]
fn a_preferred_point_inside_a_keepout_lands_just_outside_it_and_a_repeat_changes_nothing() {
    let (_dir, mut engine) = project("preferred-keepout");
    let spec = script(TRIO, &format!("preferred_mm: {{R1: [110, 104]}}, {KEEP_OUT}"));
    let first = value(go(&mut engine, &spec, Mode::Apply));
    let [x, y, _] = at(&first, "R1");
    assert_eq!(x, 110.0, "{first}");
    assert!(y > 108.7 && y < 111.0, "R1 should sit just below the ANT keepout: {first}");
    assert_eq!(first["r"]["board"]["preferred"]["shifted"][0]["ref"], "R1", "{first}");
    let again = value(go(&mut engine, &spec, Mode::Apply));
    assert_eq!(again["at"], first["at"], "an identical build moved something");
    assert_eq!(again["r"]["board"]["preferred"], json!({"placed": 0, "exact": 0, "kept": ["R1"]}), "{again}");
    assert!(again["r"]["next"][0].as_str().unwrap().contains("did not move R1"), "{again}");
    assert_eq!(engine.design().pcb().zones.len(), 1);
    let changed = value(go(&mut engine, &script(TRIO, &format!("preferred_mm: {{R1: [115, 115]}}, {KEEP_OUT}")), Mode::Apply));
    assert_eq!(changed["at"], first["at"], "a new preferred point moved a footprint that was already on the board");
}

#[test]
fn a_later_build_with_preferred_points_leaves_footprints_already_on_the_board_alone() {
    let (_dir, mut engine) = project("preferred-existing");
    let first = value(go(&mut engine, &script(r#"{ref: "R1", pick: "res 10k 0603"}, {ref: "R2", pick: "res 1k 0603"}"#, ""), Mode::Apply));
    let second = value(go(&mut engine, &script(TRIO, "preferred_mm: {R1: [115, 115], C1: [110, 110]}"), Mode::Apply));
    assert_eq!(at(&second, "R1"), at(&first, "R1"), "{second}");
    assert_eq!(at(&second, "R2"), at(&first, "R2"), "{second}");
    assert_eq!(at(&second, "C1"), [110.0, 110.0, 0.0], "{second}");
    assert_eq!(second["r"]["board"]["preferred"], json!({"placed": 1, "exact": 1, "kept": ["R1"]}), "{second}");
    assert!(second["r"]["next"][0].as_str().unwrap().contains("R1 (at"), "{second}");
}

#[test]
fn many_parts_wanting_one_point_ring_around_it_with_no_overlap_and_ics_keep_their_passives_close() {
    let (_dir, mut engine) = project("preferred-crowd");
    let mut parts = String::from(r#"{ref: "U1", symbol: "Regulator_Linear:AP2112K-3.3"}, {ref: "C1", pick: "cap 1uF 0603"}"#);
    let mut wanted = String::from("U1: [110, 110]");
    for number in 2..=9 {
        parts.push_str(&format!(r#", {{ref: "R{number}", pick: "res 10k 0603"}}"#));
        wanted.push_str(&format!(", R{number}: [110, 110]"));
    }
    let source = script(&parts, &format!("preferred_mm: {{{wanted}}}")).replace("size_mm: [20, 20]", "size_mm: [30, 30]")
        .replace("parts: [", r#"nets: {VIN: ["U1.1", "C1.1"], GND: ["U1.2", "C1.2"]},
  parts: ["#);
    let reply = value(go(&mut engine, &source, Mode::Apply));
    let board = &reply["r"]["board"];
    assert_eq!(board["courtyard_overlaps"], 0, "{reply}");
    assert_eq!(board["outside_outline"], json!([]), "{reply}");
    assert_eq!(board["preferred"]["placed"], 9, "{reply}");
    assert_eq!(at(&reply, "U1"), [110.0, 110.0, 0.0], "the biggest courtyard wins the point: {reply}");
    let [ux, uy, _] = at(&reply, "U1");
    let [cx, cy, _] = at(&reply, "C1");
    assert!((cx - ux).hypot(cy - uy) < 8.0, "C1 should follow U1: {reply}");
}

#[test]
fn bad_conflicting_or_unplaceable_preferred_points_name_the_part_and_keep_nothing() {
    let (_dir, mut engine) = project("preferred-negative");
    for (board, part, said) in [
        ("preferred_mm: {R9: [110, 110]}", "R9", "no footprint in parts"),
        ("preferred_mm: {R1: [12]}", "R1", "invalid preferred point"),
        ("preferred_mm: {R1: [110, \"x\"]}", "R1", "invalid preferred point"),
        ("preferred_mm: {R1: null}", "R1", "invalid preferred point"),
        ("preferred_mm: {R2: [500, 110]}", "R2", "invalid preferred point"),
        ("preferred_mm: {R1: [110, 110, 45]}", "R1", "invalid preferred point"),
        ("anchors_mm: {R1: [110, 110]}, preferred_mm: {R1: [111, 111]}", "R1", "both anchors_mm and preferred_mm"),
        ("holes: 1, preferred_mm: {H1: [110, 110]}", "H1", "mounting hole"),
        ("preferred_mm: [[\"R1\", 110, 110]]", "board", "needs a reference map"),
        ("preferred_mm: {R1: [110, 110]}, preferred_max_shift_mm: -1", "board", "preferred_max_shift_mm is -1"),
        ("preferred_max_shift_mm: 3", "board", "does nothing without preferred_mm"),
        ("preferred: {R1: [110, 110]}", "board", "board.preferred is not supported"),
        ("anchors_mm: {R1: [110, 110]}, preferred_mm: {R2: [110, 110.2]}, preferred_max_shift_mm: 0.5", "R2", "within 0.5 mm"),
        ("size_mm: [3, 3], preferred_mm: {R1: [101, 101]}", "R1", "no clear slot"),
    ] {
        let reply = value(go(&mut engine, &script(TRIO, board), Mode::Apply));
        assert_eq!(reply["r"]["error"], "spec", "{board}: {reply}");
        assert!(says(&reply, part, said), "{board}: {reply}");
        assert!(engine.design().pcb().footprints.is_empty(), "{board} left a footprint");
        assert!(!engine.can_undo(), "{board} left an edit");
    }
}

#[test]
fn the_valid_twin_of_each_refused_preferred_spec_builds() {
    let (_dir, mut engine) = project("preferred-twin");
    let relaxed = script(TRIO, "anchors_mm: {R1: [110, 110]}, preferred_mm: {R2: [110, 110.2]}, preferred_max_shift_mm: 5");
    let reply = value(go(&mut engine, &relaxed, Mode::Apply));
    assert_eq!(reply["r"]["board"]["preferred"]["placed"], 1, "{reply}");
    assert_eq!(reply["r"]["board"]["courtyard_overlaps"], 0, "{reply}");
}

#[test]
fn a_shift_limit_picks_the_tighter_slot_when_only_that_one_is_in_reach() {
    let (_dir, mut engine) = project("preferred-limit");
    let tight = script(TRIO, "anchors_mm: {R1: [110, 110]}, preferred_mm: {R2: [110, 110.2]}, preferred_max_shift_mm: 2");
    let reply = value(go(&mut engine, &tight, Mode::Apply));
    let shifted = &reply["r"]["board"]["preferred"]["shifted"][0];
    assert!(shifted["shift_mm"].as_f64().unwrap() <= 2.0, "{reply}");
    assert_eq!(reply["r"]["board"]["courtyard_overlaps"], 0, "{reply}");
}

#[test]
fn a_preferred_point_without_auto_placement_is_refused() {
    let (_dir, mut engine) = project("preferred-no-auto");
    let reply = value(go(&mut engine, &format!("return {{r: falcon.build({{parts: [{TRIO}], board: {{preferred_mm: {{R1: [110, 110]}}}}}}), at: {{}}}}"), Mode::Apply));
    assert!(says(&reply, "board", "needs a reference map and auto placement"), "{reply}");
    assert!(engine.design().pcb().footprints.is_empty() && !engine.can_undo());
}
