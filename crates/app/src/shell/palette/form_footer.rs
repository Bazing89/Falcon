use super::super::State;
use super::super::dialog_shell::{Action, Footer, Primary};
use super::form::{Form, Outcome, apply, close, creating_summary, enter};
use super::form_export;
use super::form_import;
use super::form_report::{report_line, summary};

fn matching_count(n: usize) -> String {
    match n {
        0 => "No net matches the pattern.".to_owned(),
        1 => "1 matching net".to_owned(),
        n => format!("{n} matching nets"),
    }
}

fn missing_words(form: &Form, names: &[String]) -> String {
    if form.dialog.is_some_and(|dialog| dialog.command == "lib_symbol.create") && names.iter().map(String::as_str).eq(["Symbol name"]) {
        return "Enter a name to enable Create symbol.".to_owned();
    }
    match (&form.export, names) {
        (_, []) => "Fill the required fields.".to_owned(),
        (Some(_), [_]) if form.name == "pcb.plot" && form.ticks("layers").iter().all(|(_, on)| !on) => "Select at least one layer.".to_owned(),
        (Some(_), [one]) => format!("Enter the {}.", one.to_lowercase()),
        (Some(export), _) => format!("Fill {} to {}.", names.join(", "), export.verb().to_lowercase()),
        (None, _) => format!("Fill {}.", names.join(", ")),
    }
}

fn closes_unchanged(apply: &str) -> bool {
    apply == "OK" || apply.starts_with("Save ") || ["Apply zone changes", "Convert zone", "Set grid origin"].contains(&apply)
}

pub(in crate::shell) fn primary_of(form: &Form, running: bool, risky: bool) -> Primary {
    let finished = form.export.as_ref().is_some_and(|export| export.log.is_some());
    let (key, label) = match form.dialog {
        Some(dialog) => match dialog.default {
            Some(i) => (format!("dialog-button-{i}"), dialog.buttons[i].label),
            None if !dialog.apply.is_empty() => ("dialog-apply".to_owned(), dialog.apply),
            None => return Primary::None,
        },
        None => ("dialog-apply".to_owned(), form.export.as_ref().map_or(if form.title.is_empty() { "Apply" } else { form.title }, |export| if finished { "Close" } else if running { "Working" } else { export.verb() })),
    };
    let label = label.to_owned();
    if label == "Close" && form.dialog.is_some_and(|d| d.default.is_some()) {
        return Primary::Ready { key, label, press: enter };
    }
    let reason = match &form.outcome {
        _ if form.applying => Some("Applying\u{2026}".to_owned()),
        Outcome::Missing(names) => Some(missing_words(form, names)),
        Outcome::Invalid => Some(form.fields.iter().find_map(|field| field.error.clone()).unwrap_or_default()),
        Outcome::Failed(_) if form.export.is_some() => None,
        Outcome::Failed(message) => Some(message.clone()),
        Outcome::Preview(_) if !form.effect && !(form.dialog.is_some() && closes_unchanged(&label)) => Some("Nothing would change.".to_owned()),
        Outcome::Preview(_) | Outcome::Ready(_) => None,
    };
    match reason {
        Some(reason) => Primary::Blocked { key, label, reason },
        None if risky && !running && !finished => Primary::Risky { key, label: format!("{label} Anyway"), press: enter },
        None => Primary::Ready { key, label, press: enter },
    }
}

fn footer_words(s: &State, form: &Form) -> Option<String> {
    match &form.outcome {
        Outcome::Preview(_) | Outcome::Ready(_) if form.dialog.is_some_and(|d| d.command == "netclass.assign") && !form.pool.is_empty() => Some(matching_count(form.messages.len())),
        Outcome::Preview(_) | Outcome::Ready(_) if form.dialog.is_some_and(|d| !d.report.is_empty()) => Some(report_line(form)),
        Outcome::Preview(_) | Outcome::Ready(_) if form.dialog.is_some_and(|d| d.apply.is_empty()) => None,
        Outcome::Preview(_) if form.dialog.is_some_and(|d| d.command == "board.import_layers") => Some("Imports the board with these layers.".to_owned()),
        Outcome::Preview(_) if form.dialog.is_some_and(|d| falcon_engine::core::find_query(d.command).is_some()) => {
            let count = form.ids.len();
            Some(format!("Keeps the checked kinds of the {count} selected {}.", if count == 1 { "item" } else { "items" }))
        }
        Outcome::Preview(_) if form.import.as_ref().is_some_and(|draft| draft.imports_graphics()) => Some(form_import::summary(form)),
        Outcome::Preview(_) if form.creating.is_some() => Some(creating_summary(form)),
        Outcome::Preview(_) if form.dialog.is_some_and(|dialog| dialog.command == "footprint.wizard") => None,
        Outcome::Preview(_) if form.dialog.is_some_and(|dialog| dialog.command == "clipboard.paste") => None,
        Outcome::Preview(_) if form.dialog.is_some_and(|dialog| dialog.selection || closes_unchanged(dialog.apply)) && form.ids.len() <= 1 => None,
        Outcome::Preview(diff) => Some(summary(diff, form.changed)),
        Outcome::Ready(words) => Some(words.clone()),
        Outcome::Failed(message) if form.export.is_some() => Some(message.clone()),
        Outcome::Missing(_) | Outcome::Invalid | Outcome::Failed(_) => None,
    }
    .map(|words| s.tr(&words).to_owned())
}

pub(super) fn footer(s: &State, form: &Form) -> Footer {
    let running = form_export::is_running(&s.palette.exports, form);
    let finished = form.export.as_ref().is_some_and(|export| export.log.is_some());
    let mut extra = Vec::new();
    if s.palette.import_step.is_some() {
        extra.push(Action::new("import-back", "Back", |s: &mut State, _tx| {
            crate::shell::import::step_back(s);
        }));
    }
    if form.name == "pcb.plot" && !finished && !running {
        let drc = Action::new("plot-run-drc", "Run DRC…", |s, _| {
            close(s);
            s.run_drc();
        });
        extra.push(if s.checks.running.is_some() { drc.disabled("A check is running.") } else { drc });
        extra.push(Action::new("plot-generate-drill", "Drill files…", |s, _| super::super::plot_board::generate_drill_files(s)));
    }
    if let Some(dialog) = form.dialog {
        for (i, button) in dialog.buttons.iter().enumerate().filter(|&(i, _)| dialog.default != Some(i)) {
            let press = button.press;
            let mut action = Action::new(format!("dialog-button-{i}"), button.label, move |s: &mut State, _| press(s));
            if dialog.command == "footprint.checker" {
                if button.label == "Delete Marker" || button.label == "Delete All Markers" {
                    action = action.danger();
                }
                if button.label == "Delete Marker" && form.checker.as_ref().is_none_or(|checker| checker.selected.is_none()) {
                    action = action.disabled("Select a problem first");
                }
                if button.label == "Delete All Markers" && form.messages.is_empty() {
                    action = action.disabled("No problems to clear");
                }
            }
            extra.push(action);
        }
        if !dialog.apply.is_empty() && dialog.default.is_some() {
            extra.push(Action::new("dialog-apply", dialog.apply, |s: &mut State, _| apply(s)));
        }
    }
    let close_only = form.dialog.is_some_and(|dialog| dialog.default.is_some_and(|i| dialog.buttons[i].label == "Close"));
    let cancel: Option<(&'static str, fn(&mut State))> = (!close_only && s.palette.import_step.is_none() && (form.dialog.is_some() || !finished)).then_some((if running { "Close" } else { "Cancel" }, close));
    let risk = form.export.as_ref().and_then(|export| export.spec.job).and_then(|job| job.extras).and_then(|extras| (extras.risk)(s));
    let primary = primary_of(form, running, risk.is_some());
    let summary = if matches!(primary, Primary::Risky { .. }) { risk } else { footer_words(s, form) };
    Footer::Actions { summary, error: matches!(form.outcome, Outcome::Failed(_)), extra, cancel, primary }
}
