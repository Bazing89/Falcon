use falcon_engine::core::Engine;
use serde_json::Value;

use super::{SCHEMATIC, project};
use crate::Mode;
use crate::tests::{go, value};

const LAYOUT: &str = r#"const pins = [...falcon.find({kind: "pin", fields: ["sheet", "ref", "x", "y"], limit: 100000})].map((p) => [p.sheet, p.ref, p.x, p.y]);
const labels = [...falcon.find({kind: "label", fields: ["text", "x", "y"], limit: 100000})].map((l) => [l.text, l.x, l.y]);
return {pins, labels};"#;

fn layout(engine: &mut Engine) -> (Vec<(String, String, f64, f64)>, Vec<(String, f64, f64)>) {
    let reply = value(go(engine, LAYOUT, Mode::Apply));
    let rows = |key: &str| reply[key].clone();
    (serde_json::from_value(rows("pins")).unwrap(), serde_json::from_value(rows("labels")).unwrap())
}

const CROWDED: &str = r##"const switches = [1, 2, 3, 4, 5, 6, 7, 8];
return falcon.build({
  parts: [{ref: "U1", symbol: "RF_Module:ESP32-S3-MINI-1"},
    ...switches.map((i) => ({ref: `SW${i}`, pick: "button"})),
    ...switches.map((i) => ({ref: `C${i}`, pick: "cap 100nF 0603"}))],
  nets: {
    "+3V3": ["U1.3V3", ...switches.map((i) => `C${i}.1`)],
    GND: ["U1.1", ...switches.map((i) => `C${i}.2`), ...switches.map((i) => `SW${i}.2`)],
    ...Object.fromEntries(switches.map((i) => [`FRONT_PANEL_USER_SELECT_BUTTON_${i}`, [`U1.IO${i}`, `SW${i}.1`]])),
  },
});"##;

#[test]
fn a_crowded_build_stays_on_an_a4_sheet_and_no_long_label_crosses_a_part() {
    let (_dir, mut engine) = project("sheet-fit-crowded");
    let built: Value = value(go(&mut engine, CROWDED, Mode::Apply));
    assert_eq!(built["placed"], 17, "{built}");
    let (pins, labels) = layout(&mut engine);
    for (_, reference, x, y) in &pins {
        assert!((10.0..287.0).contains(x) && (10.0..200.0).contains(y), "{reference} at {x}, {y} is off the sheet");
    }
    let mut checked = 0;
    for (text, x, y) in &labels {
        let Some((_, owner, ..)) = pins.iter().find(|(_, reference, px, py)| reference.starts_with("SW") && (px - x).abs() < 0.01 && (py - y).abs() < 0.01) else { continue };
        let reach = text.len() as f64 * 0.9;
        let crossed = pins.iter().find(|(_, reference, px, py)| reference != owner && (py - y).abs() < 2.0 && *px < *x && *px > x - reach);
        assert!(crossed.is_none(), "the label {text} of {owner} runs over {crossed:?}");
        checked += 1;
    }
    assert_eq!(checked, 8, "{labels:?}");
}

#[test]
fn a_build_in_a_project_with_a_child_sheet_places_on_the_root_below_the_sheet_symbol() {
    let (dir, _) = project("sheet-fit-hierarchy");
    let sheet = "(sheet (at 25.4 25.4) (size 25.4 12.7) (stroke (width 0.15) (type default)) (fill (color 0 0 0 0)) (uuid \"dddddddd-0000-4000-8000-000000000001\") (property \"Sheetname\" \"Child\" (at 25.4 24.7 0)) (property \"Sheetfile\" \"child.kicad_sch\" (at 25.4 38.6 0)) (instances (project \"t\" (path \"/eeeeeeee-0000-4000-8000-0000000000ff\" (page \"2\"))))) (sheet_instances";
    std::fs::write(dir.join("t.kicad_sch"), SCHEMATIC.replace("(sheet_instances", sheet)).unwrap();
    std::fs::write(dir.join("child.kicad_sch"), SCHEMATIC.replace("0000000000ff", "0000000000fe")).unwrap();
    let mut engine = Engine::open(&dir.join("t.kicad_pro")).unwrap();
    let built = value(go(&mut engine, r#"return falcon.build({parts: [{ref: "R1", symbol: "Device:R"}, {ref: "C1", symbol: "Device:C"}], nets: {A: ["R1.1", "C1.1"], B: ["R1.2", "C1.2"]}})"#, Mode::Apply));
    assert_eq!(built["placed"], 2, "{built}");
    let (pins, _) = layout(&mut engine);
    assert_eq!(pins.len(), 4, "{pins:?}");
    assert!(pins.iter().all(|(sheet, _, _, y)| sheet == "/" && *y > 38.1), "{pins:?}");
}

#[test]
fn a_build_too_large_for_a4_takes_a_paper_that_holds_every_pin() {
    let (_dir, mut engine) = project("sheet-fit-paper");
    let script = r#"const all = Array.from({length: 60}, (_, i) => i + 1);
return falcon.build({parts: all.map((i) => ({ref: `R${i}`, symbol: "Device:R"})),
  nets: Object.fromEntries(all.map((i) => [`MEASUREMENT_CHANNEL_SENSE_${i}`, [`R${i}.1`, `R${i}.2`]]))});"#;
    let built = value(go(&mut engine, script, Mode::Apply));
    assert_eq!(built["placed"], 60, "{built}");
    let paper = engine.design().screen_settings(0).page.kind.name();
    let (width, height) = match paper {
        "A3" => (420.0, 297.0),
        "A2" => (594.0, 420.0),
        "A1" => (841.0, 594.0),
        other => panic!("60 labelled resistors do not fit on {other}"),
    };
    let (pins, _) = layout(&mut engine);
    assert!(pins.iter().all(|(_, _, x, y)| *x > 0.0 && *x < width && *y > 0.0 && *y < height), "{paper}: {pins:?}");
}
