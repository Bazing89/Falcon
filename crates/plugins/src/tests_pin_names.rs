use std::path::PathBuf;

use falcon_engine::core::Engine;
use serde_json::{Value, json};

use super::{Mode, go, netlist, nets_of, project, value};

fn slash_project(name: &str) -> (PathBuf, Engine) {
    let (dir, _) = project(name);
    let pin = |number: &str, pin_name: &str, row: usize| format!("(pin passive line (at -5.08 {:.2} 0) (length 2.54) (name \"{pin_name}\") (number \"{number}\"))", 40.0 - 2.54 * row as f64);
    let body = |name: &str, unit: usize, rows: &[(&str, &str)]| {
        let pins: Vec<String> = rows.iter().enumerate().map(|(row, (number, pin_name))| pin(number, pin_name, row)).collect();
        format!("(symbol \"{name}_{unit}_1\" {})", pins.join(" "))
    };
    let head = |name: &str| format!("(property \"Reference\" \"U\" (at 0 7.62 0)) (property \"Value\" \"{name}\" (at 0 -7.62 0))");
    let slash = [("1", "~{RST}/PC6"), ("2", "XI/PB6"), ("3", "XO/PB7"), ("4", "ADC/PA0"), ("5", "ADC/PA1"), ("6", "SCK/PB5/D13"), ("7", "VCC"), ("8", "PB6"), ("[9-10]", "GNDX")];
    let library = format!(
        "(kicad_symbol_lib (version 20251024) (generator \"kicad_symbol_editor\") (symbol \"Slash\" {} {}) (symbol \"Dual\" {} {} {}))\n",
        head("Slash"),
        body("Slash", 1, &slash),
        head("Dual"),
        body("Dual", 1, &[("1", "IN1/A"), ("2", "OUT1/X")]),
        body("Dual", 2, &[("3", "IN2/A"), ("4", "OUT2/X")]),
    );
    std::fs::write(dir.join("slash.kicad_sym"), library).unwrap();
    std::fs::write(dir.join("sym-lib-table"), "(sym_lib_table (version 7) (lib (name \"Slash\") (type \"KiCad\") (uri \"${KIPRJMOD}/slash.kicad_sym\") (options \"\") (descr \"\")))\n").unwrap();
    let engine = Engine::open(&dir.join("t.kicad_pro")).unwrap();
    (dir, engine)
}

fn spec(parts: &str, nets: &str) -> String {
    format!("return falcon.build({{parts: [{parts}], rails: [\"X\", \"Y\"], unused: \"leave\", nets: {nets}}})")
}

const SLASH: &str = r#"{ref: "U1", symbol: "Slash:Slash"}"#;
const DUAL: &str = r#"{ref: "U2", symbol: "Slash:Dual"}"#;
const ATMEGA: &str = r#"{ref: "U2", symbol: "MCU_Microchip_ATmega:ATmega328P-A"}"#;

fn problems(reply: &Value) -> Vec<(String, String)> {
    assert_eq!(reply["error"], json!("spec"), "{reply}");
    reply["problems"].as_array().unwrap().iter().map(|row| (row["why"].as_str().unwrap_or_default().to_owned(), row["fix"].as_str().unwrap_or_default().to_owned())).collect()
}

fn refused(engine: &mut Engine, parts: &str, nets: &str) -> Vec<(String, String)> {
    let reply = value(go(engine, &spec(parts, nets), Mode::Apply));
    assert!(!engine.can_undo(), "a refused spec changes nothing: {reply}");
    problems(&reply)
}

#[test]
fn a_whole_slash_part_of_a_pin_name_reaches_exactly_the_pin_a_number_would() {
    let (_dir, mut engine) = slash_project("pin-names-segments");
    let cases = [
        ("XI", "2", SLASH),
        ("PB7", "3", SLASH),
        ("PC6", "1", SLASH),
        ("~{RST}", "1", SLASH),
        ("D13", "6", SLASH),
        ("xi", "2", SLASH),
        ("PB6", "8", SLASH),
        ("VCC", "7", SLASH),
        ("IN2", "3", DUAL),
        ("OUT1", "2", DUAL),
    ];
    for (token, number, part) in cases {
        let reference = if part == DUAL { "U2" } else { "U1" };
        let nets = format!("{{X: [\"{reference}.{token}\", \"{reference}.{number}\"]}}");
        let found = refused(&mut engine, part, &nets);
        assert_eq!(found.len(), 1, "{token}: {found:?}");
        assert!(found[0].0.contains(&format!("{reference}.{number} is listed twice in net X")), "{token} must be pin {number}: {found:?}");
    }
}

#[test]
fn an_exact_name_or_number_still_wins_over_a_slash_part_and_stacked_pins_keep_every_alias() {
    let (_dir, mut engine) = slash_project("pin-names-exact");
    let found = refused(&mut engine, SLASH, r#"{X: ["U1.PB6", "U1.2"], Y: ["U1.GNDX", "U1.9", "U1.10", "U1.NOPE"]}"#);
    assert!(found.iter().all(|(why, _)| !why.contains("U1.2 is listed twice") && !why.contains("GNDX") && !why.contains("U1.9") && !why.contains("U1.10")), "PB6 is pin 8 by name and pin 2 is not guessed: {found:?}");
    assert!(found.iter().any(|(why, _)| why.contains("U1 has no pin NOPE")), "{found:?}");
}

#[test]
fn a_slash_part_shared_by_two_pins_or_two_units_is_refused_with_every_pin_named() {
    let (_dir, mut engine) = slash_project("pin-names-ambiguous");
    let shared = refused(&mut engine, SLASH, r#"{X: ["U1.ADC"]}"#);
    assert!(shared[0].0.contains("U1.ADC matches pins 4 (ADC/PA0), 5 (ADC/PA1) of Slash:Slash"), "{shared:?}");
    assert!(shared[0].1.contains("U1.4") && !shared[0].1.contains("[*]"), "{shared:?}");
    let units = refused(&mut engine, DUAL, r#"{X: ["U2.A"]}"#);
    assert!(units[0].0.contains("U2.A matches pins 1 (IN1/A), 3 (IN2/A) of Slash:Dual"), "{units:?}");
    let script = format!(r#"return falcon.build({{parts: [{SLASH}], rails: ["X"], unused: "leave", nets: {{X: ["U1.1", "U1.2"]}}, ignore: ["U1.ADC", "U1.XO"]}})"#);
    let ignored = problems(&value(go(&mut engine, &script, Mode::Apply)));
    assert!(ignored.iter().any(|(why, _)| why.contains("U1.ADC in ignore matches pins 4 (ADC/PA0), 5 (ADC/PA1)")), "{ignored:?}");
    assert!(ignored.iter().all(|(why, _)| !why.contains("XO")), "XO is one pin and is ignored by its slash part: {ignored:?}");
}

#[test]
fn a_missed_pin_names_the_closest_pins_with_numbers_and_never_picks_one() {
    let (_dir, mut engine) = project("pin-names-closest");
    let reply = value(go(&mut engine, &spec(ATMEGA, r#"{X: ["U2.XTAL3", "U2.RESET", "U2.33", "U2.QQ"]}"#), Mode::Apply));
    let found = problems(&reply);
    let fix = |token: &str| found.iter().find(|(why, _)| why.contains(&format!("U2 has no pin {token}"))).unwrap_or_else(|| panic!("{token}: {found:?}")).1.clone();
    assert!(fix("XTAL3").contains("the closest pins of MCU_Microchip_ATmega:ATmega328P-A are U2.7 (XTAL1/PB6), U2.8 (XTAL2/PB7);"), "{found:?}");
    assert!(fix("RESET").contains("are U2.29 (~{RESET}/PC6);"), "{found:?}");
    assert!(fix("33").contains("are U2.32 (PD2), U2.31 (PD1), U2.30 (PD0);"), "{found:?}");
    assert!(fix("QQ").contains("such as U2.1 (pins: 1 PD3, 2 PD4, 3 GND, 4 VCC, 5 GND, 6 VCC, 7 XTAL1/PB6, 8 XTAL2/PB7, ... 32 in all)"), "{found:?}");
    assert!(!engine.can_undo(), "a refused spec changes nothing");
}

#[test]
fn a_spec_written_with_functional_pin_names_builds_the_nets_it_names() {
    let (_dir, mut engine) = project("pin-names-build");
    let script = format!(
        r#"return falcon.build({{
  parts: [{ATMEGA}, {{ref: "R1", pick: "res 10k 0603"}}, {{ref: "R2", pick: "res 10k 0603"}}, {{ref: "R3", pick: "res 10k 0603"}}, {{ref: "C1", pick: "cap 100nF 0603"}}],
  nets: {{
    "+3V3": ["U2.VCC[*]", "U2.AVCC", "C1.1"],
    "GND": ["U2.GND[*]", "C1.2"],
    "XI": ["U2.XTAL1", "R1.1"],
    "XO": ["U2.XTAL2/PB7", "R2.1"],
    "RST": ["U2.~{{RESET}}", "R3.1"],
  }},
}})"#
    );
    let reply = value(go(&mut engine, &script, Mode::Apply));
    assert!(reply.get("error").is_none(), "{reply}");
    let nets = nets_of(&netlist(&engine));
    let set = |pins: &[&str]| pins.iter().map(|pin| (*pin).to_owned()).collect::<std::collections::BTreeSet<String>>();
    assert_eq!(nets["XI"], set(&["U2.7", "R1.1"]));
    assert_eq!(nets["XO"], set(&["U2.8", "R2.1"]));
    assert_eq!(nets["RST"], set(&["U2.29", "R3.1"]));
    assert_eq!(nets["GND"], set(&["U2.3", "U2.5", "U2.21", "C1.2"]));
    assert_eq!(nets["+3V3"], set(&["U2.4", "U2.6", "U2.18", "C1.1"]));
}

#[test]
fn a_missing_symbol_in_a_spec_names_the_closest_ids_and_a_failed_pick_keeps_its_text() {
    let (_dir, mut engine) = project("pin-names-symbol");
    let reply = value(go(&mut engine, r#"return falcon.build({parts: [{ref: "U2", symbol: "MCU_Microchip_ATmega:ATmega328P-AU"}, {ref: "U3", pick: "mcu atmega328p"}]})"#, Mode::Apply));
    let found = problems(&reply);
    let symbol = found.iter().find(|(why, _)| why.contains("symbol MCU_Microchip_ATmega:ATmega328P-AU is not in the libraries")).unwrap_or_else(|| panic!("{found:?}"));
    assert!(symbol.1.contains("closest in the libraries: MCU_Microchip_ATmega:ATmega328P-A,"), "{symbol:?}");
    let pick = found.iter().find(|(why, _)| why.starts_with("pick mcu atmega328p")).unwrap_or_else(|| panic!("{found:?}"));
    assert!(pick.1.contains("give symbol for U3 instead") && !pick.1.contains("closest:"), "{pick:?}");
}

#[test]
fn resolving_names_lists_the_nearest_ids_the_footprints_that_fit_and_the_closest_pins() {
    let (_dir, mut engine) = project("pin-names-resolve");
    let reply = value(go(&mut engine, r#"return falcon.lib.resolve([
      "MCU_Microchip_ATmega:ATmega328P-AU",
      {symbol: "Connector:USB_C_Receptacle_PowerOnly_6P"},
      {symbol: "MCU_Microchip_ATmega:ATmega328P-A", footprint: "Package_QFP:TQFP-32_7x7mm_P0.8mm_Missing"},
      "ATmega328P-AU",
      {symbol: "MCU_Microchip_ATmega:ATmega328P-A"}
    ], {pins: ["XTAL1", "~{RESET}", "XTAL3", "VCC", "PB6", "xtal2"]})"#, Mode::Apply));
    assert_eq!(reply[0]["status"], "error");
    assert!(reply[0]["hint"].as_str().unwrap().contains("choices: MCU_Microchip_ATmega:ATmega328P-A,"), "{}", reply[0]);
    assert_eq!(reply[1]["status"], "needs_footprint");
    assert_eq!(reply[1]["total"], 4, "{}", reply[1]);
    assert_eq!(reply[1]["candidates"].as_array().unwrap().len(), 4);
    assert_eq!(reply[1]["pads"], 7);
    assert!(reply[1]["filters"].as_array().is_some_and(|filters| !filters.is_empty()), "{}", reply[1]);
    assert!(reply[1]["widened"].as_str().unwrap().contains("fit the symbol's footprint filters"), "{}", reply[1]);
    assert_eq!(reply[2]["status"], "error");
    assert_eq!(reply[2]["fit"]["candidates"], json!(["Package_QFP:TQFP-32_7x7mm_P0.8mm"]));
    assert_eq!(reply[2]["fit"]["pads"], 32);
    assert_eq!(reply[3]["status"], "choose");
    assert!(reply[3].get("symbol").is_none(), "an unknown name is never picked: {}", reply[3]);
    assert_eq!(reply[3]["searched_as"], "ATmega328P");
    assert_eq!(reply[3]["candidates"][0], "MCU_Microchip_ATmega:ATmega328P-A");
    let numbers: Vec<&str> = reply[4]["pins"].as_array().unwrap().iter().map(|pin| pin["number"].as_str().unwrap()).collect();
    assert_eq!(numbers, ["4", "6", "7", "8", "29"], "{}", reply[4]);
    assert_eq!(reply[4]["unmatched"], json!(["XTAL3"]));
    assert_eq!(reply[4]["unmatched_closest"], json!({"XTAL3": ["7 XTAL1/PB6", "8 XTAL2/PB7"]}));
    assert_eq!(reply[4]["status"], "numbers_match");
}
