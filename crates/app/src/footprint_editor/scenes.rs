use falcon_engine::core::Call;
use serde_json::json;

use crate::shell::State;
use crate::shell::keymap::Action;

pub fn checker(s: &mut State) {
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    let pad = s.footprint_editor.board.as_ref().and_then(|board| board.footprints[0].pads.get(1)).map(|pad| pad.uuid);
    if let Some(pad) = pad {
        s.engine_call(Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
    }
    s.run(Action::FootprintChecker);
}

pub fn checker_chosen(s: &mut State) {
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    let pad = s.footprint_editor.board.as_ref().and_then(|board| board.footprints[0].pads.get(1)).map(|pad| pad.uuid);
    if let Some(pad) = pad {
        s.engine_call(Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
    }
    s.run(Action::FootprintChecker);
    let first = s.palette.form.as_ref().and_then(|form| form.targets.first().cloned());
    if let (Some((message, at, items)), Some(checker)) = (first, s.palette.form.as_mut().and_then(|form| form.checker.as_deref_mut())) {
        checker.selected = Some(message);
        s.go_to_marker(at, &items);
    }
}
