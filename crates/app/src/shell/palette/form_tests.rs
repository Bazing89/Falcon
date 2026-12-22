use falcon_engine::core::ArgKind;
use falcon_engine::core::args::Args;
use serde_json::json;

use super::*;

#[test]
fn lengths_take_the_users_units_and_kicads_expressions() {
    assert_eq!(length_nm("2.54", Units::Mm), Some(2_540_000));
    assert_eq!(length_nm("100mil", Units::Mm), Some(2_540_000));
    assert_eq!(length_nm("1 + 1", Units::Mil), Some(50_800));
    assert_eq!(length_nm("abc", Units::Mm), None);
}

#[test]
fn a_prefilled_length_field_run_unchanged_sends_the_same_value_in_every_unit() {
    static WIDTH: ArgDef = ArgDef::new("width", ArgKind::Integer, "A width in nanometres.");
    let properties = schema(&[WIDTH])["properties"].clone();
    for nm in [78_867_123_i64, 110_490_001, 1, 25_399, 123_456_789, -3_333_333, 0] {
        for units in [Units::Mm, Units::Mil, Units::Inch] {
            let mut field = Field::new(&WIDTH, properties["width"].clone());
            field.input = Input::Text(TextEdit::new(&field_length(nm, units)));
            assert_eq!(field.value(units), Some(json!(nm)), "{nm} nm in {units:?} reads {:?}", field_length(nm, units));
        }
    }
    assert_eq!(field_length(78_867_123, Units::Mm), "78.867123");
}

#[test]
fn text_converts_by_the_argument_schema() {
    let ids = json!({ "type": "array", "items": { "type": "string", "format": "uuid" } });
    assert_eq!(convert(&ids, "a, b c", false, Units::Mm), json!(["a", "b", "c"]));
    let point = json!({ "type": "array", "items": { "type": "integer" }, "maxItems": 2 });
    assert_eq!(convert(&point, "1, 2.5", false, Units::Mm), json!([1_000_000, 2_500_000]));
    let points = json!({ "type": "array", "items": point.clone() });
    assert_eq!(convert(&points, "0 0; 1 0", false, Units::Mm), json!([[0, 0], [1_000_000, 0]]));
    let anchor = json!({ "oneOf": [point.clone(), { "type": "string" }] });
    assert_eq!(convert(&anchor, "U1:3", false, Units::Mm), json!("U1:3"));
    assert_eq!(convert(&anchor, "1, 1", false, Units::Mm), json!([1_000_000, 1_000_000]));
    assert_eq!(convert(&json!({ "type": "integer" }), "x", false, Units::Mm), json!("x"));
    assert_eq!(convert(&json!({ "type": "integer" }), "2", true, Units::Mm), json!(2_000_000));
    assert_eq!(convert(&json!({}), "{\"r\": 1}", false, Units::Mm), json!({ "r": 1 }));
    assert_eq!(convert(&json!({}), "Hello", false, Units::Mm), json!("Hello"));
}

static EVERY_KIND: [ArgDef; 16] = [
    ArgDef::new("paths", ArgKind::Texts, "Paths."),
    ArgDef::new("rotation", ArgKind::Number, "An angle in degrees."),
    ArgDef::new("id", ArgKind::Id, "An item."),
    ArgDef::new("ids", ArgKind::Ids, "Items."),
    ArgDef::new("text", ArgKind::Text, "A name."),
    ArgDef { values: &["front", "back"], ..ArgDef::new("side", ArgKind::Text, "A side.") },
    ArgDef::new("count", ArgKind::Integer, "A count."),
    ArgDef::new("width", ArgKind::Integer, "A width in nanometres."),
    ArgDef::new("area", ArgKind::Box, "A box."),
    ArgDef::new("json", ArgKind::Json, "Anything."),
    ArgDef::new("flag", ArgKind::Bool, "A switch."),
    ArgDef::new("at", ArgKind::Point, "A point."),
    ArgDef::new("path", ArgKind::Points, "Points."),
    ArgDef::new("anchors", ArgKind::Anchors, "Anchors."),
    ArgDef::new("angle", ArgKind::Angle, "An angle."),
    ArgDef::new("edits", ArgKind::FieldEdits, "Field edits."),
];

#[test]
fn every_argument_kind_takes_text_that_the_engine_parses() {
    let id = "00000000-0000-0000-0000-000000000001";
    let texts = [
        "board.kicad_pcb, my sheet.kicad_sch".to_owned(),
        "12.5".into(),
        id.to_owned(),
        format!("{id}, 00000000-0000-0000-0000-000000000002"),
        "Hello".into(),
        String::new(),
        "7".into(),
        "0.25".into(),
        "0 0 10 5".into(),
        "{\"a\": 1}".into(),
        String::new(),
        "1, 2".into(),
        "0 0; 1 1".into(),
        "U1:3; 1, 1".into(),
        String::new(),
        "[{\"reference\": \"R1\", \"field\": \"Value\", \"value\": \"10k\"}]".into(),
    ];
    let properties = schema(&EVERY_KIND)["properties"].clone();
    let mut args = Map::new();
    for (def, raw) in EVERY_KIND.iter().zip(texts) {
        let mut field = Field::new(def, properties[def.name].clone());
        field.input = Input::Text(TextEdit::new(&raw));
        match def.kind {
            ArgKind::Bool => field.input = Input::Toggle(Some(true)),
            ArgKind::Angle | ArgKind::Text if !field.choices().is_empty() => field.input = Input::Choice(Some(1)),
            _ => assert!(field.kind() != Some("boolean") && field.choices().is_empty(), "{} needs a text field", def.name),
        }
        args.insert(def.name.to_owned(), field.value(Units::Mm).expect(def.name));
    }
    let parsed = Args::parse(&EVERY_KIND, &Value::Object(args));
    let parsed = parsed.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(parsed.int("width"), 250_000);
    assert_eq!(parsed.point("at"), [1_000_000, 2_000_000]);
    assert_eq!(parsed.int("angle"), 90);
    assert_eq!(parsed.text("side"), "back");
    assert_eq!(parsed.texts("paths"), ["board.kicad_pcb", "my sheet.kicad_sch"]);
    assert_eq!(parsed.number("rotation"), 12.5);
}
