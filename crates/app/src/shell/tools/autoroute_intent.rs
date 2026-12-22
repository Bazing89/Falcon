use crate::shell::{
    State,
    chrome::{Cut, Weight, button, scrolled},
    net_name::display_net,
    dock,
    layers_panel::disclosure,
};
use crate::theme::{space, text as ty};
use falcon_engine::plot::fmt::fixed;
use rune::{El, col, row, spacer, text};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub(super) struct Choices {
    edits: BTreeMap<String, Value>,
    confirmed: BTreeSet<String>,
    pub(super) expanded: Option<bool>,
    pub(super) editing: Option<String>,
}

impl Choices {
    pub(super) fn set(&mut self, net: &str, key: &str, value: Value) {
        if key == "role" {
            self.confirmed.remove(net);
        }
        let edit = self.edits.entry(net.into()).or_insert_with(|| json!({"net":net}));
        edit[key] = value;
    }

    pub(super) fn apply(&self, args: &mut Value) {
        if !self.edits.is_empty() {
            args["intent_overrides"] = json!(self.edits.values().collect::<Vec<_>>());
        }
        if !self.confirmed.is_empty() {
            args["confirm_hv"] = json!(self.confirmed);
        }
    }

    fn unanswered(&self, name: &str) -> bool {
        !self.confirmed.contains(name) && !self.edits.get(name).is_some_and(|edit| edit["role"] == "signal")
    }
}

pub(super) fn blocking(s: &State) -> Option<&Value> {
    let a = &s.tools.autoroute;
    a.found()?["blocking"]
        .as_array()?
        .iter()
        .find(|item| item["net"].as_str().is_some_and(|name| a.options.intent.unanswered(name)))
}

pub(super) fn banner(s: &State) -> Option<El> {
    let question = blocking(s)?;
    let net = question["net"].as_str()?.to_owned();
    let reason = question["reason"].as_str()?.split(';').next()?;
    let name = net.clone();
    Some(
        col()
            .key("autoroute-hv")
            .px(8.0)
            .py(4.0)
            .child(
                text(format!("Check before routing. {} {reason}", display_net(&net)))
                    .font(ty::LABEL_STRONG)
                    .color(s.theme.c.ink)
                    .wrap(),
            )
            .child(
                row()
                    .gap(4.0)
                    .child(
                        button(&s.theme.kit, "autoroute-hv-yes", "It does", Weight::Secondary).on_press(move |s: &mut State| {
                            s.tools.autoroute.options.intent.confirmed.insert(name.clone());
                        }),
                    )
                    .child(
                        button(&s.theme.kit, "autoroute-hv-no", "It does not", Weight::Secondary)
                            .on_press(move |s: &mut State| s.tools.autoroute.options.intent.set(&net, "role", json!("signal"))),
                    ),
            ),
    )
}

const ROLES: [(&str, &str); 11] = [
    ("signal", "Signal"),
    ("ground", "Ground"),
    ("power", "Power"),
    ("diff_pair", "Pair"),
    ("clock", "Clock"),
    ("high_speed_bus", "Bus"),
    ("analog_sensitive", "Analog"),
    ("switch_node", "Switch node"),
    ("high_voltage", "High voltage"),
    ("rf_protected", "RF"),
    ("reset_strap", "Reset"),
];

fn editor(s: &State, net: &str, entry: &Value, edit: &Value) -> El {
    let toggles = [("soft", "Make soft"), ("protect", "Protect existing copper"), ("skip", "Skip this net")]
        .into_iter()
        .map(|(key, label)| {
            let active = edit[key].as_bool().unwrap_or((key == "protect" && !s.tools.autoroute.options.shove) || entry[key] == true);
            let net = net.to_owned();
            let title = if active { format!("✓ {label}") } else { label.into() };
            button(&s.theme.kit, format!("autoroute-{key}-{net}"), &title, Weight::Secondary)
                .on_press(move |s: &mut State| s.tools.autoroute.options.intent.set(&net, key, json!(!active)))
        });
    let roles = ROLES.chunks(4).map(|chunk| {
        row().gap(4.0).children(chunk.iter().map(|&(key, label)| {
            let net = net.to_owned();
            button(&s.theme.kit, format!("autoroute-role-{net}-{key}"), label, Weight::Secondary)
                .on_press(move |s: &mut State| s.tools.autoroute.options.intent.set(&net, "role", json!(key)))
        }))
    });
    col()
        .gap(4.0)
        .child(row().gap(4.0).children(toggles))
        .child(text("Change role").font(ty::LABEL).color(s.theme.c.ink_muted))
        .children(roles)
}

fn intent_row(s: &State, entry: &Value) -> Option<El> {
    let net = entry["net"].as_str()?;
    let choices = &s.tools.autoroute.options.intent;
    let edit = choices.edits.get(net).unwrap_or(&Value::Null);
    let role = edit["role"].as_str().or_else(|| entry["role"].as_str())?;
    let label = ROLES.iter().find(|(r, _)| *r == role).map_or(role, |(_, label)| *label);
    let confidence = entry["confidence"].as_f64().unwrap_or(0.);
    let certainty = if confidence >= 0.85 {
        "High"
    } else if confidence >= 0.60 {
        "Medium"
    } else {
        "Low"
    };
    let enforced = if edit["role"].is_null() {
        entry["hard"] == true
    } else {
        !matches!(role, "analog_sensitive" | "reset_strap" | "signal")
    };
    let hard = if edit["soft"] != true && enforced {
        "Hard"
    } else {
        "Soft"
    };
    let voltage = entry["voltage"].as_f64().map_or_else(String::new, |v| format!("  {} V", fixed(v, 1)));
    let evidence = entry["evidence"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["detail"].as_str())
        .collect::<Vec<_>>()
        .join(" · ");
    let name = net.to_owned();
    let changed = if edit.is_null() { "" } else { "  Changed" };
    let c = &s.theme.c;
    Some(
        col()
            .px(8.0)
            .py(4.0)
            .min_w(0.0)
            .child(
                row()
                    .gap(8.0)
                    .items_center()
                    .child(Cut::Middle.text(display_net(net)).font(ty::MONO).color(c.ink).min_w(0.0).grow(1.0))
                    .child(
                        text(format!("{label}  {certainty}  {hard}{voltage}{changed}"))
                            .font(ty::LABEL)
                            .color(c.ink),
                    )
                    .child(
                        button(&s.theme.kit, format!("autoroute-edit-{net}"), "…", Weight::Secondary)
                            .label(format!("Edit {}", display_net(net)))
                            .on_press(move |s: &mut State| {
                                let current = &mut s.tools.autoroute.options.intent.editing;
                                *current = (current.as_deref() != Some(&name)).then(|| name.clone());
                            }),
                    ),
            )
            .child(
                Cut::Tail.text(format!("{}% confidence · {evidence}", fixed(confidence * 100., 0)))
                    .font(ty::LABEL)
                    .color(c.ink),
            )
            .children((choices.editing.as_deref() == Some(net)).then(|| editor(s, net, entry, edit))),
    )
}

fn expanded(s: &State) -> bool {
    s.tools
        .autoroute
        .options
        .intent
        .expanded
        .unwrap_or(s.ui.docks[dock::kind_of(s.ui.view)].bottom_h >= 248.)
}

pub(super) fn section(s: &State) -> El {
    let a = &s.tools.autoroute;
    let Some(found) = a.found() else { return col() };
    let entries = found["intent"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["role"] != "signal")
        .collect::<Vec<_>>();
    let summary = &found["intent_summary"];
    let n = summary["decoupling_count"].as_u64().unwrap_or(0);
    let mut title = format!("What the router read · {} nets", entries.len());
    if n > 0 {
        title.push_str(&format!(" · {n} capacitors placed first"));
    }
    let open = expanded(s);
    let reset = button(&s.theme.kit, "autoroute-intent-reset", "Reset", Weight::Secondary).on_press(|s: &mut State| {
        let choices = &mut s.tools.autoroute.options.intent;
        choices.edits.clear();
        choices.confirmed.clear();
        choices.editing = None;
    });
    col()
        .key("autoroute-intent")
        .min_w(0.0)
        .child(
            row()
                .items_center()
                .child(disclosure(s, "autoroute-intent-toggle", &title, None, open, |s| {
                    s.tools.autoroute.options.intent.expanded = Some(!expanded(s))
                }))
                .child(spacer())
                .children((!a.options.intent.edits.is_empty() || !a.options.intent.confirmed.is_empty()).then_some(reset)),
        )
        .children(open.then(|| {
            scrolled(col().key("autoroute-intent-rows").max_h(space::ROW_H * 16.))
                .children((summary["board_only"] == true).then(|| {
                    text("No schematic. Only the surest board clues set hard rules.")
                        .font(ty::LABEL)
                        .color(s.theme.c.ink_muted)
                        .wrap()
                }))
                .children(entries.into_iter().filter_map(|entry| intent_row(s, entry)))
        }))
}
