use falcon_engine::core::describe;
use rune::{Cursor, El, Icon, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::super::State;
use super::super::attach::Pending;
use super::super::chrome::Cut;
use super::super::ghost_diff::fields::Edit;
use super::super::ghost_diff::{Drc, Ghost};
use super::super::icons;
use super::super::keymap::Action;
use super::super::plugins::Change;
use super::super::terminal::launch::Like;
use super::waiting;
use crate::theme::{Colors, motion, radius, space, text as ty};
use super::super::chrome::{Weight, button_caps, button_caps_if, surface};
use crate::connect_agents::marks;

pub(super) const DETAILS_W: f32 = 480.0;
const DETAILS_CHROME: f32 = 170.0;
const DETAILS_MAX_H: f32 = 320.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Edits,
    Plugin,
    Operation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Quiet,
    Warn,
    Bad,
}

pub(super) fn kind(s: &State) -> Kind {
    match s.agents.pending.as_ref().map(|pending| &pending.change) {
        Some(Change::Parked(_)) => Kind::Plugin,
        Some(Change::File(..) | Change::Write) => Kind::Operation,
        _ => Kind::Edits,
    }
}

pub(super) fn like_named(name: &str) -> Option<Like> {
    let lower = name.to_lowercase();
    Like::ALL.into_iter().find(|like| lower.contains(&like.shown().to_lowercase()))
}

pub(super) fn edit_lines(s: &State) -> Vec<String> {
    let Some(proposal) = s.doc.agent.proposal.as_ref() else { return Vec::new() };
    match s.agents.pending.as_ref().map(|pending| (&pending.change, &pending.asked)) {
        Some((Change::Calls(calls), asked)) => {
            let shown = if asked.len() == calls.len() { asked } else { calls };
            shown.iter().map(|call| describe(std::slice::from_ref(call))).collect()
        }
        _ => proposal.commands.clone(),
    }
}

fn preview_key(pending: &Pending) -> u64 {
    pending.revision.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ pending.session
}

pub fn preview_hidden(s: &State) -> bool {
    s.agents.pending.as_ref().is_some_and(|pending| s.agent_bar.preview_off == Some(preview_key(pending)))
}

fn toggle_preview(s: &mut State) {
    let Some(key) = s.agents.pending.as_ref().map(preview_key) else { return };
    s.agent_bar.preview_off = if s.agent_bar.preview_off == Some(key) { None } else { Some(key) };
}

fn previewable(s: &State) -> bool {
    kind(s) == Kind::Edits && !s.proposal_stale() && (s.agents.ghost.as_ref().is_some_and(|ghost| !ghost.draws_nothing()) || s.agents.pending.as_ref().is_some_and(|pending| pending.bounds.is_some()))
}

fn check(s: &State) -> Option<(String, Tone)> {
    if kind(s) != Kind::Edits || s.proposal_stale() {
        return None;
    }
    let Some(ghost) = s.agents.ghost.as_ref() else {
        return (s.agents.ghost_job.is_some() || s.agents.proposing.is_some()).then(|| ("Previewing\u{2026}".to_owned(), Tone::Quiet));
    };
    if s.engine.as_ref().is_some_and(|engine| engine.revision() != ghost.revision) {
        return Some(("Updating the preview\u{2026}".to_owned(), Tone::Warn));
    }
    Some(match &ghost.drc {
        Drc::Checking => ("Checking\u{2026}".to_owned(), Tone::Quiet),
        Drc::Delta { new, .. } if !new.is_empty() => (format!("{} new violation{}", new.len(), if new.len() == 1 { "" } else { "s" }), Tone::Bad),
        Drc::Delta { cleared, .. } if !cleared.is_empty() => (format!("{} cleared", cleared.len()), Tone::Quiet),
        Drc::Delta { .. } => ("No new violations".to_owned(), Tone::Quiet),
        Drc::Unavailable(_) => ("Check did not run".to_owned(), Tone::Warn),
        Drc::NotRun => ("Not checked".to_owned(), Tone::Warn),
    })
}

fn tone_color(c: &Colors, tone: Tone) -> rune::Color {
    match tone {
        Tone::Quiet => c.ink_muted,
        Tone::Warn => c.warning,
        Tone::Bad => c.error,
    }
}

fn stale_words(s: &State) -> Option<String> {
    s.agents.ghost.as_ref().and_then(|ghost| ghost.stale.as_ref()).filter(|_| s.proposal_stale()).map(|reason| format!("No longer applies: {reason}"))
}

pub(super) fn bar_row(s: &State, width: f32, compact: bool) -> El {
    let c = &s.theme.c;
    let Some(proposal) = s.doc.agent.proposal.as_ref() else { return pill(c, "proposal-bar", width) };
    let stale = stale_words(s);
    let operation = kind(s) == Kind::Operation;
    let count = edit_lines(s).len();
    let words = stale.clone().unwrap_or_else(|| proposal.title.clone());
    let status = check(s);
    let hidden = preview_hidden(s);
    let label = format!("Proposal from {}: {words}. Show details", proposal.author);
    let summary = soft(c, "agent-summary", label)
        .grow(1.0)
        .min_w(0.0)
        .px(8.0)
        .gap(8.0)
        .child(Cut::Tail.text(words.clone()).key("agent-summary-text").font(ty::BODY_MEDIUM).color(if stale.is_some() { c.error } else { c.ink }).max_lines(1).grow(1.0).min_w(0.0).help(words))
        .children((count > 1 && !compact).then(|| text(format!("{count} edits")).font(ty::LABEL).color(c.ink_muted).max_lines(1)))
        .children(status.map(|(words, tone)| {
            let color = tone_color(c, tone);
            let short = if compact && tone == Tone::Bad {
                words.split_whitespace().next().map(|count| format!("{count} new"))
            } else {
                (!compact).then(|| words.clone())
            };
            row().key("agent-check").gap(4.0).items_center()
                .child(el().size(6.0, 6.0).radius(radius::FULL).fill(color).a11y_hidden())
                .children(short.map(|label| text(label).font(ty::LABEL).color(color).max_lines(1)))
                .label(words.clone()).help(words)
        }))
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(c.ink_muted))
        .on_press(|s: &mut State| s.agent_bar.details = !s.agent_bar.details);
    let eye = previewable(s).then(|| {
        soft(c, "agent-preview", if hidden { "Show the change on the design" } else { "Hide the change on the design" })
            .w(SEG_H)
            .justify_center()
            .help(if hidden { "Show the change on the design" } else { "Hide the change on the design" })
            .child(icon(if hidden { &glyphs::EYE_OFF } else { &glyphs::EYE }, 16.0).color(if hidden { c.ink_muted } else { c.ink }))
            .on_press(toggle_preview)
    });
    let reject = action_button(s, "agent-reject", if stale.is_some() { "Dismiss" } else if operation { "Don't allow" } else { "Reject" }, Action::RejectProposal, false, compact);
    let accept = action_button_if(s, "agent-accept", if operation { "Allow" } else { "Accept" }, Action::AcceptProposal, true, compact, stale.is_none());
    let stop = (waiting(s) && !compact).then(|| action_button(s, "agent-stop-run", "Stop", Action::StopAgent, false, true));
    let mark = el().w(SEG_H).h(SEG_H).items_center().justify_center().a11y_hidden().child(mark_icon(c, like_named(&proposal.author), 16.0));
    pill(c, "proposal-bar", width).child(row().gap(4.0).items_center().h(SEG_H).child(mark).child(divider(c)).child(summary).children(eye).children(stop).child(reject).child(accept))
}

fn note(s: &State, count: usize) -> String {
    match kind(s) {
        Kind::Edits if count > 1 => format!("Accept applies all {count} edits together. Undo reverts them in one step."),
        Kind::Edits => "You can undo this edit.".to_owned(),
        Kind::Plugin => "Accept applies everything this plugin changed as one step.".to_owned(),
        Kind::Operation => "Allow runs this operation once.".to_owned(),
    }
}

fn step_button(c: &Colors, key: &'static str, label: &'static str, glyph: &'static rune::Icon, delta: isize, count: usize) -> El {
    soft(c, key, label).w(SEG_H).justify_center().help(label).child(icon(glyph, 14.0).color(c.ink_muted)).on_press(move |s: &mut State| {
        let at = s.agent_bar.edit_at as isize + delta;
        s.agent_bar.edit_at = at.rem_euclid(count as isize) as usize;
    })
}

fn field_rows(c: &Colors, ghost: &Ghost, at: usize, count: usize) -> Vec<El> {
    let owned = if count > 1 { ghost.owners.as_ref().filter(|owners| owners.len() == count).and_then(|owners| owners.get(at)) } else { None };
    let reliable = count < 2 || owned.is_some();
    let shown: Vec<&Edit> = ghost.fields.iter().filter(|edit| owned.is_none_or(|owned| owned.contains(&edit.id))).collect();
    if shown.is_empty() {
        return Vec::new();
    }
    let mut out = vec![text(if reliable { "Field changes" } else { "Field changes in this proposal" }).key("proposal-fields").font(ty::LABEL_STRONG).color(c.ink).px(8.0).pt(4.0)];
    for (index, edit) in shown.iter().enumerate() {
        out.push(text(edit.label.clone()).key(format!("proposal-field-{index}")).font(ty::LABEL).color(c.ink_muted).px(8.0));
        for (at, row_edit) in edit.rows.iter().enumerate() {
            out.push(
                row()
                    .key(format!("proposal-field-{index}-{at}"))
                    .gap(crate::theme::step::S1H)
                    .items_start()
                    .px(8.0)
                    .label(format!("{}: {} to {}", row_edit.name, row_edit.before, row_edit.after))
                    .child(text(row_edit.name.clone()).font(ty::LABEL).color(c.ink_muted).wrap().w(112.0).min_w(112.0))
                    .child(text(row_edit.before.clone()).font(ty::MONO).color(c.ink_muted).wrap().grow(1.0).min_w(0.0))
                    .child(text("\u{2192}").font(ty::LABEL).color(c.ink_muted))
                    .child(text(row_edit.after.clone()).font(ty::MONO).color(c.ink).wrap().grow(1.0).min_w(0.0)),
            );
        }
    }
    out
}

pub(super) fn details(s: &State, width: f32, room: f32) -> Option<El> {
    let c = &s.theme.c;
    let proposal = s.doc.agent.proposal.as_ref()?;
    let lines = edit_lines(s);
    let count = lines.len();
    let at = s.agent_bar.edit_at.min(count.saturating_sub(1));
    let stale = stale_words(s);
    let ghost = s.agents.ghost.as_ref();
    let status = stale.clone().or_else(|| match (kind(s), ghost) {
        (Kind::Edits, Some(ghost)) if s.engine.as_ref().is_some_and(|engine| engine.revision() != ghost.revision) => Some("Updating the preview\u{2026}".to_owned()),
        (Kind::Edits, Some(ghost)) => Some(ghost.words().unwrap_or_else(|| "DRC near the change: not checked".to_owned())),
        _ => None,
    });
    let files = match s.agents.pending.as_ref().map(|pending| &pending.change) {
        Some(Change::Calls(_)) | None => proposal.files.min(count),
        _ => count,
    };
    let mut body = col().key("proposal-lines").gap(crate::theme::step::HALF).max_h((room - DETAILS_CHROME).clamp(96.0, DETAILS_MAX_H)).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(18.0).focusable(true).role("region").label("Proposed changes and new violations");
    for (index, line) in lines.iter().enumerate() {
        let chosen = count > 1 && index == at;
        let words = if index < files { text(line.clone()).font(ty::MONO).color(c.ink).wrap() } else { text(line.clone()).font(ty::LABEL).color(c.ink).wrap() };
        let entry = row().key(format!("agent-edit-{index}")).gap(8.0).items_start().px(8.0).py(4.0).radius(radius::ROW).fill(if chosen { c.selected_wash } else { c.panel.alpha(0.0) }).children((count > 1).then(|| text(format!("{}", index + 1)).font(ty::FIGURE).color(c.ink_muted).w(18.0).min_w(18.0))).child(words.grow(1.0).min_w(0.0));
        body = body.child(if count > 1 { entry.hover(c.hover).press(c.pressed).focusable(true).role("button").label(format!("Edit {} of {count}: {line}", index + 1)).on_press(move |s: &mut State| s.agent_bar.edit_at = index) } else { entry });
    }
    if let (Some(ghost), None) = (ghost, stale.as_ref()) {
        if s.engine.as_ref().is_some_and(|engine| engine.revision() == ghost.revision) {
            body = body.children(field_rows(c, ghost, at, count));
            if let Drc::Delta { new, .. } = &ghost.drc {
                for (index, finding) in new.iter().enumerate() {
                    body = body.child(text(finding.clone()).key(format!("proposal-risk-{index}")).font(ty::LABEL).color(c.error).wrap().px(8.0));
                }
            }
        }
    }
    let nothing = stale.is_none() && !previewable(s) && ghost.is_none_or(|ghost| ghost.fields.is_empty()) && kind(s) == Kind::Edits && s.agents.ghost_job.is_none() && s.agents.proposing.is_none();
    let author = format!("Proposal from {}", proposal.author);
    let head = row()
        .gap(8.0)
        .items_center()
        .px(8.0)
        .pt(4.0)
        .child(mark_icon(c, like_named(&proposal.author), 14.0))
        .child(Cut::Tail.text(author.clone()).font(ty::LABEL).color(c.ink_muted).max_lines(1).grow(1.0).min_w(0.0))
        .children((count > 1).then(|| step_button(c, "agent-edit-prev", "Previous edit", &icons::BACK, -1, count)))
        .children((count > 1).then(|| text(format!("{} of {count}", at + 1)).font(ty::FIGURE).color(c.ink_muted)))
        .children((count > 1).then(|| step_button(c, "agent-edit-next", "Next edit", &icons::FORWARD, 1, count)));
    let stopping = waiting(s) && width < COMPACT_BELOW;
    Some(
        card(c, "proposal", width.min(DETAILS_W))
            .w(width.min(DETAILS_W))
            .pb(4.0)
            .role("region")
            .label(author)
            .child(head)
            .child(text(proposal.summary.clone()).font(ty::LABEL).color(c.ink_muted).wrap().px(8.0))
            .children(status.map(|words| text(words).key("proposal-status").font(ty::LABEL_STRONG).color(if stale.is_some() { c.error } else { c.ink }).wrap().px(8.0).py(crate::theme::step::HALF)))
            .child(body)
            .children(nothing.then(|| text("No preview for this change. The list is what will be written.").font(ty::LABEL).color(c.ink_muted).wrap().px(8.0)))
            .child(text(note(s, count)).font(ty::LABEL).color(c.ink_muted).wrap().px(8.0).py(crate::theme::step::HALF))
            .children(stopping.then(|| row().px(8.0).pb(4.0).child(spacer()).child(action_button(s, "agent-stop-run", "Stop agent", Action::StopAgent, false, false)))),
    )
}

const SEG_H: f32 = space::ICON_BUTTON;
pub(super) const COMPACT_BELOW: f32 = 520.0;

fn mark_of(like: Option<Like>) -> &'static Icon {
    like.map_or(&glyphs::SPARKLE, marks::of_like)
}

fn mark_icon(c: &Colors, like: Option<Like>, size: f32) -> El {
    icon(mark_of(like), size).color(if like.is_some() { c.accent } else { c.ink_muted })
}

fn pill(c: &Colors, key: &'static str, width: f32) -> El {
    surface(c).key(key).w(width).min_w(0.0).shrink().padding(4.0).radius(radius::FULL).transition(motion::at_once()).role("region").label("Review agent proposal")
}

fn divider(c: &Colors) -> El {
    el().w(1.0).h(space::DIVIDER_H).mx(crate::theme::step::HALF).fill(c.rule).a11y_hidden()
}

fn soft(c: &Colors, key: impl Into<String>, label: impl Into<String>) -> El {
    row().key(key.into()).h(SEG_H).items_center().radius(radius::FULL).hover(c.hover).press(c.pressed).cursor(Cursor::Pointer).focusable(true).role("button").label(label.into())
}

fn action_button(s: &State, key: &str, label: &str, action: Action, primary: bool, compact: bool) -> El {
    let caps = if compact { Vec::new() } else { s.keymap.caps(action) };
    button_caps(&s.theme.kit, &s.theme.c, key, label, caps, Weight::of(primary)).on_press(move |s: &mut State| s.run(action))
}

fn action_button_if(s: &State, key: &str, label: &str, action: Action, primary: bool, compact: bool, enabled: bool) -> El {
    let caps = if compact { Vec::new() } else { s.keymap.caps(action) };
    let button = button_caps_if(&s.theme.kit, &s.theme.c, key, label, caps, Weight::of(primary), enabled);
    if enabled { button.on_press(move |s: &mut State| s.run(action)) } else { button }
}

fn card(c: &Colors, key: &'static str, width: f32) -> El {
    surface(c).key(key).w(width).min_w(0.0).padding(4.0).gap(crate::theme::step::HALF).radius(radius::PANEL).transition(motion::rise(motion::MODERATE, motion::MODERATE_EXIT, -6.0))
}

