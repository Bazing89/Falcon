use rune::{Key, KeyEvent};
use vt100::{MouseProtocolEncoding, MouseProtocolMode, Screen};

pub(super) fn wheel_bytes(
    screen: &Screen,
    event: &rune::WheelEvent,
    cell: (f32, f32),
    padding: f32,
) -> Option<Vec<u8>> {
    if event.dy == 0.0 {
        return None;
    }
    let count = ((event.dy.abs() / cell.1).ceil() as usize).min(1000);
    if screen.mouse_protocol_mode() != MouseProtocolMode::None {
        let (rows, cols) = screen.size();
        let x = (((event.x - padding) / cell.0).floor().max(0.0) as u16)
            .min(cols.saturating_sub(1))
            + 1;
        let y = (((event.y - padding) / cell.1).floor().max(0.0) as u16)
            .min(rows.saturating_sub(1))
            + 1;
        let button = if event.dy > 0.0 { 64 } else { 65 }
            + 4 * u8::from(event.mods.shift)
            + 8 * u8::from(event.mods.alt)
            + 16 * u8::from(event.mods.ctrl);
        let report = match screen.mouse_protocol_encoding() {
            MouseProtocolEncoding::Sgr => format!("\x1b[<{button};{x};{y}M").into_bytes(),
            MouseProtocolEncoding::Default if x <= 223 && y <= 223 => {
                vec![27, b'[', b'M', button + 32, (x + 32) as u8, (y + 32) as u8]
            }
            MouseProtocolEncoding::Utf8 if x <= 2015 && y <= 2015 => format!(
                "\x1b[M{}{}{}",
                char::from(button + 32),
                char::from_u32(u32::from(x) + 32)?,
                char::from_u32(u32::from(y) + 32)?
            )
            .into_bytes(),
            _ => return None,
        };
        return Some(report.repeat(count));
    }
    if screen.alternate_screen() {
        let prefix = if screen.application_cursor() {
            b'O'
        } else {
            b'['
        };
        return Some([27, prefix, if event.dy > 0.0 { b'A' } else { b'B' }].repeat(count));
    }
    None
}

pub(super) fn key_bytes(
    event: &KeyEvent,
    key_base: Option<char>,
    application_cursor: bool,
) -> Option<Vec<u8>> {
    let mods = event.mods;
    if mods.ctrl
        && !mods.alt
        && let Some(byte) = key_base.and_then(control)
    {
        return Some(vec![byte]);
    }
    let bytes = match &event.key {
        Key::Text(text) if mods.ctrl && !mods.alt => {
            return control(text.chars().next()?).map(|byte| vec![byte]);
        }
        Key::Text(text) if !mods.cmd || (mods.ctrl && mods.alt) => {
            return Some(text.as_bytes().to_vec());
        }
        Key::Command(character) if mods.ctrl => return control(*character).map(|byte| vec![byte]),
        Key::Enter => "\r",
        Key::Backspace => "\x7f",
        Key::Insert => "\x1b[2~",
        Key::Delete => "\x1b[3~",
        Key::PageUp => "\x1b[5~",
        Key::PageDown => "\x1b[6~",
        Key::Tab if mods.shift => "\x1b[Z",
        Key::Tab => "\t",
        Key::Escape => "\x1b",
        Key::Function(n @ 1..=4) => return Some(vec![27, b'O', b'P' + *n - 1]),
        Key::Function(n @ 5..=12) => {
            return Some(
                format!(
                    "\x1b[{}~",
                    [15, 17, 18, 19, 20, 21, 23, 24][usize::from(*n - 5)]
                )
                .into_bytes(),
            );
        }
        Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End => {
            let final_byte = match event.key {
                Key::Left => 'D',
                Key::Right => 'C',
                Key::Up => 'A',
                Key::Down => 'B',
                Key::Home => 'H',
                _ => 'F',
            };
            let modifier =
                1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(mods.ctrl);
            return Some(if modifier != 1 {
                format!("\x1b[1;{modifier}{final_byte}").into_bytes()
            } else {
                vec![
                    27,
                    if application_cursor { b'O' } else { b'[' },
                    final_byte as u8,
                ]
            });
        }
        _ => return None,
    };
    Some(bytes.as_bytes().to_vec())
}

pub(super) fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if bracketed {
        format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', "")).into_bytes()
    } else {
        text.as_bytes().to_vec()
    }
}

fn control(character: char) -> Option<u8> {
    match character.to_ascii_lowercase() {
        lower @ 'a'..='z' => Some(lower as u8 - b'a' + 1),
        ' ' | '@' => Some(0),
        '['..='_' => Some(character as u8 - b'[' + 27),
        '?' => Some(127),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_reports_requested_mouse_protocol_and_alternate_screen() {
        let mut parser = vt100::Parser::new(24, 80, 100);
        let up = rune::WheelEvent::new(0.0, 16.0).at(23.0, 40.0);
        assert_eq!(wheel_bytes(parser.screen(), &up, (7.2, 16.0), 8.0), None);
        parser.process(b"\x1b[?1000h\x1b[?1006h");
        assert_eq!(
            wheel_bytes(parser.screen(), &up, (7.2, 16.0), 8.0),
            Some(b"\x1b[<64;3;3M".to_vec())
        );
        let down = rune::WheelEvent::new(0.0, -32.0).at(8.0, 8.0);
        assert_eq!(
            wheel_bytes(parser.screen(), &down, (7.2, 16.0), 8.0),
            Some(b"\x1b[<65;1;1M\x1b[<65;1;1M".to_vec())
        );
        parser.process(b"\x1b[?1006l");
        assert_eq!(
            wheel_bytes(parser.screen(), &up, (7.2, 16.0), 8.0),
            Some(b"\x1b[M`##".to_vec())
        );
        parser.process(b"\x1b[?1000l\x1b[?1049h\x1b[?1h");
        assert_eq!(
            wheel_bytes(parser.screen(), &up, (7.2, 16.0), 8.0),
            Some(b"\x1bOA".to_vec())
        );
    }
}
