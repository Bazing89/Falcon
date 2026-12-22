use serde_json::Value;

use crate::test_ref::installed_pic as board;
use crate::shell::View;

fn stamp_companion(form: &mut crate::shell::palette::form::Form, name: &str) {
    if name != "footprint" {
        return;
    }
    let picked = form.values().get("footprint").and_then(Value::as_str).unwrap_or_default().to_owned();
    form.fill("companion", &format!("picked:{picked}"));
}

fn no_args(_: &crate::dialogs::Values, _: &crate::shell::palette::form::Form) -> crate::dialogs::Values {
    crate::dialogs::Values::new()
}

static PICK_CONTROLS: [crate::dialogs::Control; 2] = [
    crate::dialogs::Control::new(falcon_engine::core::ArgDef::new("footprint", falcon_engine::core::ArgKind::Text, ""), "Footprint", ""),
    crate::dialogs::Control::new(falcon_engine::core::ArgDef::new("companion", falcon_engine::core::ArgKind::Text, ""), "Companion", ""),
];

static PICK_DIALOG: crate::dialogs::Dialog = crate::dialogs::Dialog {
    report: "",
    idle: "",
    title: "Pick Test",
    command: "board.add_text",
    controls: &PICK_CONTROLS,
    args: no_args,
    renamed: &[],
    shown: |_, _| true,
    changed: stamp_companion,
    key: crate::dialogs::title_key,
    check: crate::dialogs::no_check,
    apply: "OK",
    buttons: &[],
    default: None,
    modeless: false,
    selection: false,
    load: crate::dialogs::no_load,
    closed: crate::dialogs::no_close,
};

#[test]
fn picking_in_the_chooser_runs_the_dialogs_changed() {
    let mut s = board();
    s.set_view(View::Board);
    crate::dialogs::open(&mut s, &PICK_DIALOG);
    assert!(s.palette.form.is_some(), "the dialog is open");
    crate::shell::chooser::open_for_field(&mut s, "footprint");
    let chooser = s.chooser.as_mut().expect("the chooser is open for the field");
    chooser.hits = vec![falcon_engine::library::search::SearchHit { lib_id: "Device:R".into(), library: "Device".into(), name: "R".into(), description: String::new(), keywords: String::new(), score: 0, exact: false, unit: 0, pins: 0 }];
    chooser.cursor = 0;
    crate::shell::chooser::pick(&mut s, None);
    let companion = s.palette.form.as_ref().unwrap().values().get("companion").cloned();
    assert_eq!(companion, Some(Value::String("picked:Device:R".into())), "the pick ran the dialog's changed at once");
}
