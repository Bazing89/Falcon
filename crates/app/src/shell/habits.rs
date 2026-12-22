use std::path::Path;

use serde_json::{Value, json};

use super::{State, feedback, keymap};
use super::keymap::{Action, Preset};

#[derive(PartialEq)]
enum Profile {
    New,
    Existing,
    Chose(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habits {
    pub two_finger_pans: bool,
    pub smooth_motion: bool,
    pub steady_zoom: bool,
}

impl Habits {
    pub const KICAD: Self = Self { two_finger_pans: false, smooth_motion: false, steady_zoom: false };
    pub const FALCON: Self = Self { two_finger_pans: true, smooth_motion: true, steady_zoom: true };

    fn profile(dir: &Path) -> Profile {
        match crate::falcon_json::read(dir)["keymap"]["preset"].as_str() {
            Some("kicad") => Profile::Chose(false),
            Some("falcon") => Profile::Chose(true),
            _ if dir.join("kicad_common.json").exists() => Profile::Existing,
            _ => Profile::New,
        }
    }

    pub(crate) fn defaults(dir: Option<&Path>) -> Habits {
        let falcon = dir.is_none_or(|dir| !matches!(Self::profile(dir), Profile::Chose(false) | Profile::Existing));
        Habits { two_finger_pans: falcon, smooth_motion: true, steady_zoom: falcon }
    }

    pub fn load(dir: Option<&Path>) -> Habits {
        let mut habits = Self::defaults(dir);
        let Some(dir) = dir else { return habits };
        let stored = crate::update_notice::section(dir, "habits");
        let flag = |key: &str| stored.get(key).and_then(Value::as_bool);
        if let Some(on) = flag("two_finger_pans") {
            habits.two_finger_pans = on;
            habits.steady_zoom = on;
        }
        if let Some(on) = flag("smooth_motion") {
            habits.smooth_motion = on;
        }
        if let Some(on) = flag("steady_zoom") {
            habits.steady_zoom = on;
        }
        if stored.is_empty() && Self::profile(dir) == Profile::New {
            habits.save(dir);
        }
        habits
    }

    pub fn save(&self, dir: &Path) {
        if let Err(error) = crate::falcon_json::update(dir, |settings| {
            let section = &mut settings["habits"];
            if !section.is_object() {
                *section = json!({});
            }
            section["two_finger_pans"] = json!(self.two_finger_pans);
            section["smooth_motion"] = json!(self.smooth_motion);
            section["steady_zoom"] = json!(self.steady_zoom);
        }) {
            eprintln!("falcon: navigation settings could not be saved: {error}");
        }
    }

    pub(crate) fn value(&self, key: &str) -> bool {
        match key {
            "two_finger_pans" => self.two_finger_pans,
            "smooth_motion" => self.smooth_motion,
            "steady_zoom" => self.steady_zoom,
            _ => false,
        }
    }

    pub(crate) fn set_value(&mut self, key: &str, on: bool) {
        match key {
            "two_finger_pans" => self.two_finger_pans = on,
            "smooth_motion" => self.smooth_motion = on,
            "steady_zoom" => self.steady_zoom = on,
            _ => {}
        }
    }
}

impl State {
    pub(super) fn switch_keymap(&mut self) {
        let preset = if self.keymap.preset == Preset::Falcon { Preset::KiCad } else { Preset::Falcon };
        self.use_keymap(preset);
        self.say(feedback::Kind::Info, "Keymap", format!("{}. Every tooltip and hint follows it.", preset.name()));
    }

    pub(crate) fn work_like(&mut self, kicad: bool, quiet: bool) {
        let (preset, habits) = if kicad { (Preset::KiCad, Habits::KICAD) } else { (Preset::Falcon, Habits::FALCON) };
        if !quiet && let Some(p) = self.preferences.as_mut() {
            p.work_like = Some(preset);
            p.habits = habits;
            return;
        }
        self.work_like_in(preset, habits, quiet, keymap::session_settings_dir().as_deref());
    }

    pub(crate) fn work_like_in(&mut self, preset: Preset, habits: Habits, quiet: bool, dir: Option<&Path>) {
        self.use_keymap_in(preset, dir);
        self.ui.habits = habits;
        if let Some(dir) = dir {
            habits.save(dir);
        }
        self.apply_habits();
        if quiet {
            return;
        }
        let title = "Keymap, scroll and motion";
        match preset {
            Preset::KiCad if habits == Habits::KICAD => self.say_with_action(title, "Keys, scroll and motion now follow KiCad. Work like Falcon undoes it.", ("See what differs", Action::ComingFromKicad)),
            Preset::Falcon if habits == Habits::FALCON => self.say(feedback::Kind::Info, title, "Keys, scroll and motion are Falcon's again."),
            _ => {}
        }
    }

    pub(crate) fn apply_habits(&mut self) {
        for canvas in &mut self.canvases {
            canvas.set_smooth(self.ui.habits.smooth_motion);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kicad_navigation() -> Habits {
        Habits { two_finger_pans: false, smooth_motion: true, steady_zoom: false }
    }

    #[test]
    fn a_new_profile_gets_falcon_navigation_and_a_common_settings_file_written_later_does_not_change_it() {
        let dir = crate::test_ref::scratch("habits-new-profile");
        assert_eq!(Habits::load(Some(&dir)), Habits::FALCON);
        std::fs::write(dir.join("kicad_common.json"), b"{}").unwrap();
        assert_eq!(Habits::load(Some(&dir)), Habits::FALCON, "the first load pinned the choice in kelvin.json");
        assert_eq!(Habits::load(None), Habits::FALCON);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_existing_profile_with_only_a_common_settings_file_keeps_its_kicad_scroll_and_zoom() {
        let dir = crate::test_ref::scratch("habits-existing-profile");
        std::fs::write(dir.join("kicad_common.json"), b"{}").unwrap();
        assert_eq!(Habits::load(Some(&dir)), kicad_navigation());
        assert!(!dir.join("kelvin.json").exists(), "an ambiguous upgrade writes nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_saved_preset_or_habit_wins_over_the_presence_of_a_common_settings_file() {
        let dir = crate::test_ref::scratch("habits-explicit");
        std::fs::write(dir.join("kicad_common.json"), b"{}").unwrap();
        crate::update_notice::remember_in(&dir, "keymap", "preset", json!("falcon"));
        assert_eq!(Habits::load(Some(&dir)), Habits::FALCON, "an explicit Falcon preset");
        let other = crate::test_ref::scratch("habits-explicit-kicad");
        crate::update_notice::remember_in(&other, "keymap", "preset", json!("kicad"));
        assert_eq!(Habits::load(Some(&other)), kicad_navigation(), "an explicit KiCad preset, with no KiCad file");
        crate::update_notice::remember_in(&other, "habits", "steady_zoom", json!(true));
        assert_eq!(Habits::load(Some(&other)), Habits { steady_zoom: true, ..kicad_navigation() }, "a saved habit beats the preset");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn a_habits_section_saved_before_steady_zoom_existed_keeps_the_choice_it_made_for_scroll() {
        let dir = crate::test_ref::scratch("habits-before-steady");
        crate::update_notice::remember_in(&dir, "habits", "two_finger_pans", json!(true));
        crate::update_notice::remember_in(&dir, "habits", "smooth_motion", json!(false));
        assert_eq!(Habits::load(Some(&dir)), Habits { two_finger_pans: true, smooth_motion: false, steady_zoom: true });
        crate::update_notice::remember_in(&dir, "habits", "two_finger_pans", json!(false));
        assert_eq!(Habits::load(Some(&dir)), Habits { two_finger_pans: false, smooth_motion: false, steady_zoom: false });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn habits_are_stored_in_their_own_section_and_the_rest_of_falcon_json_stays() {
        let dir = crate::test_ref::scratch("habits-store");
        let kicad = b"kicad_common.json is written by KiCad alone";
        std::fs::write(dir.join("kicad_common.json"), kicad).unwrap();
        crate::preferences::appearance::save(&dir, crate::theme::Appearance::Cold).unwrap();
        let habits = Habits { two_finger_pans: true, smooth_motion: false, steady_zoom: false };
        habits.save(&dir);
        assert_eq!(Habits::load(Some(&dir)), habits);
        assert_eq!(crate::preferences::appearance::load(&dir), crate::theme::Appearance::Cold, "the appearance section of kelvin.json stays");
        assert_eq!(std::fs::read(dir.join("kicad_common.json")).unwrap(), kicad, "kicad_common.json is untouched byte for byte");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
