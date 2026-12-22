use falcon_engine::core::Engine;
use falcon_engine::pcb::footprint::{FP_BOARD_ONLY, FP_EXCLUDE_FROM_BOM, FP_EXCLUDE_FROM_POS_FILES};
use serde_json::{Value, json};

use super::{Mode, go, project, value};

const HOLE_FOOTPRINT: &str = "MountingHole:MountingHole_2.2mm_M2";

const SCHEMATIC_HOLES: &str = r#"[...falcon.find({kind: "symbol", fields: ["ref", "lib", "id", "x", "y"], limit: 200})]
  .filter((symbol) => /^H[0-9]/.test(symbol.ref))
  .map((symbol) => {
    const text = falcon.query("item", {id: symbol.id}).text;
    return {
      ref: symbol.ref, lib: symbol.lib, x: symbol.x, y: symbol.y,
      out_of_bom: text.includes("(in_bom no)"), out_of_pos_files: text.includes("(in_pos_files no)"), on_board: text.includes("(on_board yes)"),
      footprint: (text.match(/\(property "Footprint" "([^"]*)"/) || [])[1],
      pins: [...falcon.find({kind: "pin", ref: symbol.ref, fields: ["pin"], limit: 5})].length,
    };
  })"#;

fn spec(parts: &str, nets: &str, board: &str, rest: &str) -> String {
    format!(
        r##"const r = falcon.build({{
  parts: [{parts}],
  nets: {{{nets}}},
  board: {{place: "auto", size_mm: [30, 20], {board}}},
  {rest}
}});
const holes = {SCHEMATIC_HOLES};
return {{r, holes}};"##
    )
}

const TWO_PINS: &str = r#"{ref: "J1", symbol: "Connector_Generic:Conn_01x02", footprint: "Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical"}, {ref: "R1", pick: "res 1k 0603"}"#;
const TWO_NETS: &str = r#""+5V": ["J1.1", "R1.1"], "GND": ["J1.2", "R1.2"]"#;

fn build(engine: &mut Engine, board: &str, rest: &str) -> Value {
    value(go(engine, &spec(TWO_PINS, TWO_NETS, board, rest), Mode::Apply))
}

fn footprint(engine: &Engine, reference: &str) -> Option<(i32, f64, f64)> {
    engine.design().pcb().footprints.iter().find(|fp| fp.reference() == reference).map(|fp| (fp.attributes, fp.pos.x as f64 / 1e6, fp.pos.y as f64 / 1e6))
}

fn symbol_refs(reply: &Value) -> Vec<String> {
    reply["holes"].as_array().unwrap().iter().map(|hole| hole["ref"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn new_holes_are_stock_mounting_hole_symbols_linked_to_the_m2_footprint_with_no_board_only_exception() {
    let (_dir, mut engine) = project("holes-symbols");
    let reply = build(&mut engine, "holes: 2", "");
    assert_eq!(reply["r"]["board"]["holes"], json!({"symbols": ["H1", "H2"]}), "{reply}");
    assert_eq!((reply["r"]["parts"].clone(), reply["r"]["placed"].clone()), (json!(2), json!(2)), "holes are not counted as the spec's parts: {reply}");
    assert_eq!((reply["r"]["board"]["footprints"].clone(), reply["r"]["unresolved"].clone()), (json!(2), json!([])), "{reply}");
    for hole in reply["holes"].as_array().unwrap() {
        assert_eq!(hole["lib"], "Mechanical:MountingHole", "{reply}");
        assert_eq!(hole["footprint"], HOLE_FOOTPRINT, "{reply}");
        assert_eq!((hole["out_of_bom"].clone(), hole["out_of_pos_files"].clone(), hole["on_board"].clone(), hole["pins"].clone()), (json!(true), json!(true), json!(true), json!(0)), "{hole}");
    }
    for (reference, x, y) in [("H1", 103.5, 103.5), ("H2", 126.5, 103.5)] {
        let (attributes, at_x, at_y) = footprint(&engine, reference).unwrap_or_else(|| panic!("{reference} is not on the board"));
        assert_eq!(attributes & FP_BOARD_ONLY, 0, "{reference} must not carry the board-only check setting that the save gate holds as rules_changed");
        assert_eq!(attributes & (FP_EXCLUDE_FROM_BOM | FP_EXCLUDE_FROM_POS_FILES), FP_EXCLUDE_FROM_BOM | FP_EXCLUDE_FROM_POS_FILES, "{reference} must stay out of the bill of materials and the position files, as its library footprint is");
        assert_eq!((at_x, at_y), (x, y), "{reference} keeps the 3.5 mm corner inset inside a 30 x 20 board starting at 100, 100");
    }
    assert_eq!(engine.design().pcb().footprints.len(), 4);
}

#[test]
fn a_build_without_holes_adds_no_hole_symbol_and_reports_none() {
    let (_dir, mut engine) = project("holes-none");
    let reply = build(&mut engine, "", "");
    assert!(reply["r"]["board"].get("holes").is_none(), "{reply}");
    assert_eq!(symbol_refs(&reply), Vec::<String>::new());
    assert!(footprint(&engine, "H1").is_none());
}

#[test]
fn a_repeat_build_with_holes_and_finish_changes_no_byte_and_adds_no_second_symbol() {
    let (_dir, mut engine) = project("holes-repeat");
    let finish = r#"finish: {pour: {net: "GND", layers: ["F.Cu"]}},"#;
    let first = build(&mut engine, "holes: 4", finish);
    assert_eq!(first["r"]["finish"]["applied"], true, "{first}");
    assert_eq!(first["r"]["finish"]["unconnected"]["total"], 0, "{first}");
    assert_eq!(symbol_refs(&first), ["H1", "H2", "H3", "H4"]);
    let board = falcon_engine::pcb::write_board(engine.design().pcb());
    let again = build(&mut engine, "holes: 4", finish);
    assert_eq!(symbol_refs(&again), ["H1", "H2", "H3", "H4"], "a repeat must not stack a second symbol on a hole: {again}");
    assert!(again["r"]["board"].get("holes").is_none(), "{again}");
    assert_eq!(falcon_engine::pcb::write_board(engine.design().pcb()), board);
    assert_eq!(engine.undo_depth(), 1);
}

#[test]
fn a_later_build_adds_symbols_only_for_the_holes_it_asks_beyond_those_already_there() {
    let (_dir, mut engine) = project("holes-more");
    build(&mut engine, "holes: 2", "");
    let before: Vec<_> = ["J1", "R1", "H1", "H2"].iter().map(|reference| footprint(&engine, reference).unwrap()).collect();
    let more = build(&mut engine, "holes: 3", "");
    assert_eq!(more["r"]["board"]["holes"], json!({"symbols": ["H3"]}), "{more}");
    assert_eq!(symbol_refs(&more), ["H1", "H2", "H3"]);
    let after: Vec<_> = ["J1", "R1", "H1", "H2"].iter().map(|reference| footprint(&engine, reference).unwrap()).collect();
    assert_eq!(before, after, "an earlier build's footprints never move");
    assert_eq!(footprint(&engine, "H3").unwrap().1, 103.5);
    assert_eq!(footprint(&engine, "H3").unwrap().2, 116.5);
}

#[test]
fn board_only_holes_already_on_the_board_are_kept_as_they_are_and_only_the_missing_ones_get_symbols() {
    let (_dir, mut engine) = project("holes-legacy");
    let script = format!(
        r#"falcon.apply("board.place_footprint", {{footprint: "{HOLE_FOOTPRINT}", at: [110000000, 110000000], reference: "H1"}});
falcon.apply("board.set_footprint_properties", {{selection: ["H1"], board_only: true, exclude_from_position_files: true, exclude_from_bom: true}});
return 0"#
    );
    value(go(&mut engine, &script, Mode::Apply));
    let legacy = footprint(&engine, "H1").unwrap();
    assert_ne!(legacy.0 & FP_BOARD_ONLY, 0);
    let reply = build(&mut engine, "holes: 3", "");
    assert_eq!(reply["r"]["board"]["holes"], json!({"symbols": ["H2", "H3"]}), "{reply}");
    assert_eq!(symbol_refs(&reply), ["H2", "H3"], "the board-only hole has no schematic symbol and gets none: {reply}");
    assert_eq!(footprint(&engine, "H1").unwrap(), legacy, "the existing hole keeps its position and its board-only setting");
    for reference in ["H2", "H3"] {
        assert_eq!(footprint(&engine, reference).unwrap().0 & FP_BOARD_ONLY, 0, "{reference}");
    }
}

#[test]
fn a_hole_the_spec_lists_as_a_part_is_the_users_part_and_counts_toward_holes() {
    let (_dir, mut engine) = project("holes-listed");
    let parts = format!(r#"{TWO_PINS}, {{ref: "H1", symbol: "Mechanical:MountingHole", footprint: "MountingHole:MountingHole_3.2mm_M3"}}"#);
    let reply = value(go(&mut engine, &spec(&parts, TWO_NETS, "holes: 2", ""), Mode::Apply));
    assert_eq!(reply["r"]["board"]["holes"], json!({"symbols": ["H2"]}), "{reply}");
    let by_ref = |reference: &str| reply["holes"].as_array().unwrap().iter().filter(|hole| hole["ref"] == reference).cloned().collect::<Vec<_>>();
    assert_eq!(by_ref("H1").len(), 1, "one symbol for H1: {reply}");
    assert_eq!(by_ref("H1")[0]["footprint"], "MountingHole:MountingHole_3.2mm_M3", "{reply}");
    assert_eq!(by_ref("H2")[0]["footprint"], HOLE_FOOTPRINT, "{reply}");
    assert_eq!(reply["r"]["parts"], 3, "{reply}");
}

#[test]
fn a_hole_anchor_places_the_symbol_footprint_exactly_and_an_anchor_inside_a_keepout_keeps_nothing() {
    let (_dir, mut engine) = project("holes-anchor");
    let blocked = r#"holes: 2, anchors_mm: {H1: [103.5, 103.5]}, keepouts: [{name: "ANT", box_mm: [100, 100, 108, 108], layers: ["F.Cu", "B.Cu"], forbids: ["footprints", "pads"]}]"#;
    let refused = build(&mut engine, blocked, "");
    assert_eq!(refused["r"]["error"], "spec", "{refused}");
    assert_eq!(refused["r"]["problems"][0]["part"], "H1", "{refused}");
    assert_eq!(symbol_refs(&refused), Vec::<String>::new(), "a refused build leaves no hole symbol: {refused}");
    assert_eq!(engine.design().pcb().footprints.len(), 0);
    let placed = build(&mut engine, "holes: 2, anchors_mm: {H1: [115, 110]}", "");
    assert_eq!(placed["r"]["board"]["outside_outline"], json!([]), "{placed}");
    let (attributes, x, y) = footprint(&engine, "H1").unwrap();
    assert_eq!((x, y), (115.0, 110.0));
    assert_eq!(attributes & FP_BOARD_ONLY, 0);
    assert_eq!(footprint(&engine, "H2").unwrap().1, 126.5, "the other hole takes its own corner");
}

#[test]
fn a_dry_run_reports_the_holes_and_keeps_no_symbol_or_footprint() {
    let (_dir, mut engine) = project("holes-dry");
    let reply = build(&mut engine, "holes: 2", "dry_run: true,");
    assert_eq!(reply["r"]["board"]["holes"], json!({"symbols": ["H1", "H2"]}), "{reply}");
    assert_eq!(symbol_refs(&reply), Vec::<String>::new(), "{reply}");
    assert_eq!(engine.design().pcb().footprints.len(), 0);
    assert_eq!(engine.undo_depth(), 0);
}

#[test]
fn eight_hole_symbols_beside_a_crowded_build_stay_on_the_a4_sheet_without_sharing_a_spot() {
    let (_dir, mut engine) = project("holes-sheet");
    let script = r##"const switches = [1, 2, 3, 4, 5, 6, 7, 8];
const r = falcon.build({
  parts: [{ref: "U1", symbol: "RF_Module:ESP32-S3-MINI-1"},
    ...switches.map((i) => ({ref: `SW${i}`, pick: "button"})),
    ...switches.map((i) => ({ref: `C${i}`, pick: "cap 100nF 0603"}))],
  nets: {
    "+3V3": ["U1.3V3", ...switches.map((i) => `C${i}.1`)],
    GND: ["U1.1", ...switches.map((i) => `C${i}.2`), ...switches.map((i) => `SW${i}.2`)],
    ...Object.fromEntries(switches.map((i) => [`FRONT_PANEL_USER_SELECT_BUTTON_${i}`, [`U1.IO${i}`, `SW${i}.1`]])),
  },
  board: {place: "auto", size_mm: [60, 50], holes: 8},
});
const symbols = [...falcon.find({kind: "symbol", fields: ["ref", "x", "y"], limit: 200})];
return {r, symbols};"##;
    let reply = value(go(&mut engine, script, Mode::Apply));
    assert_eq!(reply["r"]["placed"], 17, "{reply}");
    assert_eq!(reply["r"]["board"]["holes"]["symbols"].as_array().unwrap().len(), 8, "{reply}");
    assert_eq!(engine.design().screen_settings(0).page.kind.name(), "A4", "the hole symbols must not push a build that fits A4 to a larger paper");
    let symbols = reply["symbols"].as_array().unwrap();
    assert!(symbols.iter().filter(|symbol| symbol["ref"].as_str().unwrap().starts_with('H')).count() == 8, "{reply}");
    let mut spots = Vec::new();
    for symbol in symbols.iter().filter(|symbol| !symbol["ref"].as_str().unwrap().starts_with('#')) {
        let (x, y) = (symbol["x"].as_f64().unwrap(), symbol["y"].as_f64().unwrap());
        assert!((10.0..287.0).contains(&x) && (10.0..200.0).contains(&y), "{} at {x}, {y} is off the sheet", symbol["ref"]);
        assert!(!spots.contains(&(x.to_bits(), y.to_bits())), "{} shares a spot with another symbol", symbol["ref"]);
        spots.push((x.to_bits(), y.to_bits()));
    }
}
