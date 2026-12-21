use rune::{Color, Cursor, Drag, El, Key, Phase, Tx, WheelEvent, col, el, row, text};
use vt100::{Color as VtColor, Screen};

use super::super::State;
use super::{
    Kind, clamp_height, close_tab, open_tab, send, set_height, shortcut, toggle, visible_height,
};
use crate::theme::{Colors, radius, text as ty};

pub(super) const INPUT: &str = "terminal-input";
pub(super) const NEW_SHELL: &str = "terminal-new-shell";

const CELL_W: f32 = 7.2;
const CELL_H: f32 = 16.0;
const PADDING: f32 = 8.0;
const SPLITTER: f32 = 8.0;
const HEADER: f32 = 32.0;
const ERROR: f32 = 24.0;

pub(super) fn grid_size(width: f32, height: f32, error: bool) -> (u16, u16) {
    let w = width - PADDING * 2.0;
    let h = height - SPLITTER - HEADER - PADDING * 2.0 - if error { ERROR } else { 0.0 };
    ((w / CELL_W).max(1.0) as u16, (h / CELL_H).max(1.0) as u16)
}

pub(super) fn view(s: &State, window_h: f32) -> El {
    let height = visible_height(s, window_h);
    let frame = super::super::frame::Frame::of(s, s.ui.window_size);
    let right = super::super::dock::checks_open(s)
        .then_some(frame.inspector)
        .unwrap_or(0.0);
    let c = &s.theme.c;
    let splitter = splitter(s, height, window_h);
    let handle = splitter.pin(
        Some(0.0),
        None,
        Some(0.0),
        Some((height - SPLITTER).max(0.0)),
    );
    el().key("terminal-layer")
        .pin(Some(frame.sidebar), Some(0.0), Some(right), Some(0.0))
        .children(s.terminal.open.then(|| {
            col()
                .key("terminal-drawer")
                .pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h((height - SPLITTER).max(0.0))
                .fill(c.panel)
                .child(tab_bar(s))
                .children(s.terminal.error.as_ref().map(|error| {
                    row()
                        .h(ERROR)
                        .px(PADDING)
                        .items_center()
                        .fill(c.panel)
                        .child(
                            text(error.clone())
                                .font(ty::LABEL)
                                .color(c.error)
                                .truncate(),
                        )
                }))
                .child(viewport(s))
        }))
        .child(handle)
}

fn button(
    key: impl Into<String>,
    label: impl Into<String>,
    words: impl Into<String>,
    c: &Colors,
    selected: bool,
) -> El {
    row()
        .key(key)
        .h(24.0)
        .px(7.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if selected { c.active } else { c.panel })
        .hover(c.hover)
        .press(c.pressed)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .child(text(words.into()).font(ty::LABEL).color(c.ink).no_wrap())
}

fn tab_bar(s: &State) -> El {
    let c = &s.theme.c;
    let tabs = row()
        .key("terminal-tabs")
        .grow(1.0)
        .min_w(0.0)
        .h(HEADER)
        .scroll_x()
        .gap(4.0)
        .items_center()
        .children(s.terminal.tabs.iter().map(|tab| {
            let id = tab.id;
            let active = s.terminal.active == Some(id);
            let status = if tab.retired { "Exited" } else { "Running" };
            row()
                .key(format!("terminal-tab-{id}"))
                .h(26.0)
                .items_center()
                .radius(radius::ROW)
                .child(
                    button(
                        format!("terminal-select-{id}"),
                        format!("{} ({status})", tab.name),
                        format!("{} · {status}", tab.name),
                        c,
                        active,
                    )
                    .on_press_tx(move |s: &mut State, tx| {
                        s.terminal.active = Some(id);
                        tx.focus_when_shown(INPUT, true);
                    }),
                )
                .child(
                    button(
                        format!("terminal-close-{id}"),
                        format!("Close {} terminal", tab.name),
                        "×",
                        c,
                        active,
                    )
                    .on_press(move |s: &mut State| close_tab(s, id)),
                )
        }));
    let provider = |key, name, kind| {
        button(
            key,
            format!("New {name} terminal"),
            format!("+ {name}"),
            c,
            false,
        )
        .on_press(move |s: &mut State| open_tab(s, kind))
    };
    row()
        .key("terminal-header")
        .h(HEADER)
        .px(PADDING)
        .items_center()
        .gap(4.0)
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(tabs)
        .children(
            (s.ui.ai && s.engine.is_some())
                .then(|| provider("terminal-new-claude", "Claude", Kind::Claude)),
        )
        .children(
            (s.ui.ai && s.engine.is_some())
                .then(|| provider("terminal-new-codex", "Codex", Kind::Codex)),
        )
        .child(provider(NEW_SHELL, "Shell", Kind::Shell))
        .child(
            button("terminal-hide", "Hide terminal drawer", "⌄", c, false)
                .on_press_tx(|s: &mut State, tx| hide(s, tx)),
        )
}

fn hide(s: &mut State, tx: &mut Tx) {
    set_height(s, false, s.terminal.height);
    if let Some(canvas) = super::super::canvas_key(s) {
        tx.focus_when_shown(canvas, false);
    }
    tx.instant();
}

fn splitter(s: &State, height: f32, window_h: f32) -> El {
    let c = &s.theme.c;
    let open = s.terminal.open;
    row()
        .key("terminal-splitter")
        .h(SPLITTER)
        .justify_center()
        .items_center()
        .fill(if open { c.panel } else { Color::TRANSPARENT })
        .hover(c.hover)
        .cursor(Cursor::ResizeRow)
        .role("separator")
        .label(if open {
            "Resize terminal drawer"
        } else {
            "Open terminal drawer"
        })
        .help("Drag or use the arrow keys to resize")
        .focusable(true)
        .preserve_focus_on_press(true)
        .child(el().w(32.0).h(2.0).radius(1.0).fill(c.ink_muted.alpha(0.7)))
        .on_key(move |s: &mut State, ev: &rune::KeyEvent, tx: &mut Tx| {
            match ev.key {
                Key::Enter => toggle(s),
                Key::Up => {
                    set_height(s, true, clamp_height(height + 24.0, window_h));
                }
                Key::Down if open && height <= clamp_height(0.0, window_h) => hide(s, tx),
                Key::Down if open => set_height(s, true, clamp_height(height - 24.0, window_h)),
                _ => return false,
            }
            tx.instant();
            true
        })
        .on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            if drag.phase == Phase::Down {
                drag.data = height;
            } else {
                let target = drag.data - drag.dy;
                if target > 12.0 {
                    set_height(s, true, clamp_height(target, window_h));
                } else if drag.phase == Phase::Up && drag.data > 0.0 {
                    hide(s, tx);
                }
                tx.instant();
            }
        })
}

fn viewport(s: &State) -> El {
    let c = &s.theme.c;
    let content = s
        .terminal
        .active()
        .and_then(|tab| tab.session.parser.lock().ok())
        .map(|parser| grid(parser.screen(), c));
    let body = col()
        .key(INPUT)
        .grow(1.0)
        .min_h(0.0)
        .padding(PADDING)
        .fill(c.ground)
        .clip_rounded(0.0);
    let Some(content) = content else { return body };
    body.role("textbox")
        .label("Terminal input")
        .focusable(true)
        .cursor(Cursor::Text)
        .on_press_tx(|_: &mut State, tx| tx.focus(INPUT, true))
        .on_key(|s: &mut State, event: &rune::KeyEvent, tx: &mut Tx| {
            if shortcut(event, tx) {
                if !tx.key_repeat() {
                    hide(s, tx);
                }
                return true;
            }
            let application_cursor = s
                .terminal
                .active()
                .and_then(|tab| tab.session.parser.lock().ok())
                .is_some_and(|parser| parser.screen().application_cursor());
            if let Some(bytes) = super::input::key_bytes(event, tx.key_base(), application_cursor) {
                send(s, &bytes);
            }
            true
        })
        .on_wheel(|s: &mut State, event: WheelEvent, tx: &mut Tx| {
            let mut input = None;
            if let Some(tab) = s.terminal.active()
                && let Ok(mut parser) = tab.session.parser.lock()
            {
                if !tab.retired {
                    input = super::input::wheel_bytes(
                        parser.screen(),
                        &event,
                        (CELL_W, CELL_H),
                        PADDING,
                    );
                }
                if input.is_none()
                    && parser.screen().mouse_protocol_mode() == vt100::MouseProtocolMode::None
                    && !parser.screen().alternate_screen()
                {
                    let current = parser.screen().scrollback();
                    let lines = (event.dy.abs() / CELL_H).ceil() as usize;
                    let offset = if event.dy > 0.0 {
                        current.saturating_add(lines)
                    } else {
                        current.saturating_sub(lines)
                    };
                    parser.screen_mut().set_scrollback(offset);
                }
            }
            if let Some(bytes) = input {
                send(s, &bytes);
            }
            tx.instant();
            true
        })
        .child(content)
}

#[derive(Clone, Copy, PartialEq)]
struct Style {
    fg: Color,
    bg: Color,
    bold: bool,
    underline: bool,
}

fn grid(screen: &Screen, c: &Colors) -> El {
    let (rows, columns) = screen.size();
    let cursor =
        (!screen.hide_cursor() && screen.scrollback() == 0).then(|| screen.cursor_position());
    col().children((0..rows).map(|y| {
        let mut line = row().h(CELL_H);
        let mut run = None;
        let mut words = String::new();
        let mut width = 0;
        for x in 0..columns {
            let Some(cell) = screen.cell(y, x) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let mut fg = ansi(cell.fgcolor(), c.ink);
            let mut bg = ansi(cell.bgcolor(), c.ground);
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg);
            }
            if cell.dim() {
                fg = fg.mix(bg, 0.4);
            }
            if cursor == Some((y, x)) {
                std::mem::swap(&mut fg, &mut bg);
            }
            let style = Style {
                fg,
                bg,
                bold: cell.bold(),
                underline: cell.underline(),
            };
            if let Some(previous) = run
                && (previous != style || cell.is_wide())
            {
                line = line.child(span(previous, std::mem::take(&mut words), width));
                width = 0;
            }
            let value = if cell.has_contents() {
                cell.contents()
            } else {
                " "
            };
            if cell.is_wide() {
                line = line.child(span(style, value.to_owned(), 2));
                run = None;
            } else {
                run = Some(style);
                words.push_str(value);
                width += 1;
            }
        }
        if let Some(style) = run {
            line = line.child(span(style, words, width));
        }
        line
    }))
}

fn span(style: Style, words: String, width: u16) -> El {
    let font = if style.bold {
        ty::MONO_STRONG
    } else {
        ty::MONO
    };
    let mut span = el().w(f32::from(width) * CELL_W).h(CELL_H).fill(style.bg);
    if style.underline {
        span = span.border_sides([0.0, 0.0, 1.0, 0.0], style.fg);
    }
    if !words.trim().is_empty() {
        span = span.child(text(words).no_wrap().color(style.fg).font(font));
    }
    span
}

fn ansi(color: VtColor, default: Color) -> Color {
    const BASE: [[u8; 3]; 16] = [
        [0, 0, 0],
        [205, 49, 49],
        [13, 153, 71],
        [193, 156, 0],
        [36, 114, 200],
        [188, 63, 188],
        [17, 148, 164],
        [229, 229, 229],
        [102, 102, 102],
        [241, 76, 76],
        [35, 209, 139],
        [245, 245, 67],
        [59, 142, 234],
        [214, 112, 214],
        [41, 184, 219],
        [255, 255, 255],
    ];
    const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let [r, g, b] = match color {
        VtColor::Default => return default,
        VtColor::Rgb(r, g, b) => [r, g, b],
        VtColor::Idx(n @ 0..=15) => BASE[usize::from(n)],
        VtColor::Idx(n @ 16..=231) => {
            let n = usize::from(n - 16);
            [CUBE[n / 36], CUBE[(n / 6) % 6], CUBE[n % 6]]
        }
        VtColor::Idx(n) => [8 + (n - 232) * 10; 3],
    };
    let linear = |value| rune::color::srgb_decode(f32::from(value) / 255.0);
    Color {
        r: linear(r),
        g: linear(g),
        b: linear(b),
        a: 1.0,
    }
}

pub(super) fn launcher(s: &State) -> El {
    button(
        "terminal-toggle",
        "Toggle terminal drawer",
        ">_",
        &s.theme.c,
        s.terminal.open,
    )
    .help("Toggle terminal drawer")
    .help_keys(s.keymap.caps(super::super::keymap::Action::Terminal))
    .on_press_tx(|s: &mut State, tx| {
        toggle(s);
        super::focus(s, tx);
    })
}
