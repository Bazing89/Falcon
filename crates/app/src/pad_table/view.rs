// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_fp_edit_pad_table_base.cpp: the summary, the grid of pads and the buttons of the dialog in Falcon's look.

use crate::shell::chrome::Cut;
use std::borrow::Cow;

use rune::{Cursor, El, GrowthSpec, Key, KeyEvent, Tx, col, el, row, spacer, text, text_input};
use super::{COLUMNS, Kind, NUMBER, PadTable, cell_key, row_key, table};
use crate::shell::State;
use crate::shell::dialog_shell;
use crate::shell::model::typed_text;
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 1200.0;
const HEIGHT: f32 = 620.0;
const SUMMARY_H: f32 = 44.0;
const ROW_H: f32 = 28.0;
const GRID_HEAD_H: f32 = 30.0;
pub(super) const EDIT: &str = "pads-cell-edit";
const WIDTHS: [Option<f32>; 11] = [
    Some(72.0),
    Some(112.0),
    Some(168.0),
    Some(92.0),
    Some(92.0),
    Some(84.0),
    Some(84.0),
    Some(84.0),
    Some(84.0),
    Some(140.0),
    Some(132.0),
];

fn total_width() -> f32 {
    WIDTHS.iter().map(|width| width.unwrap_or(120.0)).sum::<f32>() + 16.0
}

fn sized(e: El, column: usize) -> El {
    match WIDTHS[column] {
        Some(w) => e.w(w).shrink(),
        None => e.grow(1.0).min_w(120.0),
    }
}

pub(crate) fn cell_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Up => s.pad_table_step(-1, 0, tx),
        Key::Down => s.pad_table_step(1, 0, tx),
        Key::Left => s.pad_table_step(0, -1, tx),
        Key::Right => s.pad_table_step(0, 1, tx),
        Key::Enter | Key::Function(2) => {
            let (row, column) = table(s).active;
            s.pad_table_begin(row, column, None, tx);
        }
        Key::Text(t) if (ev.mods.cmd || ev.mods.ctrl) && !ev.mods.alt && matches!(t.as_str(), "c" | "x" | "v") => match t.as_str() {
            "v" => s.pad_table_paste(tx),
            other => s.pad_table_copy(tx, other == "x"),
        },
        _ => match typed_text(ev) {
            Some(" ") => {
                let (row, column) = table(s).active;
                s.pad_table_begin(row, column, None, tx);
            }
            Some(typed) => {
                let (row, column) = table(s).active;
                if !matches!(COLUMNS[column].kind, Kind::Choice(_)) {
                    s.pad_table_begin(row, column, Some(typed), tx);
                }
            }
            None => return false,
        },
    }
    true
}

fn cell(t: &PadTable, at: usize, column: usize, c: &Colors) -> El {
    let spec = &COLUMNS[column];
    if t.cell == Some((at, column)) {
        let invalid = t.invalid == Some((at, column));
        let mut input = text_input(&t.edit, ty::FIGURE).color(if invalid { c.error } else { c.ink })
            .key(EDIT)
            .label(if invalid { format!("{}, invalid value", spec.label) } else { spec.label.to_owned() })
            .invalid(invalid)
            .single_line()
            .px(space::ROW_PAD)
            .py(3.0)
            .radius(radius::TIP)
            .fill(c.well)
            .border(1.0, if invalid { c.error } else { c.accent })
            .caret(c.accent, c.accent_wash)
            .on_edit(|s: &mut State| &mut table(s).edit)
            .on_input_key(|s: &mut State, ev, tx| {
                match ev.key {
                    Key::Enter => s.pad_table_commit(1, 0, tx),
                    Key::Tab => s.pad_table_commit(0, if ev.mods.shift { -1 } else { 1 }, tx),
                    Key::Escape => s.pad_table_cancel(tx),
                    _ => return false,
                }
                true
            });
        if let Some((message, true)) = t.status.as_ref().filter(|_| invalid) {
            let hint = if matches!(spec.kind, Kind::Length) { format!(" Type a number in {}, or add mm, mil or in.", t.length_unit()) } else { String::new() };
            input = input.description(format!("{message}{hint}"));
        }
        return sized(input, column);
    }
    let draft = &t.rows[at];
    let shown = t.shown_text(column, &draft.cells[column]);
    let changed = draft.cells[column] != draft.original[column];
    let active = t.active == (at, column);
    let duplicate = column == NUMBER && t.is_duplicate(at);
    let locked = matches!(column, super::DRILL_X | super::DRILL_Y) && !t.drill_editable(at);
    let ink = if duplicate { c.error } else if locked { c.ink_muted } else if changed { c.accent } else { c.ink };
    let flips = matches!(spec.kind, Kind::Choice(_));
    let face = if flips { ty::LABEL } else { ty::FIGURE };
    let body = text(shown.clone()).font(face).color(ink).truncate().help_when_truncated(shown.clone());
    sized(row().key(cell_key(at, column)).h(ROW_H - 2.0).px(space::ROW_PAD).items_center().radius(radius::TIP).child(body), column)
        .fill(if active { c.active } else { rune::Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(if flips { Cursor::Pointer } else { Cursor::Text })
        .motion(motion::FAST)
        .focusable(active)
        .focus_ring(1.5, -1.5, c.accent)
        .role("button")
        .label(cell_label(spec.label, &shown, changed, duplicate, locked))
        .on_press_tx(move |s: &mut State, tx| {
            s.pad_table_commit(0, 0, tx);
            if table(s).cell.is_some() {
                return;
            }
            if flips || table(s).active == (at, column) {
                s.pad_table_begin(at, column, None, tx);
            } else {
                s.pad_table_activate(at, column, tx);
            }
        })
        .on_key(cell_keys)
}

fn cell_label(label: &str, shown: &str, changed: bool, duplicate: bool, locked: bool) -> String {
    let mut spoken = format!("{label}: {shown}");
    if duplicate {
        spoken.push_str(", duplicate pad number");
    }
    if locked {
        spoken.push_str(", drill is not used by this pad type");
    }
    if changed {
        spoken.push_str(", changed");
    }
    spoken
}

fn grid_row(s: &State, at: usize) -> El {
    let c = &s.theme.c;
    let Some(t) = s.pad_table.as_ref() else { return el() };
    if at >= t.rows.len() {
        return el();
    }
    let wash = if t.is_duplicate(at) { c.error.alpha(0.12) } else { crate::shell::chrome::stripe(s, at, rune::Color::TRANSPARENT) };
    row().h(ROW_H).items_center().px(8.0).fill(wash).border_sides([0.0, 0.0, 0.5, 0.0], c.rule).children((0..COLUMNS.len()).map(|column| cell(t, at, column, c)))
}

fn grid_key(_: &State, at: usize) -> Cow<'_, str> {
    Cow::Owned(row_key(at))
}

fn header(c: &Colors) -> El {
    let heads = COLUMNS.iter().enumerate().map(|(at, column)| {
        sized(row().h(GRID_HEAD_H).help(column.label).px(space::ROW_PAD).items_center().child(Cut::Tail.text(column.label).font(ty::LABEL_STRONG).color(c.ink)), at)
    });
    row().h(GRID_HEAD_H).px(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.edge).children(heads)
}

fn grid(t: &PadTable, c: &Colors) -> El {
    let count = t.rows.len();
    if count == 0 {
        return col()
            .grow(1.0)
            .center()
            .gap(4.0)
            .child(text("This footprint has no pads").font(ty::BODY_STRONG).color(c.ink))
            .child(text("Place pads in the footprint editor to list them here.").font(ty::LABEL).color(c.ink_muted));
    }
    let rows = col().key("pads-rows").growth(GrowthSpec::default()).virtual_rows(count, ROW_H, grid_key, grid_row);
    let content = col().w(total_width()).grow(1.0).min_h(0.0).child(header(c)).child(crate::shell::chrome::scrolled(col().grow(1.0).min_h(0.0)).child(rows));
    col().key("pads-scroll").scroll_x().scroll_edge_fade(24.0).w_full().grow(1.0).min_h(0.0).child(content)
}

fn summary(t: &PadTable, c: &Colors) -> El {
    let numbers = t.numbers();
    let duplicates = numbers.get_duplicates();
    let facts = [("Pad numbers", numbers.get_summary()), ("Pad count", t.rows.len().to_string()), ("Duplicate pads", duplicates.clone())];
    let items = facts.into_iter().map(|(label, value)| {
        let warn = label == "Duplicate pads" && duplicates != "none";
        row()
            .gap(6.0)
            .items_center()
            .min_w(0.0)
            .child(text(label).font(ty::LABEL).color(c.ink_muted))
            .child(text(if value.is_empty() { "none".to_owned() } else { value.clone() }).font(ty::FIGURE).color(if warn { c.error } else { c.ink }).truncate().help_when_truncated(value))
    });
    row()
        .h(SUMMARY_H)
        .px(16.0)
        .gap(24.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .children(items)
        .child(spacer())
        .child(text(format!("Lengths in {}, delay in ps", t.length_unit())).font(ty::LABEL).color(c.ink))
}

pub fn view(s: &State, t: &PadTable, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let content = col().w_full().h_full().min_h(0.0).child(summary(t, c)).child(grid(t, c));
    let spec = dialog_shell::Spec {
        key: "pad-table",
        scrim: "pad-table-scrim",
        content: "pad-table-content",
        role: "dialog",
        title: super::TITLE.to_owned(),
        subject: Some(t.document.clone()),
        width: dialog_shell::Width::Wide { ideal: WIDTH, max: WIDTH * 1.4 },
        height_hint: Some(HEIGHT - space::HEADER_H - space::DIALOG_FOOTER_H),
        top: None,
        click_outside: false,
        close: Some(State::close_pad_table),
    };
    let (summary, error) = match &t.status {
        Some((text, error)) => (Some(text.clone()), *error),
        None if t.changed() => (Some("OK writes the changes as one step.".to_owned()), false),
        None => (None, false),
    };
    let footer = dialog_shell::Footer::Actions {
        summary,
        error,
        extra: Vec::new(),
        cancel: Some(("Cancel", State::close_pad_table)),
        primary: dialog_shell::Primary::Ready { key: "pads-ok".to_owned(), label: "Save pad changes".to_owned(), press: State::pad_table_ok },
    };
    dialog_shell::dialog(s, window, spec, dialog_shell::Body::Fill(content), footer)
}
