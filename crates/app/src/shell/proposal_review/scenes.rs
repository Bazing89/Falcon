use kelvin_engine::core::{Author, Call, DocId, Transaction};
use serde_json::json;

use super::super::model::AgentMode;
use super::super::workspace::sync;
use super::super::{State, View};

fn part(s: &State, name: &str) -> Option<String> {
    let engine = s.engine.as_ref()?;
    let (_, board) = engine.design().board.as_ref()?;
    let index = engine.ax().names().part(name).ok()?;
    Some(board.footprints[index as usize].uuid.to_string())
}

fn proposed(s: &mut State, calls: Vec<Call>, asked: Vec<Call>) {
    s.set_view(View::Board);
    s.agents.sessions.push((1, "Claude".into(), 0.0));
    let (reply, _) = std::sync::mpsc::channel();
    s.propose(1, calls, Some(asked), None, reply);
    s.agent_status("edit".into());
}

fn move_u2(s: &mut State) -> Option<(Vec<Call>, Vec<Call>)> {
    let moved = part(s, "U2")?;
    Some((vec![Call { command: "item.move".into(), args: json!({ "ids": [moved], "dx": 3_000_000 }) }], vec![Call { command: "item.move".into(), args: json!({ "ids": ["U2"], "dx": 3 }) }]))
}

fn dnp_u1(s: &State) -> Option<(Call, Call)> {
    let id = part(s, "U1")?;
    Some((Call { command: "board.set_footprint_properties".into(), args: json!({ "selection": [id], "dnp": true }) }, Call { command: "board.set_footprint_properties".into(), args: json!({ "selection": ["U1"], "dnp": true }) }))
}

pub fn ghost_fields(s: &mut State) {
    let Some((call, asked)) = dnp_u1(s) else {
        eprintln!("kelvin: scene set-up proposal-ghost-fields: no part U1");
        return;
    };
    proposed(s, vec![call], vec![asked]);
    tick_until(s, |s| s.agents.ghost.is_some());
    s.agent_bar.details = true;
}

pub fn ghost_edits(s: &mut State) {
    let (Some((moved, moved_asked)), Some((call, asked))) = (move_u2(s), dnp_u1(s)) else {
        eprintln!("kelvin: scene set-up proposal-ghost-edits: no part U1 or U2");
        return;
    };
    proposed(s, moved.into_iter().chain([call]).collect(), moved_asked.into_iter().chain([asked]).collect());
    tick_until(s, |s| s.agents.ghost.is_some());
    s.agent_bar.details = true;
}

pub fn ghost(s: &mut State) {
    let Some((calls, asked)) = move_u2(s) else {
        eprintln!("kelvin: scene set-up proposal-ghost: no part U2 to move");
        return;
    };
    proposed(s, calls, asked);
}

fn settle_board_check(s: &mut State) {
    sync::check_now(s);
    tick_until(s, |s| {
        sync::poll(s, s.ui.now);
        !sync::checking(s)
    });
}

pub fn added(s: &mut State) {
    let Some(engine) = s.engine.as_ref() else {
        eprintln!("kelvin: scene set-up proposal-added: no engine is open");
        return;
    };
    let design = engine.design();
    let Some(file) = design.file(DocId::Board).file_name().map(|name| name.to_string_lossy().into_owned()) else {
        eprintln!("kelvin: scene set-up proposal-added: the board has no file name");
        return;
    };
    let Some(at) = design.board.as_ref().and_then(|(_, board)| engine.ax().names().part("U2").ok().map(|index| board.footprints[index as usize].pos)) else {
        eprintln!("kelvin: scene set-up proposal-added: no part U2 on the board");
        return;
    };
    let (x, y) = (f64::from(at.x) / 1e6, f64::from(at.y) / 1e6 + 8.0);
    let track = format!("(segment (start {x} {y}) (end {} {y}) (width 0.5) (layer \"F.Cu\") (net \"VCC\") (uuid \"eeeeeeee-0000-4000-8000-000000000001\"))", x + 12.0);
    let call = Call { command: "item.add".into(), args: json!({ "document": file, "text": track }) };
    proposed(s, vec![call.clone()], vec![call]);
    tick_until(s, |s| s.agents.ghost.is_some());
    if let Some(bounds) = s.agents.ghost.as_ref().and_then(|ghost| ghost.bounds()) {
        let (lo, hi) = (bounds.origin(), bounds.end());
        let centre = [f64::from(lo.x + hi.x) / 2.0, f64::from(lo.y + hi.y) / 2.0];
        let wide = f64::from((hi.x - lo.x).abs()).max(20_000_000.0) * 2.5;
        let viewport = s.canvases[super::super::BOARD].viewport();
        s.canvases[super::super::BOARD].jump_to((centre, viewport[0].max(1.0) / wide));
    }
}

pub fn removed(s: &mut State) {
    let Some(engine) = s.engine.as_ref() else {
        eprintln!("kelvin: scene set-up proposal-removed: no engine is open");
        return;
    };
    let Some((_, board)) = engine.design().board.as_ref() else {
        eprintln!("kelvin: scene set-up proposal-removed: no board is open");
        return;
    };
    let Some(track) = board.tracks.iter().find_map(|track| match track {
        kelvin_engine::pcb::track::BoardTrack::Track(track) if kelvin_engine::ax::mm(i64::from((track.end.x - track.start.x).abs() + (track.end.y - track.start.y).abs())) > 10.0 => Some(track.uuid.to_string()),
        _ => None,
    }) else {
        eprintln!("kelvin: scene set-up proposal-removed: no track longer than 10 mm");
        return;
    };
    proposed(s, vec![Call { command: "item.delete".into(), args: json!({ "ids": [track.clone()] }) }], vec![Call { command: "item.delete".into(), args: json!({ "ids": [track] }) }]);
}

pub(super) fn user_deletes_u2(s: &mut State) {
    let Some(u2) = part(s, "U2") else {
        eprintln!("kelvin: scene set-up proposal-stale: no part U2 to delete");
        return;
    };
    if let Some(engine) = s.engine.as_mut() {
        engine.apply(Transaction { label: "user delete".into(), author: Author::Human, calls: vec![Call { command: "item.delete".into(), args: json!({ "ids": [u2] }) }] }).expect("proposal scene user_deletes_u2: item.delete");
    }
}

fn tick_until(s: &mut State, done: impl Fn(&mut State) -> bool) {
    let started = std::time::Instant::now();
    while !done(s) && started.elapsed().as_secs() < 30 {
        s.agent_events();
        std::thread::yield_now();
    }
}

pub fn stale(s: &mut State) {
    let Some((calls, asked)) = move_u2(s) else {
        eprintln!("kelvin: scene set-up proposal-stale: no part U2 to move");
        return;
    };
    proposed(s, calls, asked);
    tick_until(s, |s| s.agents.ghost.is_some());
    user_deletes_u2(s);
    tick_until(s, |s| s.agents.ghost.as_ref().is_some_and(|ghost| ghost.stale.is_some()));
    settle_board_check(s);
}

pub fn presence_why(s: &mut State) {
    s.set_view(View::Board);
    s.agents.sessions.push((1, "Claude".into(), 0.0));
    s.agent_status(super::super::agent::activity("execute", &json!({ "why": "Moving 6 capacitors near U3" })));
}

fn run(s: &mut State, stale: bool) {
    presence_why(s);
    s.doc.agent.mode = AgentMode::ApplyThenReview;
    let ids: Vec<_> = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref())
        .into_iter().flat_map(|(_, board)| &board.footprints).take(12).map(|footprint| (footprint.uuid.to_string(), footprint.reference().to_string())).collect();
    if ids.len() != 12 {
        eprintln!("kelvin: scene set-up agent-run needs 12 footprints");
        return;
    }
    for (id, name) in ids {
        s.start_run_step(1);
        let moved = s.engine.as_mut().unwrap().apply(Transaction {
            label: format!("Move {name}"),
            author: Author::Agent { name: "Claude".into() },
            calls: vec![Call { command: "item.move".into(), args: json!({ "ids": [id], "dx": 1_000_000 }) }],
        }).expect("the scene footprint moves");
        s.record_run_step(1, "Claude", &moved.description, &moved.diff);
    }
    s.agent_status("Moved 12 footprints".into());
    if stale {
        user_deletes_u2(s);
        settle_board_check(s);
    }
    tick_until(s, |s| s.agents.run_card.as_ref().is_some_and(|card| card.review.is_some()));
}

pub fn run_card(s: &mut State) {
    run(s, false);
}

pub fn run_card_stale(s: &mut State) {
    run(s, true);
}

pub fn stale_before_the_ghost(s: &mut State) {
    let Some((calls, asked)) = move_u2(s) else {
        eprintln!("kelvin: scene set-up proposal-stale: no part U2 to move");
        return;
    };
    proposed(s, calls, asked);
    tick_until(s, |s| s.agents.proposing.is_none());
    user_deletes_u2(s);
    s.agents.ghost = None;
    s.agents.ghost_job = None;
    tick_until(s, |s| s.agents.ghost.is_some());
    settle_board_check(s);
    s.agent_bar.details = true;
}
