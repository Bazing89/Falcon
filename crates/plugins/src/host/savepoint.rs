use super::{DraftMark, Engine, HostState};

pub(crate) struct Savepoint {
    draft: DraftMark,
    reports: usize,
    pours: usize,
    routes: usize,
    build_failed: bool,
}

impl HostState {
    pub(crate) fn savepoint(&self) -> Savepoint {
        Savepoint {
            draft: self.draft.mark(),
            reports: self.reports.len(),
            pours: self.refilled.len(),
            routes: self.outputs.autoroute.len(),
            build_failed: self.outputs.build_failure.is_some(),
        }
    }

    pub(crate) fn rewind(&mut self, engine: &mut Engine, mark: Savepoint) {
        engine.rewind_draft(&mut self.draft, mark.draft);
        self.reports.truncate(mark.reports);
        self.refilled.truncate(mark.pours);
        self.outputs.autoroute.truncate(mark.routes);
        if !mark.build_failed {
            self.outputs.build_failure = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Mode;
    use crate::tests::{engine, go, value};

    #[test]
    fn a_rejected_attempt_cannot_hide_an_earlier_move_by_replacing_its_checkpoint() {
        let mut engine = engine("attempt-checkpoint");
        let script = r#"
falcon.checkpoint("before");
falcon.apply("item.move", {ids:["R1"], dx:mm(1)});
falcon.attempt(() => {
    falcon.checkpoint("before");
    falcon.attempt(() => falcon.checkpoint("discarded"));
    return false;
});
const missing = falcon.attempt(() => falcon.changes("discarded"));
falcon.attempt(() => falcon.checkpoint("after"));
return [falcon.changes("before").differences, missing.ok, falcon.changes("after").differences];
"#;
        assert_eq!(value(go(&mut engine, script, Mode::Apply)), json!([1, false, 0]));
        let mut names = engine.checkpoint_names().collect::<Vec<_>>();
        names.sort_unstable();
        assert_eq!(names, ["after", "before"]);
        let read = "return ['before','after'].map(name => falcon.changes(name).differences)";
        assert_eq!(value(go(&mut engine, read, Mode::Apply)), json!([1, 0]));
    }

    #[test]
    fn a_checkpoint_made_after_a_savepoint_does_not_survive_a_thrown_edit() {
        let mut engine = engine("checkpoint-throw");
        let script = r#"
const result = falcon.attempt(() => {
    falcon.checkpoint("at-start");
    falcon.apply("item.move", {ids:["R1"], dx:mm(3)});
    falcon.checkpoint("moved");
    falcon.apply("item.delete", {ids:["missing-item"]});
});
return [result.ok, toMm(falcon.footprint("R1").x)];
"#;
        assert_eq!(value(go(&mut engine, script, Mode::Apply)), json!([false, 110.13]));
        assert_eq!(engine.checkpoint_names().count(), 0);
        assert_eq!(engine.undo_depth(), 0);
    }
}
