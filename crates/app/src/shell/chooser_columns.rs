// Port of KiCad 10.0.8 common/widgets/lib_tree.cpp (LIB_TREE::onHeaderContextMenu) and common/lib_tree_model_adapter.cpp (the shown columns, SetShownColumns), over the rows of the chooser.

use falcon_engine::settings::eeschema_settings::new_eeschema_settings;
use falcon_engine::settings::pcbnew_settings::new_pcbnew_settings;
use falcon_engine::project::user_settings_dir;
use rune::{El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, glyphs};

use super::chooser::Chooser;
use super::keymap::Action;
use super::palette::menu::{Menu, Pick, Row};
use super::palette::Target;
use super::State;
use crate::dialogs::session_only;
use crate::shell::chrome;
use crate::theme::{kit, radius, space, text as ty};

pub const AVAILABLE: [&str; 2] = ["Item", "Description"];

fn configured(s: &State, chooser: &Chooser) -> Vec<String> {
    if chooser.footprints { s.ui.pcbnew.base.params.lib_tree_columns.clone() } else { s.ui.eeschema.base.params.lib_tree_columns.clone() }
}

pub fn normalized(list: &[String]) -> Vec<String> {
    let mut shown: Vec<String> = Vec::new();
    for name in list {
        if AVAILABLE.contains(&name.as_str()) && !shown.contains(name) {
            shown.push(name.clone());
        }
    }
    if shown.is_empty() {
        shown = AVAILABLE.iter().map(|name| (*name).to_owned()).collect();
    }
    if shown[0] != "Item" {
        shown.retain(|name| name != "Item");
        shown.insert(0, "Item".to_owned());
    }
    shown
}

pub fn shown(s: &State, chooser: &Chooser) -> Vec<String> {
    normalized(&configured(s, chooser))
}

pub fn configurable(chooser: &Chooser) -> bool {
    chooser.blocks.is_none() && chooser.unfold.is_none()
}

pub fn open(s: &mut State) {
    if let Some(chooser) = s.chooser.as_mut().filter(|chooser| configurable(chooser)) {
        chooser.columns_open = true;
    }
}

fn close_popover(s: &mut State) {
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.columns_open = false;
    }
}

pub fn menu(s: &mut State, at: [f32; 2]) {
    let Some(_chooser) = s.chooser.as_ref().filter(|chooser| configurable(chooser)) else { return };
    s.palette.menu = Some(Menu {
        at,
        rows: vec![Row::Item { label: "Select Columns...".to_owned(), keys: Vec::new(), pick: Pick::Run(Target::Command(Action::SelectLibTreeColumns)), disabled: None, checked: None }],
        open: None,
        open_sub: None,
        clear: None,
        anchor: None,
    });
}

fn apply(s: &mut State, footprints: bool, wanted: Vec<String>) {
    if footprints {
        s.ui.pcbnew.base.params.lib_tree_columns.clone_from(&wanted);
    } else {
        s.ui.eeschema.base.params.lib_tree_columns.clone_from(&wanted);
    }
    persist(footprints, wanted);
}

pub fn toggle(s: &mut State, index: usize) {
    let Some(name) = AVAILABLE.get(index).map(|name| (*name).to_owned()) else { return };
    let Some(chooser) = s.chooser.as_ref() else { return };
    let footprints = chooser.footprints;
    let mut wanted = shown(s, chooser);
    if wanted.contains(&name) {
        wanted.retain(|candidate| *candidate != name);
    } else {
        wanted.push(name);
    }
    apply(s, footprints, normalized(&wanted));
}

pub fn reset(s: &mut State) {
    let Some(chooser) = s.chooser.as_ref() else { return };
    let footprints = chooser.footprints;
    apply(s, footprints, AVAILABLE.iter().map(|name| (*name).to_owned()).collect());
}

fn persist(footprints: bool, wanted: Vec<String>) {
    if session_only() {
        return;
    }
    let Some(dir) = user_settings_dir() else { return };
    if footprints {
        let mut settings = new_pcbnew_settings();
        let _ = settings.load_from_file(Some(&dir));
        settings.values.base.params.lib_tree_columns = wanted;
        settings.save_to_file(Some(&dir), false);
    } else {
        let mut settings = new_eeschema_settings();
        let _ = settings.load_from_file(Some(&dir));
        settings.values.base.params.lib_tree_columns = wanted;
        settings.save_to_file(Some(&dir), false);
    }
}

pub(super) fn placement(anchor: Option<[f32; 4]>, [w, h]: [f32; 2], window: [f32; 2]) -> [f32; 2] {
    let edge = space::EDGE;
    let Some([x, y, width, height]) = anchor else { return [(window[0] - w) / 2.0, (window[1] - h) / 2.0] };
    let left = if x + width / 2.0 < window[0] / 2.0 { x } else { x + width - w };
    let below = y + height + 6.0;
    let top = if below + h <= window[1] - edge { below } else { y - h - 6.0 };
    [left.min(window[0] - w - edge).max(edge), top.min(window[1] - h - edge).max(edge)]
}

pub fn popover(s: &State, chooser: &Chooser, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let k = kit(c);
    let [x, y] = placement(rune::memo::layout("chooser-columns-button"), [248.0, 160.0], window);
    let wanted = shown(s, chooser);
    let rows = AVAILABLE.iter().enumerate().map(|(index, name)| {
        let on = wanted.iter().any(|candidate| candidate == name);
        Checkbox::new(on).disabled(index == 0).label(*name)
            .on_toggle(move |s: &mut State| toggle(s, index)).build(&k)
            .key(format!("chooser-column-check-{index}")).h(space::ROW_H)
    });
    let close = chrome::icon_button(c, "chooser-columns-close".to_owned(), &glyphs::CLOSE, space::ICON_BUTTON, false)
        .label("Close columns").help("Close columns (Esc)").on_press(close_popover);
    let panel = col().key("chooser-columns-popover").pin(Some(x), Some(y), None, None)
        .w(248.0).gap(6.0).padding(10.0).fill(c.raised).radius(radius::SHEET)
        .border(0.5, c.edge).shadow(24.0, 64.0, c.shadow).role("group").label("Columns")
        .child(row().h(space::ROW_H).items_center().child(text("Columns").font(ty::LABEL_STRONG).color(c.ink)).child(rune::spacer()).child(close))
        .children(rows)
        .child(Button::new("Reset columns").variant(ButtonVariant::Ghost).on_press(reset).build(&k).key("chooser-columns-reset"));
    el().key("chooser-columns-layer").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).modal(true, close_popover).child(panel)
}
