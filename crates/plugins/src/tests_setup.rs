use falcon_engine::core::{Call, Engine};
use serde_json::{Value, json};

use crate::Outcome;
use crate::tests_agent::{BOARD, go};

fn project(name: &str) -> Engine {
    let dir = crate::testing::scratch(name);
    std::fs::write(dir.join("t.kicad_pcb"), BOARD).unwrap();
    std::fs::write(dir.join("t.kicad_pro"), "{}\n").unwrap();
    let mut engine = Engine::open(&dir.join("t.kicad_pro")).unwrap();
    let call = |command: &str, args: Value| Call { command: command.to_owned(), args };
    engine
        .apply_batch(&[
            call("text_variables.set", json!({ "variables": { "KEEP": "1", "OLD": "2" } })),
            call("board.set_title_block", json!({ "title": "Amp", "company": "Acme" })),
            call("net_classes.set", json!({
                "classes": [{ "name": "Default", "clearance": 200_000, "track_width": 250_000 }, { "name": "Power", "track_width": 500_000, "line_style": 1 }],
                "patterns": [{ "pattern": "VCC", "netclass": "Power" }, { "pattern": "GND", "netclass": "Power" }],
            })),
        ])
        .unwrap();
    engine
}

fn returned(outcome: &Outcome) -> Value {
    match &outcome.result {
        Ok(value) => value.clone().unwrap_or(Value::Null),
        Err(failure) => panic!("{failure}"),
    }
}

fn page(engine: &Engine, page: &str) -> Value {
    engine.query("setup", &json!({ "page": page })).unwrap()
}

fn class<'a>(classes: &'a Value, name: &str) -> &'a Value {
    classes["classes"].as_array().unwrap().iter().find(|class| class["name"] == name).unwrap_or_else(|| panic!("no class {name}: {classes}"))
}

#[test]
fn constraints_and_title_share_one_atomic_edit() {
    let mut engine = project("setup-constraints");
    let pages = returned(&go(&mut engine, "return falcon.query('setup').pages"));
    assert!(pages.as_array().unwrap().iter().any(|page| page == "constraints"));
    let before = page(&engine, "constraints");
    let bad = r#"return falcon.setup({title_block:{title:"Lost"},constraints:{min_clearance:100000,min_clearance_mm:0.2}})"#;
    assert!(go(&mut engine, bad).result.is_err());
    assert_eq!(page(&engine, "title_block")["title"], "Amp");
    assert_eq!(page(&engine, "constraints"), before);
    let changed = returned(&go(&mut engine, r#"return falcon.setup({title_block:{title:"New"},constraints:{min_clearance_mm:0.35}})"#));
    assert_eq!(changed["title_block"]["title"], "New");
    assert_eq!(changed["constraints"]["min_clearance"], 350000);
    assert_eq!(changed["constraints"], page(&engine, "constraints"));
}

#[test]
fn enabling_artwork_layers_preserves_copper_and_refuses_an_invalid_batch() {
    let mut engine = project("setup-layers");
    let before = page(&engine, "board_layers");
    let invalid = r#"return falcon.setup({title_block:{title:"Lost"},board_layers:{enable:["F.Mask","Imaginary"]}})"#;
    assert!(go(&mut engine, invalid).result.is_err());
    assert_eq!(page(&engine, "board_layers"), before);
    assert_eq!(page(&engine, "title_block")["title"], "Amp");
    let out = returned(&go(&mut engine, r#"return falcon.setup({board_layers:{enable:["F.Mask","B.SilkS"]}})"#));
    let layers = out["board_layers"]["enable"].as_array().unwrap();
    for id in ["F.Mask","B.SilkS","F.Cu","B.Cu"] {
        assert!(layers.contains(&json!(id)), "{out}");
    }
    let again = returned(&go(&mut engine, r#"return falcon.setup(falcon.setup(["board_layers"]))"#));
    assert_eq!(again, out);
}

#[test]
fn reading_only_requested_setup_pages_leaves_the_title_and_omits_the_stack() {
    let mut engine = project("setup-select");
    let reply = returned(&go(&mut engine, r#"return falcon.setup(["title_block","text_variables"])"#));
    assert_eq!(reply.as_object().unwrap().len(), 2);
    assert_eq!(reply["title_block"]["title"], "Amp");
    assert_eq!(reply["text_variables"]["KEEP"], "1");
    assert!(go(&mut engine, r#"return falcon.setup(["title_block","constructor"])"#).result.is_err());
}

#[test]
fn raw_setup_pages_can_be_read_beside_a_patchable_page_but_never_written_as_a_patch() {
    let mut engine = project("setup-more");
    let reply = returned(&go(&mut engine, r#"return falcon.setup(["predefined_sizes","title_block","predefined_sizes","board_severities"])"#));
    assert_eq!(reply["title_block"]["title"], "Amp");
    assert_eq!(reply["predefined_sizes"], page(&engine, "predefined_sizes"));
    assert_eq!(reply["board_severities"], page(&engine, "board_severities"));
    let single = returned(&go(&mut engine, r#"return falcon.setup("predefined_sizes")"#));
    assert_eq!(single, json!({"predefined_sizes": reply["predefined_sizes"]}));
    let err = returned(&go(&mut engine, r#"try { falcon.setup({title_block:{title:"lost"}, predefined_sizes:{}}) } catch(e) { return [e.cause, e.hint] }"#));
    assert_eq!(err[0], "predefined_sizes is read-only in falcon.setup");
    assert_eq!(err[1], r#"Read with falcon.setup("predefined_sizes"). For edits use falcon.help("predefined_sizes.set")."#);
    assert_eq!(page(&engine, "title_block")["title"], "Amp");
}

#[test]
fn a_setup_patch_changes_what_it_names_and_keeps_the_rest() {
    let mut engine = project("setup-patch");
    let out = returned(&go(
        &mut engine,
        r#"return falcon.setup({
            text_variables: {OLD: null, NEW: "3", KEEP: undefined},
            title_block: {revision: "B", company: undefined},
            net_classes: {classes: [{name: "Power", clearance_mm: 0.3}, {name: "Signal", track_width: mm(0.15)}], patterns: [{pattern: "GND", netclass: "Signal"}]},
            board_stackup: {items: [{dielectric_id: 1, sublayers: [{thickness: mm(1.2)}]}]},
        })"#,
    ));
    assert_eq!(out["text_variables"], json!({ "KEEP": "1", "NEW": "3" }), "{out}");
    assert_eq!(out["title_block"], json!({ "title": "Amp", "company": "Acme", "revision": "B" }), "{out}");
    let classes = page(&engine, "net_classes");
    let power = class(&classes, "Power");
    assert_eq!((&power["clearance"], &power["track_width"], &power["line_style"]), (&json!(300_000), &json!(500_000), &json!(1)), "{classes}");
    assert_eq!(class(&classes, "Signal")["track_width"], json!(150_000), "{classes}");
    assert_eq!(class(&classes, "Default")["track_width"], json!(250_000), "{classes}");
    assert_eq!(classes["patterns"], json!([{ "pattern": "VCC", "netclass": "Power" }, { "pattern": "GND", "netclass": "Signal" }]));
    let core = out["board_stackup"]["items"].as_array().unwrap().iter().find(|item| item["dielectric_id"] == 1).unwrap_or_else(|| panic!("{out}"));
    assert_eq!(core["sublayers"][0]["thickness"], json!(1_200_000), "{out}");
    assert_eq!(page(&engine, "text_variables")["variables"], json!({ "KEEP": "1", "NEW": "3" }));
    assert_eq!(page(&engine, "title_block")["company"], json!("Acme"));
}

#[test]
fn the_setup_snapshot_written_back_changes_nothing() {
    let mut engine = project("setup-roundtrip");
    let outcome = go(&mut engine, "const now = falcon.setup(); return [now, falcon.setup(now)]");
    let out = returned(&outcome);
    assert_eq!(out[0]["constraints"]["min_clearance"], page(&engine, "constraints")["min_clearance"].as_i64().unwrap());
    assert!(out[0]["board_layers"]["enable"].as_array().unwrap().contains(&json!("F.Cu")));
    assert_eq!(out[0], out[1], "{out}");
    assert_eq!(out[0]["title_block"], json!({ "title": "Amp", "company": "Acme" }), "{out}");
    assert_eq!(out[0]["net_classes"]["patterns"].as_array().map(Vec::len), Some(2), "{out}");
    assert_eq!(out[0]["board_stackup"]["copper_layers"], json!(2), "{out}");
    assert!(outcome.diff.is_empty(), "{:?}", outcome.diff);
}

#[test]
fn a_refused_setup_patch_leaves_no_edit_when_the_script_catches_the_refusal() {
    let mut engine = project("setup-refused");
    let before = ["text_variables", "title_block", "net_classes", "board_stackup"].map(|name| page(&engine, name));
    let outcome = go(
        &mut engine,
        r#"const valid = {text_variables: {NEW: "3"}, title_block: {title: "Other"}};
        const refused = (patch) => { try { falcon.setup(patch); return "applied"; } catch (error) { return error.message; } };
        return [
            refused({...valid, net_classes: {classes: [{name: "Power", track_width: mm(1)}]}, board_stackup: {copper_layers: 3}}),
            refused({...valid, net_classes: {patterns: [{pattern: "VCC", netclass: "Nope"}]}}),
            refused({...valid, net_classes: {replace: true, classes: [{name: "Default"}]}}),
            refused({...valid, net_classes: {replace: true, classes: [{name: "Signal"}], patterns: []}}),
        ];"#,
    );
    let out = returned(&outcome);
    assert!(out[0].as_str().unwrap().contains("calls[3] board_stackup.set"), "{out}");
    assert!(out[1].as_str().unwrap().contains("no net class is named \"Nope\""), "{out}");
    for problem in [&out[2], &out[3]] {
        assert!(problem.as_str().unwrap().contains("Default and the full pattern list"), "{out}");
    }
    assert!(outcome.diff.is_empty(), "{:?}", outcome.diff);
    assert_eq!(["text_variables", "title_block", "net_classes", "board_stackup"].map(|name| page(&engine, name)), before);
}

#[test]
fn replacing_lists_removes_old_assignments_but_preserves_the_retained_class_width() {
    let mut engine = project("setup-replace");
    returned(&go(
        &mut engine,
        r#"return falcon.setup({
            net_classes: {replace: true, classes: [{name: "Default"}, {name: "Clock", track_mm: 0.4}, {name: "Power"}], patterns: []},
            text_variables: {replace: true, variables: {SITE: "Lab"}},
        })"#,
    ));
    let classes = page(&engine, "net_classes");
    assert_eq!(classes["classes"].as_array().map(Vec::len), Some(3), "{classes}");
    let power = class(&classes, "Power");
    assert_eq!((&power["track_width"], &power["line_style"]), (&json!(500_000), &json!(1)), "{classes}");
    assert_eq!(class(&classes, "Default")["track_width"], 250_000, "{classes}");
    assert_eq!(class(&classes, "Clock")["track_width"], 400_000, "{classes}");
    assert_eq!(classes["patterns"], json!([]), "{classes}");
    assert_eq!(page(&engine, "text_variables")["variables"], json!({ "SITE": "Lab" }));
}

fn stackup(engine: &Engine) -> Vec<Value> {
    let page = page(engine, "board_stackup");
    page["items"].as_array().unwrap().iter().filter(|item| item["enabled"] == true).cloned().collect()
}

fn thicknesses(engine: &Engine) -> Vec<(String, Vec<i64>)> {
    stackup(engine)
        .iter()
        .map(|item| {
            let key = item["layer"].as_str().map_or_else(|| format!("D{}", item["dielectric_id"]), str::to_owned);
            (key, item["sublayers"].as_array().unwrap().iter().map(|one| one["thickness"].as_i64().unwrap()).collect())
        })
        .collect()
}

fn expected(rows: &[(&str, &[i64])]) -> Vec<(String, Vec<i64>)> {
    rows.iter().map(|(key, values)| ((*key).to_owned(), values.to_vec())).collect()
}

#[test]
fn a_compact_stackup_sets_thicknesses_front_to_back_through_layer_changes_and_keeps_the_material() {
    let mut engine = project("setup-compact");
    returned(&go(&mut engine, r#"return falcon.setup({board_stackup: {items: [{dielectric_id: 1, sublayers: [{material: "RO4350B", epsilon_r: 3.48, loss_tangent: 0.0037}]}]}})"#));
    returned(&go(&mut engine, "return falcon.setup({board_stackup: {copper_mm: [0.035, 0.018, 0.017, 0.07], dielectric_mm: [0.1, 1.2, 0.21], impedance_controlled: true}})"));
    assert_eq!(
        thicknesses(&engine),
        expected(&[("F.Cu", &[35_000]), ("D1", &[100_000]), ("In1.Cu", &[18_000]), ("D2", &[1_200_000]), ("In2.Cu", &[17_000]), ("D3", &[210_000]), ("B.Cu", &[70_000])])
    );
    assert_eq!(page(&engine, "board_stackup")["impedance_controlled"], json!(true));
    returned(&go(&mut engine, "return falcon.setup({board_stackup: {copper_layers: 2, copper_mm: [0.035, 0.05], dielectric_mm: [1.5]}})"));
    assert_eq!(thicknesses(&engine), expected(&[("F.Cu", &[35_000]), ("D1", &[1_500_000]), ("B.Cu", &[50_000])]));
    let after = page(&engine, "board_stackup");
    assert_eq!((&after["copper_layers"], &after["impedance_controlled"]), (&json!(2), &json!(true)), "{after}");
    let core = &stackup(&engine)[1]["sublayers"][0];
    assert_eq!((&core["material"], &core["epsilon_r"], &core["loss_tangent"]), (&json!("RO4350B"), &json!(3.48), &json!(0.0037)), "{core}");
}

#[test]
fn an_invalid_or_mixed_compact_stackup_edits_no_page() {
    let mut engine = project("setup-compact-refused");
    let before = ["text_variables", "board_stackup"].map(|name| page(&engine, name));
    let cases = [
        ("{copper_mm: [0.035, 0.035, 0.035], dielectric_mm: [1, 1]}", "do not make a stackup"),
        ("{copper_mm: [0.035, 0.035], dielectric_mm: [1, 1]}", "do not make a stackup"),
        ("{copper_mm: [0.035, 0.035], dielectric_mm: [0]}", "above 0"),
        ("{copper_mm: [0.035, , 0.035, 0.035], dielectric_mm: [1, 1, 1]}", "above 0"),
        ("{copper_mm: [0.035, 0.035]}", "both lists"),
        ("{dielectric_mm: [1]}", "both lists"),
        ("{copper_mm: [0.035, 0.035], dielectric_mm: [1], items: []}", "do not mix with items"),
        ("{copper_mm: [0.035, 0.035], dielectric_mm: [1], copper_layers: 4}", "copper_layers is 4"),
    ];
    for (patch, cause) in cases {
        let outcome = go(
            &mut engine,
            &format!(r#"try {{ falcon.setup({{text_variables: {{NEW: "3"}}, board_stackup: {patch}}}); return "applied"; }} catch (error) {{ return error.message; }}"#),
        );
        let out = returned(&outcome);
        assert!(out.as_str().unwrap().contains(cause), "{patch}: {out}");
        assert!(outcome.diff.is_empty(), "{patch}: {:?}", outcome.diff);
    }
    assert_eq!(["text_variables", "board_stackup"].map(|name| page(&engine, name)), before);
}

#[test]
fn a_compact_thickness_never_merges_the_sublayers_of_a_dielectric() {
    let mut engine = project("setup-compact-sublayers");
    returned(&go(&mut engine, "return falcon.setup({board_stackup: {items: [{dielectric_id: 1, sublayers: [{thickness_mm: 0.5}, {thickness_mm: 0.7}]}]}})"));
    returned(&go(&mut engine, "return falcon.setup({board_stackup: {copper_mm: [0.05, 0.05], dielectric_mm: [1.2]}})"));
    let kept = expected(&[("F.Cu", &[50_000]), ("D1", &[500_000, 700_000]), ("B.Cu", &[50_000])]);
    assert_eq!(thicknesses(&engine), kept);
    let out = returned(&go(
        &mut engine,
        r#"try { falcon.setup({board_stackup: {copper_mm: [0.07, 0.07], dielectric_mm: [1.5]}}); return "applied"; } catch (error) { return error.message; }"#,
    ));
    assert!(out.as_str().unwrap().contains("dielectric 1 has 2 sublayers"), "{out}");
    assert_eq!(thicknesses(&engine), kept);
}

fn classes_and_patterns(engine: &Engine) -> (Value, Value, Value) {
    let classes = page(engine, "net_classes");
    (class(&classes, "Default").clone(), class(&classes, "Power").clone(), classes["patterns"].clone())
}

#[test]
fn one_patch_solves_impedance_on_the_preset_and_classes_it_also_sets_in_any_key_order() {
    let mut engine = project("setup-impedance");
    let (default, power, patterns) = classes_and_patterns(&engine);
    let title = page(&engine, "title_block");
    let out = returned(&go(
        &mut engine,
        r#"return falcon.setup({
            impedance_targets: [{netclass: "Bus", ohms: 50}],
            net_classes: {classes: [{name: "Bus"}]},
            board_stackup: {preset: "jlcpcb-4-7628"},
        })"#,
    ));
    assert_eq!(
        thicknesses(&engine),
        expected(&[("F.Cu", &[35_000]), ("D1", &[210_400]), ("In1.Cu", &[15_200]), ("D2", &[1_065_000]), ("In2.Cu", &[15_200]), ("D3", &[210_400]), ("B.Cu", &[35_000])])
    );
    assert_eq!(out["board_stackup"]["copper_layers"], json!(4), "{out}");
    let classes = page(&engine, "net_classes");
    assert_eq!(class(&classes, "Bus")["tuning_profile"], json!("50 ohm"), "{classes}");
    assert_eq!(classes_and_patterns(&engine), (default, power, patterns));
    assert_eq!(page(&engine, "title_block"), title);
    let report = &out["impedance_report"];
    assert_eq!(report["planes"], json!(["In1.Cu", "In2.Cu"]), "{out}");
    assert_eq!((&report["targets"][0]["netclass"], &report["targets"][0]["profile"]), (&json!("Bus"), &json!("50 ohm")), "{out}");
    let outer = report["targets"][0]["widths_mm"]["F.Cu"].as_f64().unwrap();
    assert!((0.3..0.45).contains(&outer), "JLCPCB publishes about 0.35 mm for 50 ohm on this stackup: {out}");
    assert!(report["warnings"].as_array().unwrap().iter().any(|warning| warning.as_str().unwrap().starts_with("no zone is poured on In1.Cu, In2.Cu")), "{out}");
}

#[test]
fn targets_alone_keep_the_stackup_and_report_a_class_that_keeps_its_own_width() {
    let mut engine = project("setup-impedance-alone");
    returned(&go(&mut engine, r#"return falcon.setup({board_stackup: {preset: "jlcpcb-4-7628"}})"#));
    let board = page(&engine, "board_stackup");
    let (_, power, patterns) = classes_and_patterns(&engine);
    let out = returned(&go(&mut engine, r#"return falcon.setup({impedance_targets: [{netclass: "Default", ohms: 50}, {netclass: "Power", ohms: 50}]})"#));
    assert_eq!(out.as_object().unwrap().keys().collect::<Vec<_>>(), ["impedance_report"], "{out}");
    assert_eq!(page(&engine, "board_stackup"), board);
    let (default, after, kept) = classes_and_patterns(&engine);
    assert_eq!((&default["tuning_profile"], &after, &kept), (&json!("50 ohm"), &power, &patterns));
    assert_eq!(out["impedance_report"]["targets"][1]["kept_own_width_mm"], json!(0.5), "{out}");
    assert!(out["impedance_report"]["warnings"].as_array().unwrap().iter().any(|warning| warning.as_str().unwrap().starts_with("Power keeps its own width 0.5 mm")), "{out}");
}

#[test]
fn a_refused_impedance_or_preset_patch_edits_no_page() {
    let mut engine = project("setup-impedance-refused");
    let names = ["text_variables", "net_classes", "board_stackup", "tuning_profiles"];
    let before = names.map(|name| page(&engine, name));
    let cases = [
        (r#"{impedance_targets: [{netclass: "Nope", ohms: 50}]}"#, "no net class 'Nope'"),
        (r#"{impedance_targets: [{netclass: "Bus", ohms: 50, planes: ["In1.Cu"]}]}"#, "not planes"),
        (r#"{impedance_targets: [{netclass: "Bus", ohms: 50, type: 2}]}"#, "single or differential, not 2"),
        (r#"{impedance_targets: {netclass: "Bus", ohms: 50}}"#, "not a list"),
        (r#"{impedance_targets: [{netclass: "Bus", ohms: 50}, {netclass: "Bus", ohms: 90, type: "differential"}]}"#, "two targets"),
        (r#"{impedance_targets: [{netclass: "Bus", ohms: 90, type: "differential", gap: mm(0.15)}, {netclass: "Default", ohms: 90, type: "differential", gap: mm(0.2)}]}"#, "different gaps"),
        (r#"{net_classes: {classes: [{name: "Bus", track_mm: 0.2}]}}"#, "conflicts"),
        (r#"{board_stackup: {preset: "jlcpcb-4-7628", copper_layers: 4}}"#, "preset does not mix with copper_layers"),
        (r#"{net_classes: {classes: [{name: "Bus"}], patterns: [{pattern: "D0", netclass: "Bus", priority: 1}]}}"#, "not priority"),
    ];
    for (change, cause) in cases {
        let source = format!(
            r#"const valid = {{text_variables: {{NEW: "3"}}, board_stackup: {{preset: "jlcpcb-4-7628"}}, net_classes: {{classes: [{{name: "Bus"}}]}}, impedance_targets: [{{netclass: "Bus", ohms: 50}}]}};
            try {{ falcon.setup({{...valid, ...{change}}}); return "applied"; }} catch (error) {{ return error.message; }}"#
        );
        let outcome = go(&mut engine, &source);
        let out = returned(&outcome);
        assert!(out.as_str().unwrap().contains(cause), "{change}: {out}");
        assert!(outcome.diff.is_empty(), "{change}: {:?}", outcome.diff);
    }
    assert_eq!(names.map(|name| page(&engine, name)), before);
}

#[test]
fn synthesis_never_rewrites_a_profile_another_class_uses_or_erases_its_via_delays() {
    let mut engine = project("setup-impedance-shared");
    returned(&go(
        &mut engine,
        r#"return falcon.setup({board_stackup: {preset: "jlcpcb-4-7628"}, net_classes: {classes: [{name: "Bus"}, {name: "Link"}]},
            impedance_targets: [{netclass: "Bus", ohms: 90, type: "differential", gap: mm(0.15)}]})"#,
    ));
    let names = ["net_classes", "tuning_profiles"];
    let before = names.map(|name| page(&engine, name));
    let out = returned(&go(
        &mut engine,
        r#"try { falcon.setup({impedance_targets: [{netclass: "Link", ohms: 90, type: "differential", gap: mm(0.25)}]}); return "applied"; } catch (error) { return error.message; }"#,
    ));
    assert!(out.as_str().unwrap().contains("also used by Bus"), "{out}");
    assert_eq!(names.map(|name| page(&engine, name)), before);
    returned(&go(&mut engine, r#"return falcon.setup({impedance_targets: [{netclass: "Link", ohms: 90, type: "differential", gap: mm(0.15)}]})"#));
    let classes = page(&engine, "net_classes");
    assert_eq!((&class(&classes, "Bus")["tuning_profile"], &class(&classes, "Link")["tuning_profile"]), (&json!("90 ohm differential"), &json!("90 ohm differential")), "{classes}");

    let mut profiles = page(&engine, "tuning_profiles")["profiles"].clone();
    profiles[0]["via_prop_delay"] = json!(5);
    engine.apply_batch(&[Call { command: "tuning_profiles.set".to_owned(), args: json!({ "profiles": profiles }) }]).unwrap();
    let before = names.map(|name| page(&engine, name));
    let out = returned(&go(
        &mut engine,
        r#"try { falcon.setup({impedance_targets: [{netclass: "Bus", ohms: 90, type: "differential", gap: mm(0.15)}]}); return "applied"; } catch (error) { return error.message; }"#,
    ));
    assert!(out.as_str().unwrap().contains("holds via delays"), "{out}");
    assert_eq!(names.map(|name| page(&engine, name)), before);
}

#[test]
fn a_misspelled_title_block_field_names_the_real_one_and_edits_no_page() {
    let mut engine = project("setup-title-key");
    let before = ["text_variables", "title_block"].map(|name| page(&engine, name));
    let outcome = go(&mut engine, r#"try { falcon.setup({text_variables: {NEW: "3"}, title_block: {title: "Other", rev: "B"}}); return "applied"; } catch (error) { return error.message; }"#);
    let out = returned(&outcome);
    let message = out.as_str().unwrap();
    assert!(message.contains("title_block has no field rev (did you mean revision?); it takes "), "{out}");
    assert!(outcome.diff.is_empty(), "{:?}", outcome.diff);
    assert_eq!(["text_variables", "title_block"].map(|name| page(&engine, name)), before);
}

#[test]
fn a_class_name_that_differs_only_in_case_never_reaches_or_copies_the_existing_class() {
    let mut engine = project("setup-case");
    let before = page(&engine, "net_classes");
    let outcome = go(
        &mut engine,
        r#"const refused = (classes) => { try { falcon.setup({net_classes: {classes}}); return "applied"; } catch (error) { return error.message; } };
        return [refused([{name: "POWER", track_mm: 0.1}]), refused([{name: "Bus"}, {name: "BUS"}]), refused([{name: "default", track_mm: 0.1}])];"#,
    );
    let out = returned(&outcome);
    for (at, cause) in [(0, "\"Power\" exists, and \"POWER\" differs"), (1, "duplicate class BUS"), (2, "\"Default\" exists")] {
        assert!(out[at].as_str().unwrap().contains(cause), "{out}");
    }
    assert!(outcome.diff.is_empty(), "{:?}", outcome.diff);
    assert_eq!(page(&engine, "net_classes"), before);
}

#[test]
fn a_replacement_that_recases_a_class_keeps_its_settings() {
    let mut engine = project("setup-recase");
    returned(&go(&mut engine, r#"return falcon.setup({net_classes: {replace: true, classes: [{name: "Default"}, {name: "POWER"}], patterns: []}})"#));
    let classes = page(&engine, "net_classes");
    assert_eq!(classes["classes"].as_array().map(Vec::len), Some(2), "{classes}");
    let power = class(&classes, "POWER");
    assert_eq!((&power["track_width"], &power["line_style"]), (&json!(500_000), &json!(1)), "{classes}");
}

#[test]
fn a_small_setup_reply_is_inline_and_a_large_one_gives_the_named_minima_in_the_units_sent() {
    let mut engine = project("setup-brief");
    let brief = |engine: &mut Engine, patch: &str| returned(&go(engine, &format!("return globalThis.__falconSetupBrief({patch})")));
    let small = brief(&mut engine, r#"{text_variables: {NEW: "3"}}"#);
    assert_eq!(small, json!({ "text_variables": { "KEEP": "1", "OLD": "2", "NEW": "3" } }));
    let exact = brief(&mut engine, "{constraints: {min_track_width_mm: 0.25, min_clearance: 270000}}");
    assert_eq!(exact, json!({"constraints":{"min_track_width_mm":0.25,"min_clearance":270000}}));
    assert_eq!(page(&engine, "constraints")["min_track_width"], 250_000);
    let large = brief(
        &mut engine,
        "{constraints: {min_track_mm: 0.3, min_clearance: 250000, max_error: 500000}}",
    );
    assert_eq!(large["summary"]["constraints"], json!({ "min_track_mm": 0.3, "min_clearance": 250_000, "max_error": 100_000 }), "{large}");
    assert_eq!(large["details"]["constraints"]["min_track_width"], 300_000, "{large}");
}

#[test]
fn replacing_classes_can_keep_assignments_but_never_orphan_them() {
    let mut engine = project("setup-assignments");
    let before = page(&engine, "net_classes");
    let refused = go(&mut engine, r#"return falcon.setup({net_classes:{replace:true,classes:[{name:"Default"}],patterns:"keep"}})"#);
    let error = refused.result.as_ref().err().unwrap().to_string();
    assert!(error.contains("Power") && error.contains("VCC"), "{error}");
    assert_eq!(page(&engine, "net_classes"), before);
    returned(&go(&mut engine, r#"return falcon.setup({net_classes:{replace:true,classes:[{name:"Default"},{name:"POWER",track_mm:0.75}],patterns:"keep"}})"#));
    let after = page(&engine, "net_classes");
    assert_eq!(class(&after, "POWER")["track_width"], 750_000);
    assert_eq!(after["patterns"], json!([{"pattern":"VCC","netclass":"POWER"},{"pattern":"GND","netclass":"POWER"}]));
}
