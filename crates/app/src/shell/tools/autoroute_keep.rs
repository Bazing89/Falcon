use super::{autoroute_panel, board, world};
use rune::{Drag, Phase};
use crate::shell::{State, View, feedback::Kind};
use falcon_engine::{
    core::Call,
    geom::{V2, box2::Box2I},
};
use serde_json::{Value, json};

pub(super) fn arm(s: &mut State) {
    if let Some(review) = s.tools.autoroute.review.as_mut().filter(|r| !r.done.shoved()) {
        review.drawing = true;
        s.say(Kind::Info, "Keep area", "Drag a box around the routes to keep.");
    }
}

pub(super) fn cancel(s: &mut State) -> bool {
    let Some(review) = s.tools.autoroute.review.as_mut().filter(|r| r.drawing) else { return false };
    review.drawing = false;
    s.ui.marquee = None;
    true
}

pub(super) fn drag(s: &mut State, d: &Drag) -> bool {
    if s.ui.view != View::Board || !s.tools.autoroute.review.as_ref().is_some_and(|r| r.drawing) {
        return false;
    }
    match d.phase {
        Phase::Down | Phase::Move => s.ui.marquee = Some([d.start_x, d.start_y, d.x, d.y]),
        Phase::Up if d.cancelled() => return cancel(s),
        Phase::Up => {
            s.ui.marquee = None;
            let from = board::mirror(s, world(s, [d.start_x, d.start_y]));
            let to = board::mirror(s, world(s, [d.x, d.y]));
            select(s, from, to);
        }
    }
    true
}

pub(super) fn select(s: &mut State, from: V2, to: V2) {
    let Some(review) = s.tools.autoroute.review.as_mut() else { return };
    review.drawing = false;
    let Some(engine) = s.engine.as_ref() else { return };
    let mut area = Box2I::default();
    area.compute(&[from, to]);
    review.ticked = review
        .done
        .entries()
        .iter()
        .filter(|entry| entry.inside(engine.design().pcb(), &area))
        .map(|entry| entry.net_name.clone())
        .collect();
    review.area = Some(area);
}

pub(super) fn reroute(s: &mut State, retry: Option<(String, f64)>) {
    let Some(mut review) = s.tools.autoroute.review.take() else { return };
    let mut accept = json!({"run_id":review.done.output()["run_id"],"mode":"keep_and_reroute","keep_nets":review.ticked});
    if let Some(boxes) = accept_regions(review.area) {
        accept["keep_regions_mm"] = boxes;
    }
    if !s.engine.as_mut().is_some_and(|engine| engine.hand_over_autorouted(review.done)) {
        return s.say(Kind::Refusal { near: None }, "Autoroute", "The board changed. Run again.");
    }
    if !super::route::apply_autoroute(s, Call {
        command: "board.autoroute_accept".into(),
        args: accept,
    }) {
        if let Some(done) = s.engine.as_mut().and_then(|engine| engine.take_back_autorouted()) {
            review.done = done;
            s.tools.autoroute.review = Some(review);
        }
        return;
    }
    let mut options = s.tools.autoroute.options.clone();
    let mut nets = s.last_output["reroute_nets"].clone();
    if let Some((net, width)) = retry {
        options.intent.set(&net, "width_mm", json!(width));
        nets = json!([net]);
    }
    if nets.as_array().is_none_or(Vec::is_empty) {
        return s.say(Kind::HiddenEdit { undo: true }, "Autoroute", "Kept the selected routes.");
    }
    let mut args = options.arguments(&[]);
    if let Some(object) = args.as_object_mut() {
        object.remove("items");
    }
    args["nets"] = nets;
    args["keep_nets"] = s.last_output["kept"].clone();
    if let Some(boxes) = accept_regions(review.area) {
        args["keep_regions_mm"] = boxes;
    }
    autoroute_panel::launch(s, args);
}

fn accept_regions(area: Option<Box2I>) -> Option<Value> {
    area.map(|a| json!([([a.left(), a.top(), a.right(), a.bottom()].map(|v| f64::from(v) / 1e6))]))
}
