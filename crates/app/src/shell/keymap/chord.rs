use falcon_engine::action::hotkeys_basic::*;

pub fn kicad_chord(code: i32) -> Option<String> {
    if code <= 0 {
        return None;
    }
    let key = code & !MD_MODIFIER_MASK;
    let name = match key {
        WXK_BACK => "backspace".to_owned(),
        WXK_TAB => "tab".to_owned(),
        WXK_RETURN | WXK_NUMPAD_ENTER => "enter".to_owned(),
        WXK_ESCAPE => "escape".to_owned(),
        WXK_SPACE => "space".to_owned(),
        WXK_DELETE => "delete".to_owned(),
        WXK_END => "end".to_owned(),
        WXK_HOME => "home".to_owned(),
        WXK_LEFT => "left".to_owned(),
        WXK_UP => "up".to_owned(),
        WXK_RIGHT => "right".to_owned(),
        WXK_DOWN => "down".to_owned(),
        WXK_INSERT => "insert".to_owned(),
        WXK_PAGEUP => "pageup".to_owned(),
        WXK_PAGEDOWN => "pagedown".to_owned(),
        WXK_F1..=WXK_F24 => format!("f{}", key - WXK_F1 + 1),
        _ => match u8::try_from(key).ok().map(char::from)? {
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase().to_string(),
            '+' => "plus".to_owned(),
            '=' => "equal".to_owned(),
            '-' => "minus".to_owned(),
            '_' => "shift+minus".to_owned(),
            ',' => "comma".to_owned(),
            '<' => "shift+comma".to_owned(),
            '.' => "period".to_owned(),
            '>' => "shift+period".to_owned(),
            '/' => "slash".to_owned(),
            '?' => "shift+slash".to_owned(),
            '\\' => "backslash".to_owned(),
            '|' => "shift+backslash".to_owned(),
            '`' => "backquote".to_owned(),
            '~' => "shift+backquote".to_owned(),
            ';' => "semicolon".to_owned(),
            ':' => "shift+semicolon".to_owned(),
            '\'' => "quote".to_owned(),
            '"' => "shift+quote".to_owned(),
            '[' => "bracketleft".to_owned(),
            '{' => "shift+bracketleft".to_owned(),
            ']' => "bracketright".to_owned(),
            '}' => "shift+bracketright".to_owned(),
            '!' => "shift+1".to_owned(),
            '@' => "shift+2".to_owned(),
            '#' => "shift+3".to_owned(),
            '$' => "shift+4".to_owned(),
            '%' => "shift+5".to_owned(),
            '^' => "shift+6".to_owned(),
            '&' => "shift+7".to_owned(),
            '*' => "shift+8".to_owned(),
            '(' => "shift+9".to_owned(),
            ')' => "shift+0".to_owned(),
            _ => return None,
        },
    };
    let mut chord = String::new();
    for (bit, word) in [(MD_CTRL, "mod+"), (MD_ALT, "alt+"), (MD_SHIFT, "shift+")] {
        if code & bit != 0 && !name.starts_with(word) {
            chord.push_str(word);
        }
    }
    chord.push_str(&name);
    Some(chord)
}
