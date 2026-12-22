// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_properties_fp_editor_base.cpp (the Fields page): the grid of fields and its buttons in Falcon's look.

use crate::shell::chrome::Cut;
use std::borrow::Cow;

use rune::{Cursor, El, GrowthSpec, Key, KeyEvent, Tx, col, el, row, spacer, text, text_input};
use super::{COLUMNS, FpFields, Kind, ORIENTATION, cell_key, pick, row_key, table};
use crate::shell::State;
use crate::shell::dialog_shell;
use crate::shell::model::typed_text;
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 1360.0;
const HEIGHT: f32 = 620.0;
const SUMMARY_H: f32 = 44.0;
const ROW_H: f32 = 28.0;
const GRID_HEAD_H: f32 = 30.0;
pub(super) const EDIT: &str = "fpf-cell-edit";
const WIDTHS: [Option<f32>; 14] = [
    Some(120.0),
    None,
    Some(60.0),
    Some(84.0),
    Some(84.0),
    Some(92.0),
    Some(60.0),
    Some(92.0),
    Some(100.0),
    Some(104.0),
    Some(92.0),
    Some(92.0),
    Some(84.0),
    Some(84.0),
];

fn sized(e: El, column: usize) -> El {
    match WIDTHS[column] {
        Some(w) => e.w(w).shrink(),
        None => e.grow(1.0).min_w(160.0),
    }
}

fn cell_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Up => s.fp_fields_step(-1, 0, tx),
        Key::Down => s.fp_fields_step(1, 0, tx),
        Key::Left => s.fp_fields_step(0, -1, tx),
        Key::Right => s.fp_fields_step(0, 1, tx),
        Key::Enter | Key::Function(2) => {
            let (row, column) = table(s).active;
            s.fp_fields_begin(row, column, None, tx);
        }
        _ => match typed_text(ev) {
            Some(" ") => {
                let (row, column) = table(s).active;
                s.fp_fields_begin(row, column, None, tx);
            }
            Some(typed) => {
                let (row, column) = table(s).active;
                if COLUMNS[column].kind != Kind::Flag {
                    s.fp_fields_begin(row, column, Some(typed), tx);
                }
            }
            None => return false,
        },
    }
    true
}

fn cell(t: &FpFields, at: usize, column: usize, c: &Colors) -> El {
    let spec = &COLUMNS[column];
    if t.cell == Some((at, column)) {
        let input = text_input(&t.edit, ty::FIGURE).color(c.ink)
            .key(EDIT)
            .label(spec.label)
            .single_line()
            .px(space::ROW_PAD)
            .py(3.0)
            .radius(radius::TIP)
            .fill(c.well)
            .border(1.0, c.accent)
            .caret(c.accent, c.accent_wash)
            .on_edit(|s: &mut State| &mut table(s).edit)
            .on_input_key(move |s: &mut State, ev, tx| {
                match ev.key {
                    Key::Enter => s.fp_fields_commit(1, 0, tx),
                    Key::Tab => s.fp_fields_commit(0, if ev.mods.shift { -1 } else { 1 }, tx),
                    Key::Escape => s.fp_fields_cancel(tx),
                    Key::Up | Key::Down if column == ORIENTATION => return pick::keys(s, ev, tx),
                    _ => return false,
                }
                true
            });
        return sized(input, column);
    }
    let draft = &t.rows[at];
    let shown = t.shown_text(column, &draft.cells[column]);
    let changed = draft.original.get(column) != Some(&draft.cells[column]);
    let active = t.active == (at, column);
    let locked = column == super::NAME && draft.mandatory;
    let ink = if locked { c.ink_muted } else if changed || draft.id.is_empty() { c.accent } else { c.ink };
    let flips = spec.kind == Kind::Flag;
    let face = if flips { ty::LABEL } else { ty::FIGURE };
    let body = text(shown.clone()).font(face).color(ink).truncate().help_when_truncated(shown.clone());
    sized(row().key(cell_key(at, column)).h(ROW_H - 2.0).px(space::ROW_PAD).items_center().radius(radius::TIP).child(body), column)
        .fill(if active { c.active } else { rune::Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(if flips { Cursor::Pointer } else { Cursor::Text })
        .motion(motion::FAST)
        .focusable(active)
        .role("button")
        .label(format!("{}: {shown}", spec.label))
        .on_press_tx(move |s: &mut State, tx| {
            s.fp_fields_commit(0, 0, tx);
            if flips || table(s).active == (at, column) {
                s.fp_fields_begin(at, column, None, tx);
            } else {
                s.fp_fields_activate(at, column, tx);
            }
        })
        .on_key(cell_keys)
}

fn grid_row(s: &State, at: usize) -> El {
    let c = &s.theme.c;
    let Some(t) = s.fp_fields.as_ref() else { return el() };
    if at >= t.rows.len() {
        return el();
    }
    let wash = crate::shell::chrome::stripe(s, at, rune::Color::TRANSPARENT);
    row().h(ROW_H).items_center().px(8.0).fill(wash).border_sides([0.0, 0.0, 0.5, 0.0], c.rule).children((0..COLUMNS.len()).map(|column| cell(t, at, column, c)))
}

fn grid_key(_: &State, at: usize) -> Cow<'_, str> {
    Cow::Owned(row_key(at))
}

fn header(c: &Colors) -> El {
    let heads = COLUMNS.iter().enumerate().map(|(at, column)| {
        sized(row().h(GRID_HEAD_H).px(space::ROW_PAD).items_center().child(Cut::Middle.text(column.label).font(ty::LABEL_STRONG).color(c.ink)), at)
    });
    row().h(GRID_HEAD_H).px(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.edge).children(heads)
}

fn grid(t: &FpFields, c: &Colors) -> El {
    let count = t.rows.len();
    if count == 0 {
        return col()
            .grow(1.0)
            .center()
            .gap(4.0)
            .child(text("This footprint has no fields").font(ty::BODY_STRONG).color(c.ink))
            .child(text("Add Field puts the first one in.").font(ty::LABEL).color(c.ink_muted));
    }
    let rows = col().key("fpf-rows").growth(GrowthSpec::default()).virtual_rows(count, ROW_H, grid_key, grid_row);
    col().grow(1.0).min_h(0.0).child(header(c)).child(crate::shell::chrome::scrolled(col().grow(1.0).min_h(0.0)).child(rows))
}

fn summary(t: &FpFields, c: &Colors) -> El {
    let mandatory = t.mandatory_count();
    row()
        .h(SUMMARY_H)
        .px(16.0)
        .gap(24.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(Cut::Tail.text(format!("The first {mandatory} fields are mandatory and keep their names.")).font(ty::LABEL).color(c.ink))
        .child(spacer())
        .child(text(format!("Lengths in {}, orientation in degrees", t.length_unit())).font(ty::LABEL).color(c.ink_muted))
}

pub fn view(s: &State, t: &FpFields, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let content = col().w_full().h_full().min_h(0.0).child(summary(t, c)).child(grid(t, c));
    let spec = dialog_shell::Spec {
        key: "fp-fields",
        scrim: "fp-fields-scrim",
        content: "fp-fields-content",
        role: "dialog",
        title: super::TITLE.to_owned(),
        subject: Some(t.document.clone()),
        width: dialog_shell::Width::Wide { ideal: WIDTH, max: WIDTH * 1.4 },
        height_hint: Some(HEIGHT - space::HEADER_H - space::DIALOG_FOOTER_H),
        top: None,
        click_outside: false,
        close: Some(State::close_fp_fields),
    };
    let (summary, error) = match &t.status {
        Some((text, error)) => (Some(text.clone()), *error),
        None if t.changed() => (Some("OK writes the changes as one step.".to_owned()), false),
        None => (None, false),
    };
    let footer = dialog_shell::Footer::Actions {
        summary,
        error,
        extra: vec![
            dialog_shell::Action::new("fpf-add", "Add Field", |s: &mut State, tx| s.fp_fields_add(tx)),
            dialog_shell::Action::new("fpf-delete", "Delete Field", |s: &mut State, _tx| s.fp_fields_delete()),
        ],
        cancel: Some(("Cancel", State::close_fp_fields)),
        primary: dialog_shell::Primary::Ready { key: "fpf-ok".to_owned(), label: "Save field changes".to_owned(), press: State::fp_fields_ok },
    };
    dialog_shell::dialog(s, window, spec, dialog_shell::Body::Fill(content), footer).children(pick::view(s, t))
}
