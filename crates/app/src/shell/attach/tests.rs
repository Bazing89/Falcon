    use std::collections::BTreeSet;
    use std::path::PathBuf;
    use std::sync::mpsc::channel;

    use kelvin_engine::core::Transaction;

    use super::*;
    use crate::shell::open;

    pub(super) fn pic_programmer(test: &str) -> PathBuf {
        demo("pic_programmer", test)
    }

    fn demo(name: &str, test: &str) -> PathBuf {
        let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos").join(name);
        let dir = crate::test_ref::scratch(&format!("attach-{test}-{name}"));
        for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
        dir.join(format!("{name}.kicad_pro"))
    }

    pub(super) fn ask(s: &mut State, tool: &str, args: Value) -> Receiver<Result<Value, String>> {
        let (reply, answer) = channel();
        s.agent_call(1, tool, &args, reply);
        previewed(s);
        answer
    }

    fn previewed(s: &mut State) {
        let started = std::time::Instant::now();
        while s.agents.proposing.is_some() {
            assert!(started.elapsed() < std::time::Duration::from_secs(60), "the proposal's preview did not end");
            s.agent_events();
            std::thread::yield_now();
        }
    }

    pub(super) fn documented(heading: &str) -> BTreeSet<&'static str> {
        let page: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/ax/mcp.md"));
        let section = page.split_once(heading).expect("the page has the heading").1;
        section.lines().skip_while(|line| !line.starts_with("| `")).take_while(|line| line.starts_with("| `")).filter_map(|line| line.split('`').nth(1)).collect()
    }

    #[test]
    fn contract_the_documented_wire_names_are_the_names_the_dispatcher_answers() {
        let listed = documented("### Names the app answers");
        assert_eq!(listed, WIRE_NAMES.into_iter().chain(TOOLS.iter().map(|def| def.name)).collect::<BTreeSet<_>>());
        let project = pic_programmer("wire-names");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        let mut refusal = |tool: &str| {
            let answer = ask(&mut s, tool, json!({ "unlisted": true })).recv_timeout(std::time::Duration::from_secs(60));
            answer.unwrap_or_else(|_| panic!("{tool}: no answer")).err().unwrap_or_default()
        };
        for tool in listed.into_iter().chain(["item_move", "history"]) {
            let said = refusal(tool);
            assert!(!said.starts_with("unknown tool") && !said.contains("no tool has this name"), "{tool}: {said}");
        }
        for tool in ["vcs_status", "review", "deliver"] {
            assert_eq!(refusal(tool), format!("unknown tool: {tool}"));
        }
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    fn text(answer: &Receiver<Result<Value, String>>) -> String {
        match answer.recv().unwrap() {
            Ok(value) => value["text"].as_str().unwrap_or_default().to_owned(),
            Err(error) => error,
        }
    }

    fn u1_x(s: &State) -> i32 {
        let engine = s.engine.as_ref().unwrap();
        let index = engine.ax().names().part("U1").unwrap() as usize;
        engine.design().board.as_ref().unwrap().1.footprints[index].pos.x
    }

    #[test]
    fn a_save_by_an_agent_is_a_saved_state_and_not_a_change_from_outside() {
        let project = pic_programmer(&format!("agent-save-{}", std::process::id()));
        let directory = project.parent().unwrap().to_path_buf();
        let _ = std::fs::remove_dir_all(directory.join(".history"));
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        let history = kelvin_engine::vcs::HistoryConfig::load();
        let retitle = |s: &mut State, title: &str| {
            s.engine.as_mut().unwrap().apply_batch(&[Call { command: "schematic.set_page_settings".into(), args: json!({ "title": title }) }]).unwrap();
        };
        retitle(&mut s, "First edit");
        assert!(s.run_autosave(&history));
        text(&ask(&mut s, "save", json!({})));
        s.finish_autosave_for_test();
        retitle(&mut s, "Edited after the agent's save");
        assert!(s.run_autosave(&history));
        std::mem::forget(s);
        let mut s = State::blank();
        s.check_autosave(&directory, |_, _| {});
        let shown = crate::shell::confirm::shown_texts(&s).expect("the edit is offered");
        assert_eq!(shown.buttons, ["Restore", "Discard"], "{:?}", shown.extra);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn an_agent_takes_back_only_its_own_change_and_a_stale_proposal_is_shown_again() {
        let project = pic_programmer("own-undo");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        let start = u1_x(&s);
        let answer = ask(&mut s, "edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }));
        let engine = s.engine.as_mut().unwrap();
        let uuid = engine.design().board.as_ref().unwrap().1.footprints[engine.ax().names().part("U1").unwrap() as usize].uuid;
        engine.apply(Transaction { label: "user move".into(), author: Author::Human, calls: vec![Call { command: "item.move".into(), args: json!({ "ids": [uuid.to_string()], "dx": 5_000_000 }) }] }).unwrap();
        s.settle_proposal(true);
        previewed(&mut s);
        assert!(answer.try_recv().is_err(), "a proposal made before the user's change is not applied on the first accept");
        assert!(s.agents.pending.as_ref().is_some_and(|pending| pending.revision == s.engine.as_ref().unwrap().revision()) && s.doc.agent.proposal.is_some());
        assert!(s.ui.toasts.iter().any(|toast| toast.title == "The design changed"));
        assert_eq!(u1_x(&s), start + 5_000_000);
        s.settle_proposal(true);
        assert!(text(&answer).contains("applied: true"));
        assert_eq!(u1_x(&s), start + 6_000_000);
        assert!(text(&ask(&mut s, "undo", json!({}))).contains("description: Undo Move items"));
        assert_eq!(u1_x(&s), start + 5_000_000);
        let refused = text(&ask(&mut s, "undo", json!({})));
        assert!(refused.contains("user move") && refused.contains("is by the user, not by this agent"), "{refused}");
        assert_eq!(u1_x(&s), start + 5_000_000);
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_project_switch_forgets_the_agents_check_and_its_proposal() {
        let (first, second) = (pic_programmer("switch"), demo("complex_hierarchy", "switch"));
        let mut s = State::blank();
        s.install(open::open(&first, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        assert!(text(&ask(&mut s, "check", json!({}))).contains("warnings:"));
        let checked = text(&ask(&mut s, "render", json!({ "violation": 1 })));
        assert!(checked.contains("view: board") && checked.contains("violation 1 of the DRC at revision 0: "), "{checked}");
        let waiting = ask(&mut s, "edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }));
        assert!(s.agents.pending.is_some());
        s.install(open::open(&second, s.look(), None).unwrap());
        assert!(s.agents.pending.is_none() && s.doc.agent.proposal.is_none());
        assert!(text(&waiting).contains("the user opened another project"));
        let fresh = text(&ask(&mut s, "render", json!({ "violation": 1 })));
        assert!(fresh.contains("violation 1 of a new DRC"), "{fresh}");
        for project in [first, second] {
            std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn a_project_switch_answers_the_running_check_and_the_queued_calls() {
        let (first, second) = (pic_programmer("switch-running"), demo("complex_hierarchy", "switch-running"));
        let mut s = State::blank();
        s.install(open::open(&first, s.look(), None).unwrap());
        let (send, events) = channel();
        s.agents.events = Some(events);
        send.send(Event::Connected { session: 1, name: "Probe".into(), run: None, level: None }).unwrap();
        let (reply, checked) = channel();
        send.send(Event::Call { session: 1, tool: "check".into(), args: json!({}), reply }).unwrap();
        let (reply, summed) = channel();
        send.send(Event::Call { session: 1, tool: "summary".into(), args: json!({}), reply }).unwrap();
        s.agent_events();
        assert!(s.agents.running.is_some() && s.agents.queued.len() == 1);
        let mut switched = s.agents.project.lock().unwrap();
        *switched += 1;
        drop(switched);
        s.install(open::open(&second, s.look(), None).unwrap());
        assert_eq!(summed.recv().unwrap(), Err(OTHER_PROJECT.to_string()));
        assert_eq!(checked.recv().unwrap(), Err(OTHER_PROJECT.to_string()));
        for project in [first, second] {
            std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn two_agents_with_one_name_cannot_undo_each_others_changes() {
        let (mut s, symbol) = opened("twins");
        s.agents.sessions.clear();
        let (send, events) = channel();
        s.agents.events = Some(events);
        send.send(Event::Connected { session: 1, name: "Agent".into(), run: None, level: None }).unwrap();
        send.send(Event::Connected { session: 2, name: "Agent".into(), run: None, level: None }).unwrap();
        s.agent_events();
        assert_eq!(s.agents.sessions.iter().map(|session| session.1.as_str()).collect::<Vec<_>>(), ["Agent", "Agent 2"]);
        let answer = move_call(&mut s, symbol);
        s.settle_proposal(true);
        assert_eq!(answer.recv().unwrap().unwrap()["revision"], 1);
        let (reply, undone) = channel();
        s.agent_call(2, "undo", &json!({}), reply);
        assert!(undone.recv().unwrap().is_err());
        assert_eq!(s.engine.as_ref().unwrap().query("history", &json!({})).unwrap()["revision"], 1);
    }


    #[test]
    fn a_check_runs_beside_the_frame_and_later_calls_wait_their_turn() {
        let project = pic_programmer("worker");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        let (send, events) = channel();
        s.agents.events = Some(events);
        send.send(Event::Connected { session: 1, name: "Probe".into(), run: None, level: None }).unwrap();
        let (reply, checked) = channel();
        send.send(Event::Call { session: 1, tool: "check".into(), args: json!({}), reply }).unwrap();
        let (reply, summed) = channel();
        send.send(Event::Call { session: 1, tool: "summary".into(), args: json!({}), reply }).unwrap();
        s.agent_events();
        assert!(s.agents.running.is_some(), "the check runs on its own thread");
        assert_eq!(s.agents.queued.len(), 1, "the summary waits for the check");
        assert!(checked.recv().unwrap().unwrap()["text"].as_str().unwrap().contains("check: drc"));
        while s.agents.running.as_ref().is_some_and(|running| !running.is_finished()) {
            std::thread::yield_now();
        }
        s.agent_events();
        assert!(s.agents.running.is_none() && s.agents.queued.is_empty());
        assert!(summed.recv().unwrap().unwrap()["text"].as_str().unwrap().contains("parts: 63"));
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    fn opened(test: &str) -> (State, Kiid) {
        let mut s = State::blank();
        s.install(open::open(&pic_programmer(test), s.look(), None).unwrap());
        let current = s.sheets.as_ref().unwrap().current;
        let symbol = s.doc.components.iter().flat_map(|c| &c.symbols).find(|r| r.sheet == current).unwrap().id;
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        (s, symbol)
    }

    fn move_call(s: &mut State, symbol: Kiid) -> Receiver<Result<Value, String>> {
        let (reply, answer) = channel();
        s.agent_call(1, "item_move", &json!({ "ids": [symbol.to_string()], "dx": 2_540_000 }), reply);
        previewed(s);
        answer
    }

    #[test]
    fn an_agent_edit_waits_for_the_user_and_applies_as_the_agent() {
        let (mut s, symbol) = opened("applies");
        s.doc.agent.mode = AgentMode::Review;
        let answer = move_call(&mut s, symbol);
        assert!(s.agents.pending.as_ref().is_some_and(|p| p.changed.contains(&symbol)));
        assert!(s.doc.agent.proposal.is_some());
        assert!(answer.try_recv().is_err());
        let (second, refused) = channel();
        s.agent_call(1, "item_delete", &json!({ "ids": [symbol.to_string()] }), second);
        assert_eq!(refused.recv().unwrap(), Err("another proposal waits for review".to_string()));
        s.settle_proposal(true);
        assert_eq!(answer.recv().unwrap().unwrap()["revision"], 1);
        assert!(s.agents.pending.is_none() && s.doc.agent.proposal.is_none());
        let history = s.engine.as_ref().unwrap().query("history", &json!({})).unwrap();
        assert_eq!(history["entries"][0]["author"], json!({ "kind": "agent", "name": "Probe" }));
    }

    #[test]
    fn the_default_agent_mode_applies_design_edits_without_a_proposal() {
        let (mut s, symbol) = opened("default-auto-apply");
        assert_eq!(s.doc.agent.mode, AgentMode::ApplyThenReview);
        let before = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.uuid == symbol).unwrap().pos.x;
        let answer = move_call(&mut s, symbol);
        let result = answer.try_recv().unwrap().unwrap();
        assert_eq!(result["applied"], true);
        assert!(s.agents.pending.is_none() && s.doc.agent.proposal.is_none());
        let after = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.uuid == symbol).unwrap().pos.x;
        assert_eq!(after, before + 2_540_000);
        assert_eq!(s.agents.run_card.as_ref().unwrap().steps, 1);
        s.undo_agent_run();
        let restored = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.uuid == symbol).unwrap().pos.x;
        assert_eq!(restored, before);
    }

    #[test]
    fn a_batch_preview_runs_beside_the_frame_and_answers_what_the_engine_answers() {
        let (mut s, symbol) = opened("batch-preview");
        let calls = json!([{ "command": "item.move", "args": { "ids": [symbol.to_string()], "dx": 2_540_000 } }]);
        let expected = s.engine.as_mut().unwrap().preview_batch(&serde_json::from_value::<Vec<Call>>(calls.clone()).unwrap()).unwrap();
        let (reply, answer) = channel();
        s.agent_call(1, "preview_batch", &json!({ "calls": calls }), reply);
        assert!(s.agents.running.is_some(), "the preview has its own thread");
        assert_eq!(answer.recv().unwrap().unwrap(), json!({ "diff": expected }));
        assert_eq!(s.engine.as_ref().unwrap().query("history", &json!({})).unwrap()["revision"], 0);
    }

    #[test]
    fn a_rejected_edit_changes_nothing() {
        let (mut s, symbol) = opened("rejected");
        let answer = move_call(&mut s, symbol);
        s.settle_proposal(false);
        assert_eq!(answer.recv().unwrap(), Err("the user rejected the proposal".to_string()));
        assert_eq!(s.engine.as_ref().unwrap().query("history", &json!({})).unwrap()["revision"], 0);
    }

    #[test]
    fn an_attached_agent_reads_renders_and_proposes_with_names() {
        let project = pic_programmer("names");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        let summary = ask(&mut s, "summary", json!({})).recv().unwrap().unwrap();
        assert!(summary["text"].as_str().unwrap().contains("parts: 63"), "{summary}");
        let picture = ask(&mut s, "render", json!({ "focus": "U1" })).recv().unwrap().unwrap();
        assert!(picture["png_base64"][0].as_str().unwrap().starts_with("iVBORw0KGgo"), "{}", picture["text"]);
        let answer = ask(&mut s, "edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }));
        assert!(s.agents.pending.is_some());
        s.settle_proposal(true);
        let edited = answer.recv().unwrap().unwrap();
        let text = edited["text"].as_str().unwrap();
        assert!(text.contains("applied: true") && text.contains("U1"), "{text}");
        let undone = ask(&mut s, "undo", json!({})).recv().unwrap().unwrap();
        assert!(undone["text"].as_str().unwrap().contains("revision"), "{undone}");
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    fn apply_mode(s: &mut State) {
        use crate::shell::terminal::launch::Home;
        let root = s.engine.as_ref().unwrap().design().dir.clone();
        s.agent_bar.home = Some(Home::in_folder(&root, Vec::new(), None));
        s.doc.agent.mode = AgentMode::ApplyThenReview;
    }

    fn wait_for_script(s: &mut State) {
        let started = std::time::Instant::now();
        while s.native.running() && s.agents.pending.is_none() {
            assert!(started.elapsed().as_secs() < 30);
            s.plugins_poll();
        }
    }

    fn move_step(s: &mut State) {
        let answer = ask(s, "edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }));
        let reply = answer.recv_timeout(std::time::Duration::from_secs(5)).unwrap().unwrap();
        assert!(reply["text"].as_str().unwrap().contains("applied: true"), "{reply}");
    }

    #[test]
    fn an_undo_run_takes_back_every_step_and_stops_at_a_persons_change() {
        let project = pic_programmer("run-undo");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        apply_mode(&mut s);
        let start = u1_x(&s);
        move_step(&mut s);
        move_step(&mut s);
        assert_eq!(u1_x(&s), start + 2_000_000);
        assert_eq!(s.agents.run_card.as_ref().unwrap().steps, 2);
        let engine = s.engine.as_mut().unwrap();
        let uuid = engine.design().board.as_ref().unwrap().1.footprints[engine.ax().names().part("U1").unwrap() as usize].uuid;
        engine.apply(Transaction { label: "user move".into(), author: Author::Human, calls: vec![Call { command: "item.move".into(), args: json!({ "ids": [uuid.to_string()], "dx": 5_000_000 }) }] }).unwrap();
        move_step(&mut s);
        assert_eq!(u1_x(&s), start + 8_000_000);
        s.undo_agent_run();
        assert_eq!(u1_x(&s), start + 7_000_000, "undo run took back only the step above the person's change");
        let card = s.agents.run_card.as_ref().expect("the card stays when undo run stops");
        assert_eq!(card.steps, 2);
        assert!(card.person_changed);
        assert!(s.ui.toasts.iter().any(|toast| toast.title == "Undo run stopped"), "{:?}", s.ui.toasts.iter().map(|toast| toast.title.as_str()).collect::<Vec<_>>());
        s.undo_agent_run();
        assert_eq!(u1_x(&s), start + 7_000_000);
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    #[test]
    fn auto_apply_saves_design_files_and_review_mode_keeps_save_approval() {
        let project = pic_programmer("run-save");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        apply_mode(&mut s);
        let board = project.with_extension("kicad_pcb");
        let before = std::fs::read(&board).unwrap();
        move_step(&mut s);
        assert_eq!(std::fs::read(&board).unwrap(), before, "an applied step wrote a file");
        s.doc.agent.mode = AgentMode::Review;
        let saved = ask(&mut s, "save", json!({}));
        assert!(s.agents.pending.is_some() && s.doc.agent.proposal.is_some(), "the agent's save is a proposal");
        assert_eq!(std::fs::read(&board).unwrap(), before, "the save wrote before the person accepted");
        s.settle_proposal(false);
        assert!(saved.recv().unwrap().is_err());
        assert_eq!(std::fs::read(&board).unwrap(), before);
        s.doc.agent.mode = AgentMode::ApplyThenReview;
        let saved = ask(&mut s, "save", json!({}));
        saved.try_recv().unwrap().unwrap();
        assert!(s.agents.pending.is_none() && s.doc.agent.proposal.is_none());
        assert_ne!(std::fs::read(&board).unwrap(), before, "the automatic save wrote the file");
        s.finish_autosave_for_test();
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    #[test]
    fn apply_then_review_refuses_what_the_level_refuses_before_applying() {
        let project = pic_programmer("run-level");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        s.agents.levels.insert(1, super::level::SessionLevel::asked(Some(kelvin_ax::access::Level::Read)));
        apply_mode(&mut s);
        let revision = s.engine.as_ref().unwrap().revision();
        let answer = ask(&mut s, "edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }));
        let refused = answer.try_recv().unwrap().expect_err("level read refuses the move");
        assert!(refused.contains("needs level design"), "{refused}");
        let code = "const u = kelvin.footprint('U1'); kelvin.apply('item.move', {ids:[u.id], dx:mm(1)})";
        let answer = ask(&mut s, "execute", json!({ "code": code }));
        wait_for_script(&mut s);
        let refused = answer.try_recv().unwrap().expect_err("read also refuses an edit in a script");
        assert!(refused.contains("needs level design"), "{refused}");
        assert_eq!(s.engine.as_ref().unwrap().revision(), revision);
        assert!(s.agents.run_card.is_none() && s.agents.pending.is_none());
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    #[test]
    fn forty_calls_need_one_decision_and_undo_run_leaves_kept_work_alone() {
        let project = pic_programmer("forty");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        apply_mode(&mut s);
        let start = u1_x(&s);
        move_step(&mut s);
        s.keep_agent_run();
        let code = "const u = kelvin.footprint('U1'); kelvin.apply('item.move', {ids:[u.id], dx:mm(1)}); return u.reference";
        let answer = ask(&mut s, "execute", json!({ "code": code, "why": "Move U1" }));
        wait_for_script(&mut s);
        assert!(s.agents.pending.is_none());
        answer.recv_timeout(std::time::Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!(u1_x(&s), start + 2_000_000);
        for _ in 1..40 {
            move_step(&mut s);
        }
        assert_eq!(u1_x(&s), start + 41_000_000);
        assert_eq!(s.agents.run_card.as_ref().unwrap().steps, 40);
        use crate::shell::keymap::Action;
        s.run(Action::StopAgent);
        let after_stop = ask(&mut s, "edit", json!({ "calls": [{ "command": "item.move", "args": { "ids": ["pcb:U1"], "dx": "1mm" } }] }));
        assert!(after_stop.try_recv().unwrap().unwrap_err().contains("stopped"));
        assert_eq!(u1_x(&s), start + 41_000_000);
        s.run(Action::UndoAgentRun);
        assert_eq!(u1_x(&s), start + 1_000_000);
        assert!(s.agents.run_card.is_none());
        s.engine.as_mut().unwrap().redo().unwrap();
        assert_eq!(u1_x(&s), start + 41_000_000);
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

    #[test]
    fn an_execute_that_writes_a_file_stays_a_proposal_in_apply_then_review() {
        let project = pic_programmer("run-export");
        let mut s = State::blank();
        s.install(open::open(&project, s.look(), None).unwrap());
        s.agents.sessions.push((1, "Probe".into(), 0.0));
        apply_mode(&mut s);
        let start = u1_x(&s);
        let file = project.with_file_name("review.html");
        let code = "kelvin.export.ibom({file:'review.html'}); kelvin.apply('item.move', {ids: ['U1'], dx: mm(1)}); return 1;";
        let answer = ask(&mut s, "execute", json!({ "code": code }));
        wait_for_script(&mut s);
        assert!(s.agents.pending.is_some(), "{:?}", answer.try_recv());
        assert!(!file.exists(), "the export ran before approval");
        s.settle_proposal(false);
        assert!(answer.recv_timeout(std::time::Duration::from_secs(5)).unwrap().is_err());
        assert!(!file.exists());
        assert_eq!(u1_x(&s), start);
        std::fs::remove_dir_all(project.parent().unwrap()).unwrap();
    }

#[test]
fn retiring_a_terminal_run_withdraws_its_proposal_and_denies_reconnect() {
    let mut state = State::blank();
    let run = "terminal-under-test";
    state.register_terminal_run(run);
    state.agents.queue(Event::Connected { session: 23, name: "Shell".into(), run: Some(run.into()), level: None });
    state.agents.queue(Event::Connected { session: 24, name: "Other agent".into(), run: None, level: None });
    state.agent_events();
    let (reply, answer) = channel();
    state.propose_write(23, "Save".into());
    state.agents.pending.as_mut().unwrap().reply = Some(reply);
    state.retire_terminal_run(run);
    assert!(state.agents.pending.is_none());
    assert!(state.doc.agent.proposal.is_none());
    assert!(answer.try_recv().unwrap().unwrap_err().contains("proposal was dropped"));
    state.agents.queue(Event::Connected { session: 25, name: "Shell".into(), run: Some(run.into()), level: None });
    state.agent_events();
    assert_eq!(state.agents.sessions.iter().map(|s| s.0).collect::<Vec<_>>(), [24]);
}
