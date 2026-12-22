// Port of KiCad 10.0.8 pcbnew/autorouter/autoplace_tool.cpp (AUTOPLACE_TOOL::autoplaceSelected, autoplaceOffboard): the two actions of the Place menu. The placer runs on its own copy of the board while a progress panel with an abort button shows its progress; the positions then go to the board in one step.

use std::sync::{Arc, Mutex};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use falcon_engine::core::{AutoplaceOutcome, Call, Stamp};
use falcon_engine::core::ar_autoplacer::{AutoplaceHooks, Placement, RefreshCallback};
use falcon_engine::geom::V2;
use falcon_engine::kiid::Kiid;
use falcon_engine::pcb::item_bbox::footprint_bbox;
use falcon_engine::progress_reporter::ProgressReporter;
use rune::{El, LineCap, Shape, Tx, canvas, text};
use rune_kit::{Button, ButtonVariant, ControlSize};
use serde_json::json;

use super::chrome::surface;
use super::keymap::Action;
use super::tools::{editor, screen};
use super::{State, View};
use crate::theme::{kit, text as ty};
use crate::shell::feedback::Kind;

const REPAINT: Duration = Duration::from_millis(100);
const TITLE: &str = "Autoplace Footprints";

pub struct Running {
    progress: Arc<ProgressReporter>,
    moved: Arc<Mutex<Vec<(Kiid, V2)>>>,
    result: Receiver<Result<AutoplaceOutcome, String>>,
    of: Stamp,
    total: u64,
    started: Instant,
}

impl Running {
    fn moved(&self) -> std::sync::MutexGuard<'_, Vec<(Kiid, V2)>> {
        self.moved.lock().expect("the list of moved footprints is not poisoned")
    }
}

impl State {
    pub(super) fn autoplace(&mut self, selected: bool) {
        if self.ui.view != View::Board || self.autoplace_run.is_some() {
            return;
        }
        let ids: Vec<Kiid> = self.shown_selection();
        let Some(engine) = self.engine.as_ref() else { return };
        let stamp = engine.stamp();
        let job = match engine.autoplace_job(selected.then_some(ids.as_slice()), false) {
            Ok(job) => job,
            Err(error) => {
                self.say(Kind::Refusal { near: None }, TITLE, self.refusal_words(&error));
                return;
            }
        };
        let total = if selected { ids.len() } else { self.engine.as_ref().map_or(0, |engine| engine.design().pcb().footprints.len()) } as u64;
        let progress = Arc::new(ProgressReporter::new(1));
        let moved = Arc::new(Mutex::new(Vec::new()));
        let waker = self.waker.clone();
        let refresh: RefreshCallback = {
            let (moved, waker) = (moved.clone(), waker.clone());
            Arc::new(move |placement: Option<&Placement>| {
                let mut moved = moved.lock().expect("the list of moved footprints is not poisoned");
                match placement {
                    Some(placement) => moved.push((placement.footprint, placement.position)),
                    None => moved.clear(),
                }
                if let Some(waker) = &waker {
                    waker();
                }
            })
        };
        let hooks = AutoplaceHooks { progress: Some(progress.clone()), refresh: Some(refresh) };
        let (send, result) = channel();
        std::thread::Builder::new()
            .name("falcon-autoplace".into())
            .spawn(move || {
                let _ = send.send(job.run(hooks).map_err(|error| error.to_string()));
                if let Some(waker) = waker {
                    waker();
                }
            })
            .expect("the autoplace thread starts");
        self.autoplace_run = Some(Running { progress, moved, result, of: stamp, total, started: Instant::now() });
        if rune::is_headless() {
            self.wait_for_autoplace();
        }
    }

    pub(super) fn cancel_autoplace(&mut self) {
        if let Some(running) = &self.autoplace_run {
            running.progress.cancel();
        }
    }

    pub(super) fn wait_for_autoplace(&mut self) {
        let Some(running) = self.autoplace_run.take() else { return };
        let result = running.result.recv().unwrap_or_else(|_| Err("The autoplacer stopped before it finished.".into()));
        self.finish_autoplace(result, &running.of);
    }

    pub(super) fn take_autoplace(&mut self, tx: &mut Tx) -> bool {
        let Some(running) = &self.autoplace_run else { return false };
        let result = match running.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                tx.wake_after(REPAINT);
                return true;
            }
            Err(TryRecvError::Disconnected) => Err("The autoplacer stopped before it finished.".into()),
        };
        let of = running.of.clone();
        self.autoplace_run = None;
        self.finish_autoplace(result, &of);
        true
    }

    fn finish_autoplace(&mut self, result: Result<AutoplaceOutcome, String>, of: &Stamp) {
        match result {
            Err(message) => self.say(Kind::Refusal { near: None }, TITLE, message),
            Ok(AutoplaceOutcome::Cancelled) => self.say(Kind::Info, TITLE, "Autoplacing was canceled. Nothing moved."),
            Ok(AutoplaceOutcome::Placed(_)) if self.engine.as_ref().is_none_or(|engine| engine.stamp() != *of) => {
                self.say(Kind::Refusal { near: None }, "Not placed", "The board changed while the autoplacer ran, so nothing moved. Run it again.");
            }
            Ok(AutoplaceOutcome::Placed(placements)) => {
                let list: Vec<_> = placements.iter().map(|placement| json!({ "id": placement.footprint.to_string(), "at": [placement.position.x, placement.position.y] })).collect();
                if let Err(error) = self.engine_apply(Call { command: "board.place_footprints".into(), args: json!({ "placements": list }) }) {
                    self.say(Kind::Refusal { near: None }, TITLE, error);
                    return;
                }
                self.say(Kind::HiddenEdit { undo: true }, TITLE, format!("{} footprints placed.", placements.len()));
            }
        }
    }
}

impl Running {
    pub(super) fn cancel(&self) {
        self.progress.cancel();
    }
}

pub(super) fn panel(s: &State) -> Option<El> {
    let running = s.autoplace_run.as_ref()?;
    let c = &s.theme.c;
    let k = kit(c);
    let message = running.progress.message();
    let canceling = running.progress.is_cancelled();
    let cancel = Button::new(if canceling { "Canceling\u{2026}" } else { "Cancel" })
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Regular)
        .disabled(canceling)
        .on_press(|s: &mut State| s.run(Action::CancelAutoplace))
        .build(&k)
        .key("autoplace-cancel");
    let placed = running.moved().len() as u64;
    let count = (running.total > 0).then(|| (placed.min(running.total), running.total));
    let fraction = count.and_then(|(done, total)| (total > 0).then_some(done as f32 / total as f32)).or_else(|| running.progress.fraction().map(|at| at as f32));
    Some(
        surface(c)
            .key("autoplace-progress")
            .w(320.0)
            .px(16.0)
            .pt(12.0)
            .pb(12.0)
            .gap(6.0)
            .child(super::progress::progress_row(c, "Autoplacing footprints", count, fraction, Some(running.started.elapsed()), Some(cancel)))
            .children((!message.is_empty()).then(|| text(message).font(ty::LABEL).color(c.ink_muted).wrap())),
    )
}

pub(super) fn progress_scene(s: &mut State) {
    let progress = Arc::new(ProgressReporter::new(1));
    progress.report("Autoplacing R12");
    progress.set_current_progress(0.4);
    let (_keep, result) = channel();
    std::mem::forget(_keep);
    let Some(stamp) = s.engine.as_ref().map(|engine| engine.stamp()) else { return };
    let moved = Arc::new(Mutex::new(Vec::new()));
    let mut total = 0;
    if let Some(engine) = s.engine.as_ref() {
        let footprints = &engine.design().pcb().footprints;
        total = footprints.len() as u64;
        let shifted: Vec<(Kiid, V2)> = footprints.iter().step_by(3).take(10).map(|footprint| (footprint.uuid, footprint.pos + V2::new(6_000_000, 4_000_000))).collect();
        *moved.lock().expect("the list is not poisoned") = shifted;
    }
    s.autoplace_run = Some(Running { progress, moved, result, of: stamp, total, started: Instant::now() });
}

pub(super) fn overlay(s: &State) -> Vec<El> {
    let Some(running) = s.autoplace_run.as_ref() else { return Vec::new() };
    let Some(engine) = s.engine.as_ref() else { return Vec::new() };
    let board = engine.design().pcb();
    let moved = running.moved().clone();
    let mut shape = Shape::new();
    for (id, position) in moved {
        let Some(footprint) = board.footprints.iter().find(|footprint| footprint.uuid == id) else { continue };
        let Some(bbox) = footprint_bbox(board, footprint, false) else { continue };
        let delta = position - footprint.pos;
        let corner = |x: i32, y: i32| screen(s, editor(s).mirror(s, V2::new(x, y) + delta));
        let outline = vec![corner(bbox.left(), bbox.top()), corner(bbox.right(), bbox.top()), corner(bbox.right(), bbox.bottom()), corner(bbox.left(), bbox.bottom())];
        shape = shape.stroke_with(outline, true, 1.5, LineCap::Butt, s.theme.c.accent);
    }
    vec![canvas(shape).key("autoplace-moved").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::super::plot_board_tests::board_copy;
    use super::{AutoplaceOutcome, Call, Placement, ProgressReporter, Running, V2, json};

    #[test]
    fn a_stale_autoplace_result_is_refused_and_the_moved_footprint_stays() {
        let (directory, mut s) = board_copy("autoplace-stale");
        let (target, before) = {
            let footprint = &s.engine.as_ref().unwrap().design().pcb().footprints[0];
            (footprint.uuid, footprint.pos)
        };
        let stamp = s.engine.as_ref().unwrap().stamp();
        let (send, result) = channel();
        let progress = std::sync::Arc::new(ProgressReporter::new(1));
        let moved = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        s.autoplace_run = Some(Running { progress, moved, result, of: stamp, total: 1, started: std::time::Instant::now() });
        s.engine
            .as_mut()
            .unwrap()
            .apply_batch(&[Call { command: "item.move".into(), args: json!({ "ids": [target.to_string()], "dx": 1_270_000 }) }])
            .unwrap();
        let moved_to = before + V2::new(1_270_000, 0);
        send.send(Ok(AutoplaceOutcome::Placed(vec![Placement { footprint: target, position: before + V2::new(10_000_000, 0) }]))).unwrap();
        s.wait_for_autoplace();
        let after = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|footprint| footprint.uuid == target).unwrap().pos;
        assert_eq!(after, moved_to, "the footprint stays where the user put it");
        assert!(
            s.ui.toasts.iter().any(|toast| toast.title == "Not placed" && toast.detail.contains("board changed")),
            "the toast refuses the stale result: {:?}",
            s.ui.toasts.iter().map(|toast| (toast.title.clone(), toast.detail.clone())).collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(&directory);
    }
}
