mod review;
pub mod scenes;

use rune::{El, col, row};

use super::{State, frame};
use crate::theme::space;

pub(crate) use super::terminal::launch as agents;
#[cfg(test)]
pub(crate) use agents::Home;
pub use review::preview_hidden;

pub const LIFT: f32 = frame::ABOVE_PALETTE;
pub const WIDTH: f32 = 640.0;

#[derive(Default)]
pub struct Review {
    pub edit_at: usize,
    pub preview_off: Option<u64>,
    pub home: Option<agents::Home>,
    details: bool,
}

pub fn occupies_palette(s: &State) -> bool {
    s.doc.agent.proposal.is_some()
}

pub fn covered_below(s: &State) -> f32 {
    if occupies_palette(s) {
        space::CONTROL + space::EDGE
    } else {
        0.0
    }
}

fn waiting(s: &State) -> bool {
    s.agents
        .pending
        .as_ref()
        .is_some_and(|pending| s.terminal_run_of(pending.session).is_some())
}

pub(super) fn poll(s: &mut State) -> bool {
    if s.doc.agent.proposal.is_none() {
        s.agent_bar.details = false;
        s.agent_bar.edit_at = 0;
        s.agent_bar.preview_off = None;
    }
    false
}

pub(super) fn layer(s: &State, frame: &frame::Frame, notices: Option<[f32; 2]>) -> Vec<El> {
    let [_, _, pane_w, pane_h] = frame.focus_rect(s);
    let width = if super::view_strip::corners_shown(s, frame) && pane_w >= 480.0 {
        super::view_strip::palette_room(s, frame).min(WIDTH)
    } else {
        (pane_w - 2.0 * space::EDGE).clamp(0.0, WIDTH)
    };
    let room = (pane_h - frame::ABOVE_PALETTE - 2.0 * space::EDGE - space::BUTTON_GAP).max(0.0);
    let proposal = occupies_palette(s).then(|| {
        let stack = col()
            .key("proposal-review")
            .w(width)
            .gap(space::BUTTON_GAP)
            .tab_index(2)
            .children(
                s.agent_bar
                    .details
                    .then(|| review::details(s, width, room))
                    .flatten(),
            )
            .child(review::bar_row(s, width, width < review::COMPACT_BELOW));
        frame.pin_in_focus(
            s,
            row()
                .key("proposal-review-row")
                .justify_center()
                .child(stack),
            None,
            Some(0.0),
            Some(frame::PALETTE_BOTTOM),
            Some(0.0),
        )
    });
    proposal
        .into_iter()
        .chain(super::agent::agent_run_card(s, frame, notices))
        .collect()
}
