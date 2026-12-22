use std::path::Path;

use serde_json::{Value, json};

use crate::dialogs::session_only;

pub const LABEL: &str = "Move (M) keeps wires attached";

pub fn load(dir: &Path) -> bool {
    crate::falcon_json::read(dir).pointer("/schematic/move_keeps_wires").and_then(Value::as_bool).unwrap_or(true)
}

pub fn save(dir: &Path, keeps: bool) -> std::io::Result<()> {
    crate::falcon_json::update(dir, |settings| settings["schematic"]["move_keeps_wires"] = json!(keeps)).map_err(std::io::Error::other)
}

pub fn at_start() -> bool {
    if session_only() {
        return true;
    }
    falcon_engine::project::user_settings_dir().is_none_or(|dir| load(&dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_keep_their_wires_until_the_user_asks_for_kicads_plain_move() {
        let dir = crate::test_ref::scratch("wires");
        assert!(load(&dir));
        crate::preferences::appearance::save(&dir, crate::theme::Appearance::Cold).unwrap();
        save(&dir, false).unwrap();
        assert!(!load(&dir));
        assert_eq!(crate::preferences::appearance::load(&dir), crate::theme::Appearance::Cold, "the other Falcon settings stay");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
