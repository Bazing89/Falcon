use rune::{Key, KeyEvent};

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
