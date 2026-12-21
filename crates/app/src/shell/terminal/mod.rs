mod input;
pub(crate) mod launch;
mod session;
mod view;

use rune::{Cx, El, Key, KeyEvent, Tx};
use uuid::Uuid;

use super::State;
use launch::{Kind, LaunchProfile};
use session::TerminalSession;

pub(super) type TerminalTabId = Uuid;

struct TerminalTab {
    id: TerminalTabId,
    name: String,
    session: TerminalSession,
    retired: bool,
}

pub(crate) struct Drawer {
    pub open: bool,
    pub height: f32,
    focus: bool,
    active: Option<TerminalTabId>,
    tabs: Vec<TerminalTab>,
    error: Option<String>,
    size: Option<(u16, u16)>,
}

impl Default for Drawer {
    fn default() -> Self {
        Self {
            open: false,
            height: 320.0,
            focus: false,
            active: None,
            tabs: Vec::new(),
            error: None,
            size: None,
        }
    }
}

impl Drawer {
    fn active(&self) -> Option<&TerminalTab> {
        self.tabs.iter().find(|tab| Some(tab.id) == self.active)
    }

    fn active_mut(&mut self) -> Option<&mut TerminalTab> {
        self.tabs.iter_mut().find(|tab| Some(tab.id) == self.active)
    }
}

pub(super) fn toggle(s: &mut State) {
    set_height(s, !s.terminal.open, s.terminal.height);
    s.terminal.focus = s.terminal.open;
}

fn set_height(s: &mut State, open: bool, height: f32) {
    let before = (s.terminal.open != open || (open && s.terminal.height != height))
        .then(|| super::frame::Frame::of(s, s.ui.window_size));
    s.terminal.open = open;
    s.terminal.height = height;
    if let Some(before) = before {
        super::dock::viewport::preserve(s, before);
    }
}

pub(super) fn shortcut(event: &KeyEvent, tx: &Tx) -> bool {
    (event.mods.cmd || event.mods.ctrl)
        && !event.mods.alt
        && !event.mods.shift
        && (tx.physical_key() == Some(rune::PhysicalKeyCode::KeyJ)
            || matches!(event.key, Key::Command(c) if c.eq_ignore_ascii_case(&'j'))
            || matches!(&event.key, Key::Text(text) if text.eq_ignore_ascii_case("j")))
}

pub(super) fn visible_height(s: &State, window_h: f32) -> f32 {
    if s.terminal.open {
        clamp_height(s.terminal.height, window_h)
    } else {
        0.0
    }
}

fn available_width(s: &State) -> f32 {
    let frame = super::frame::Frame::of(s, s.ui.window_size);
    let checks = super::dock::checks_open(s).then_some(frame.inspector).unwrap_or(0.0);
    (s.ui.window_size[0] - frame.sidebar - checks).max(0.0)
}

fn clamp_height(height: f32, window: f32) -> f32 {
    let max = (window * 0.75).max(0.0);
    height.clamp(120.0_f32.min(max), max)
}

pub(super) fn poll(s: &mut State) -> bool {
    let mut ended = Vec::new();
    let mut changed = false;
    if s.terminal.open {
        let [_, height] = s.ui.window_size;
        let width = available_width(s);
        let (cols, rows) =
            view::grid_size(width, visible_height(s, height), s.terminal.error.is_some());
        if s.terminal.size != Some((cols, rows)) {
            s.terminal.size = Some((cols, rows));
            for tab in s.terminal.tabs.iter_mut().filter(|tab| !tab.retired) {
                if let Err(error) = tab.session.resize(cols, rows) {
                    s.terminal.error = Some(format!("Could not resize {}: {error}", tab.name));
                }
            }
            changed = true;
        }
    }
    for tab in &mut s.terminal.tabs {
        changed |= tab.session.take_changed();
        if !tab.retired && tab.session.exited() {
            let _ = tab.session.kill();
            tab.retired = true;
            ended.push(tab.id);
            changed = true;
        }
    }
    for id in ended {
        s.retire_terminal_run(&id.to_string());
    }
    changed
}

pub(super) fn focus(s: &mut State, tx: &mut Tx) {
    if std::mem::take(&mut s.terminal.focus) && s.terminal.open {
        tx.focus_when_shown(
            if s.terminal.active.is_some() {
                view::INPUT
            } else {
                view::NEW_SHELL
            },
            true,
        );
    }
}

fn close_tab(s: &mut State, id: TerminalTabId) {
    let Some(index) = s.terminal.tabs.iter().position(|tab| tab.id == id) else {
        return;
    };
    let mut tab = s.terminal.tabs.remove(index);
    if !tab.retired {
        s.retire_terminal_run(&id.to_string());
    }
    if let Err(error) = tab.session.kill() {
        s.terminal.error = Some(format!("Could not close {}: {error}", tab.name));
    }
    if s.terminal.active == Some(id) {
        s.terminal.active = s
            .terminal
            .tabs
            .get(index)
            .or_else(|| s.terminal.tabs.last())
            .map(|tab| tab.id);
    }
    s.terminal.focus = true;
}

pub(crate) fn close_all(s: &mut State) {
    while let Some(tab) = s.terminal.tabs.last() {
        close_tab(s, tab.id);
    }
    set_height(s, false, Drawer::default().height);
    s.terminal = Drawer::default();
}

pub(super) fn stop(s: &mut State, run: &str) {
    if let Ok(id) = Uuid::parse_str(run) {
        close_tab(s, id);
    }
}

pub(super) fn stop_active(s: &mut State) {
    if let Some(id) = s
        .terminal
        .active()
        .filter(|tab| !tab.retired)
        .map(|tab| tab.id)
    {
        close_tab(s, id);
    }
}

pub(super) fn running(s: &State) -> bool {
    s.terminal.tabs.iter().any(|tab| !tab.retired)
}

fn open_tab(s: &mut State, kind: Kind) {
    let result = spawn_tab(s, kind);
    match result {
        Ok(tab) => {
            s.terminal.active = Some(tab.id);
            s.terminal.tabs.push(tab);
            s.terminal.error = None;
            s.terminal.focus = true;
        }
        Err(error) => s.terminal.error = Some(error),
    }
}

fn spawn_tab(s: &mut State, kind: Kind) -> Result<TerminalTab, String> {
    if kind != Kind::Shell && (!s.ui.ai || s.engine.is_none() || rune::is_headless()) {
        return Err("Open a project with AI enabled to start an agent.".into());
    }
    let cwd = s
        .engine
        .as_ref()
        .map(|engine| engine.design().dir.clone())
        .filter(|dir| !dir.as_os_str().is_empty())
        .map_or_else(std::env::current_dir, |dir| std::path::absolute(dir))
        .map_err(|error| format!("Could not open the terminal working directory: {error}"))?;
    let home = launch::Home::of_this_computer();
    let id = Uuid::new_v4();
    let run = id.to_string();
    let attach =
        s.ui.ai
            .then(|| {
                s.agents
                    .port
                    .zip(s.agents.token.as_ref().map(|token| token.text()))
            })
            .flatten();
    let profile = launch::build(kind, &cwd, &home, attach, &run)?;
    let name = profile.name.clone();
    let [_, height] = s.ui.window_size;
    let width = available_width(s);
    let (cols, rows) =
        view::grid_size(width, visible_height(s, height), s.terminal.error.is_some());
    let session = TerminalSession::spawn(profile, cols, rows, s.waker.clone())
        .map_err(|error| format!("Could not start {name}: {error}"))?;
    s.register_terminal_run(&run);
    Ok(TerminalTab {
        id,
        name,
        session,
        retired: false,
    })
}

fn send(s: &mut State, bytes: &[u8]) {
    let Some(tab) = s.terminal.active_mut().filter(|tab| !tab.retired) else {
        return;
    };
    if let Ok(mut parser) = tab.session.parser.lock() {
        parser.screen_mut().set_scrollback(0);
    }
    if let Err(error) = tab.session.write_bytes(bytes) {
        s.terminal.error = Some(format!("Could not send input to {}: {error}", tab.name));
    }
}

pub(super) fn paste(s: &mut State, text: &str, tx: &mut Tx) {
    if !s.terminal.open || tx.focused() != Some(view::INPUT) {
        return;
    }
    let bracketed = s
        .terminal
        .active()
        .and_then(|tab| tab.session.parser.lock().ok())
        .is_some_and(|parser| parser.screen().bracketed_paste());
    send(s, &input::paste_bytes(text, bracketed));
}

pub(super) fn view(s: &State, cx: &mut Cx<State>) -> El {
    view::view(s, cx.viewport().1)
}

pub(super) fn launcher(s: &State) -> Option<El> {
    Some(view::launcher(s))
}
