use falcon_engine::core::Engine;
use serde_json::{Value, json};

use crate::Mode;
use crate::tests::{engine, error, go, value};

#[test]
fn set_outline_replaces_the_old_outline_in_one_undo_step() {
    let board_text = |engine: &Engine| falcon_engine::pcb::write_board(&engine.design().board.as_ref().unwrap().1);
    let mut cut = engine("set-outline-cut");
    let mut engine = engine("set-outline");
    let before = board_text(&engine);
    let reply = value(go(&mut engine, "falcon.board.setOutline({rect: [90, 90, 150, 140]})", Mode::Apply));
    assert_eq!(reply["outline_mm"].as_array().unwrap().iter().filter_map(Value::as_f64).collect::<Vec<_>>(), vec![90.0, 90.0, 150.0, 140.0]);
    assert_eq!(reply["size_mm"].as_array().unwrap().iter().filter_map(Value::as_f64).collect::<Vec<_>>(), vec![60.0, 50.0]);
    assert_eq!(reply["removed"], json!(1));
    assert!(reply["added"].as_str().is_some_and(|id| !id.is_empty()), "{reply}");
    assert_eq!(engine.undo_depth(), 1);
    let outline = value(go(&mut engine, "falcon.board.outline()", Mode::Apply));
    let mut corners: Vec<Value> = outline["polygons"][0]["outline"].as_array().unwrap().clone();
    corners.sort_by_key(|point| point.to_string());
    assert_eq!(corners.len(), 4, "{outline}");
    assert!(corners.contains(&json!([90_000_000, 90_000_000])) && corners.contains(&json!([150_000_000, 140_000_000])), "{outline}");
    assert_eq!(value(go(&mut engine, "falcon.find({kind: \"shape\", layer: \"Edge.Cuts\"}).length", Mode::Apply)), json!(1), "the old outline shape is deleted, not only replaced in the reply");
    engine.undo().unwrap();
    assert_eq!(board_text(&engine), before, "undo restores the old outline byte for byte");
    let refused = error(go(&mut cut, "falcon.board.setOutline({rect: [120, 120, 130, 130]})", Mode::Apply));
    assert!(refused.contains("R1") && refused.contains("outside the new outline"), "{refused}");
    assert!(!cut.can_undo(), "a refused outline changes nothing");
    let rounded = error(go(&mut cut, "falcon.board.setOutline({rect: [90, 90, 150, 140], radius: 2})", Mode::Apply));
    assert!(rounded.contains("round corners are not supported yet"), "{rounded}");
    assert_eq!(value(go(&mut cut, "falcon.board.setOutline({rect: [120, 120, 130, 130], allow_cut: true}).removed", Mode::Apply)), json!(1));
}

const CUTOUT_BOARD: &str = r#"(kicad_pcb
	(version 20260206)
	(generator "pcbnew")
	(generator_version "10.0")
	(general (thickness 1.6))
	(paper "A4")
	(layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user))
	(net 0 "")
	(gr_rect (start 100 100) (end 140 130) (stroke (width 0.1) (type default)) (fill no) (layer "Edge.Cuts") (uuid "66666666-6666-6666-6666-666666666660"))
	(gr_line (start 110 110) (end 120 110) (stroke (width 0.1) (type default)) (layer "Edge.Cuts") (uuid "66666666-6666-6666-6666-666666666661"))
	(gr_line (start 120 110) (end 120 120) (stroke (width 0.1) (type default)) (layer "Edge.Cuts") (uuid "66666666-6666-6666-6666-666666666662"))
	(gr_line (start 120 120) (end 110 120) (stroke (width 0.1) (type default)) (layer "Edge.Cuts") (uuid "66666666-6666-6666-6666-666666666663"))
	(gr_line (start 110 120) (end 110 110) (stroke (width 0.1) (type default)) (layer "Edge.Cuts") (uuid "66666666-6666-6666-6666-666666666664"))
)
"#;

#[test]
fn set_outline_keeps_a_cutout_drawn_as_lines_when_asked() {
    let file = crate::testing::scratch("set-outline-keeps").join("t.kicad_pcb");
    std::fs::write(&file, CUTOUT_BOARD).unwrap();
    let mut engine = Engine::open(&file).unwrap();
    let reply = value(go(&mut engine, "return falcon.board.setOutline({rect: [90, 90, 150, 140], keep_cutouts: true})", Mode::Apply));
    assert_eq!(reply["removed"], json!(1), "only the old outline is deleted: {reply}");
    assert_eq!(value(go(&mut engine, "falcon.find({kind: \"shape\", layer: \"Edge.Cuts\"}).length", Mode::Apply)), json!(5));
}

const SHAPES_BOARD: &str = r#"(kicad_pcb
	(version 20260206)
	(generator "pcbnew")
	(generator_version "10.0")
	(general (thickness 1.6))
	(paper "A4")
	(layers (0 "F.Cu" signal) (2 "B.Cu" signal) (5 "F.SilkS" user) (25 "Edge.Cuts" user))
	(net 0 "")
	(gr_poly (pts (xy 100 100) (xy 105 100) (xy 105 105)) (stroke (width 0.15) (type solid)) (fill no) (layer "F.SilkS") (uuid "55555555-5555-5555-5555-555555555551"))
	(gr_line (start 100 100) (end 110 100) (stroke (width 0.2) (type solid)) (layer "F.SilkS") (uuid "55555555-5555-5555-5555-555555555552"))
)
"#;

#[test]
fn set_points_keeps_layer_width_and_fill() {
    let dir = crate::testing::scratch("set-points");
    let file = dir.join("t.kicad_pcb");
    std::fs::write(&file, SHAPES_BOARD).unwrap();
    let mut engine = Engine::open(&file).unwrap();
    let reply = value(go(
        &mut engine,
        r#"const shapes = falcon.find({kind: "shape", fields: ["id", "shape", "layer", "width", "filled", "points"]});
const poly = shapes.find((one) => one.shape === "poly");
const line = shapes.find((one) => one.shape === "line");
const moved = falcon.shape.setPoints(poly.id, [[100, 100], [106, 100], [106, 106], [100, 106]]);
const movedLine = falcon.shape.setPoints(line.id, [[100, 110], [112, 110]]);
return {moved, poly: falcon.item("55555555-5555-5555-5555-555555555551"), line: falcon.item("55555555-5555-5555-5555-555555555552")};"#,
        Mode::Apply,
    ));
    assert_eq!(reply["moved"]["id_changed"], json!(false));
    assert_eq!(reply["moved"]["id"], json!("55555555-5555-5555-5555-555555555551"), "{reply}");
    assert_eq!(reply["moved"]["old_id"], reply["moved"]["id"], "{reply}");
    let poly = &reply["poly"];
    assert_eq!(poly["layer"], json!("F.Silkscreen"), "{poly}");
    assert_eq!(poly["width"].as_f64(), Some(0.15), "{poly}");
    assert_eq!(poly["filled"], json!(false), "{poly}");
    assert_eq!(poly["points"].as_array().unwrap().iter().filter_map(Value::as_f64).collect::<Vec<_>>(), vec![100.0, 100.0, 106.0, 100.0, 106.0, 106.0, 100.0, 106.0], "{poly}");
    let line = &reply["line"];
    assert_eq!(line["layer"], json!("F.Silkscreen"), "{line}");
    assert_eq!(line["width"].as_f64(), Some(0.2), "{line}");
    assert_eq!(line["points"].as_array().unwrap().iter().filter_map(Value::as_f64).collect::<Vec<_>>(), vec![100.0, 110.0, 112.0, 110.0], "{line}");
}


#[test]
fn set_points_refuses_a_shape_that_would_vanish_and_changes_nothing() {
    let file = crate::testing::scratch("set-points-refused").join("t.kicad_pcb");
    std::fs::write(&file, SHAPES_BOARD).unwrap();
    let mut engine = Engine::open(&file).unwrap();
    let reply = value(go(
        &mut engine,
        r#"const poly = "55555555-5555-5555-5555-555555555551", line = "55555555-5555-5555-5555-555555555552";
const tries = [[poly, [[100, 100], [106, 100], [106, 100], [100, 100]]], [line, [[100, 110], [100, 110]]]];
const refused = tries.map(([id, points]) => falcon.attempt(() => falcon.shape.setPoints(id, points)).ok);
return {refused, poly: falcon.item(poly).points, line: falcon.item(line).points};"#,
        Mode::Apply,
    ));
    assert_eq!(reply["refused"], json!([false, false]), "{reply}");
    let numbers = |value: &Value| value.as_array().unwrap().iter().filter_map(Value::as_f64).collect::<Vec<_>>();
    assert_eq!(numbers(&reply["poly"]), vec![100.0, 100.0, 105.0, 100.0, 105.0, 105.0], "{reply}");
    assert_eq!(numbers(&reply["line"]), vec![100.0, 100.0, 110.0, 100.0], "{reply}");
}
