use super::{autoroute_panel, autoroute_review};
use crate::shell::{State, View, feedback::Kind, keymap::Action};
use falcon_engine::{
    core::{Autorouted, Call, Stamp},
    kiid::Kiid,
    pcb::board_connected_item::ItemRef,
};
use serde_json::json;

#[derive(Default)]
pub(super) struct Prompt {
    before: Option<String>,
    ready: Option<(String, Stamp)>,
}

fn moved(s: &State, calls: &[Call]) -> Option<String> {
    if s.ui.view != View::Board || s.autoroute_locks_board() || s.tools.autoroute.open {
        return None;
    }
    let [call] = calls else { return None };
    match call.command.as_str() {
        "item.move" => {
            let delta = |key: &str| call.args[key].as_f64().unwrap_or(0.);
            if delta("dx").hypot(delta("dy")) < 50_000. {
                return None;
            }
        }
        "item.rotate" => {}
        _ => return None,
    }
    let [id] = call.args["ids"].as_array()?.as_slice() else { return None };
    let uuid = Kiid::parse(id.as_str()?)?;
    let design = s.engine.as_ref()?.design();
    let (index, fp) = design.pcb().footprints.iter().enumerate().find(|(_, f)| f.uuid == uuid)?;
    let connectivity = design.connectivity()?;
    fp.pads
        .iter()
        .enumerate()
        .any(|(pad, p)| {
            p.net > 0
                && !connectivity
                    .connected_tracks(ItemRef::Pad {
                        footprint: index as u32,
                        pad: pad as u32,
                    })
                    .is_empty()
        })
        .then(|| fp.reference().to_owned())
}

pub(in crate::shell) fn prepare(s: &mut State, calls: &[Call]) {
    s.tools.autoroute.repair.before = moved(s, calls);
}

pub(in crate::shell) fn committed(s: &mut State) {
    s.ui.toasts.retain(|t| !matches!(t.action, Some((_, Action::RepairMoved))));
    let prompt = &mut s.tools.autoroute.repair;
    prompt.ready = None;
    if let Some(name) = prompt.before.take()
        && let Some(engine) = s.engine.as_ref()
    {
        prompt.ready = Some((name.clone(), engine.stamp()));
        s.say_with_action(format!("{name} moved"), "Repair around it", ("Repair", Action::RepairMoved));
    }
}

pub(super) fn start(s: &mut State) {
    if s.autoroute_locks_board() || s.tools.autoroute.open || s.tools.active.is_some() {
        return;
    }
    let Some((name, stamp)) = s.tools.autoroute.repair.ready.take() else {
        return;
    };
    if !s.engine.as_ref().is_some_and(|e| e.stamp() == stamp) {
        return s.say(Kind::Refusal { near: None }, "Repair", "The board changed. Move the part again.");
    }
    autoroute_panel::launch(s, json!({"moved":[name]}));
}

pub(super) fn finish(s: &mut State, done: Autorouted, name: &str) {
    if done.output()["failed"].as_array().is_some_and(|v| !v.is_empty()) {
        return autoroute_review::store(s, done, Vec::new());
    }
    if !s.engine.as_mut().is_some_and(|engine| engine.hand_over_autorouted(done)) {
        return s.say(Kind::Refusal { near: None }, "Repair", "The board changed. Run again.");
    }
    match super::route::commit_routes(s, Call {
        command: "board.merge_autorouted".into(),
        args: json!({}),
    }) {
        Ok(true) => {
            let n = s.last_output["repair"]["connections_closed"].as_u64().unwrap_or(0);
            let detail = if n == 0 {
                format!("Repaired copper around {name}")
            } else {
                format!("Repaired {n} connections around {name}")
            };
            s.say(Kind::HiddenEdit { undo: true }, "Repair", detail);
        }
        Ok(false) => s.say(Kind::Info, "Repair", format!("No copper changed around {name}.")),
        Err(error) => s.say(Kind::Refusal { near: None }, "Repair", error),
    }
}
