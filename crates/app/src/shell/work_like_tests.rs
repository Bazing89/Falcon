use std::fs;

use falcon_app::canvas::Gesture;
use falcon_engine::project::{carry_over, env_vars::Environment};
use rune::{Key, KeyEvent, Tx, WheelEvent};

use super::habits::Habits;
use super::keymap::{Action, Area, Preset};
use super::{State, palette, stage};
use crate::first_run::FirstRun;
use crate::connect_agents::Agents;

const HOTKEYS: &str = "pcbnew.InteractiveRouter.SingleTrack\tQ\t\n";

#[test]
fn work_like_kicad_sets_keys_scroll_and_motion_and_work_like_falcon_restores_them() {
    let dir = crate::test_ref::scratch("work-like");
    let common = b"{\"meta\":{\"version\":4}}\n";
    fs::write(dir.join("kicad_common.json"), common).unwrap();
    fs::write(dir.join("user.hotkeys"), HOTKEYS).unwrap();
    let mut s = State::blank();
    s.open_preferences();
    s.run(Action::WorkLikeKicad);
    s.close_preferences();
    assert_eq!((s.keymap.preset, s.ui.habits), (Preset::Falcon, Habits::FALCON));
    for (action, preset, name, on) in [
        (Action::WorkLikeKicad, Preset::KiCad, "kicad", false),
        (Action::WorkLikeFalcon, Preset::Falcon, "falcon", true),
    ] {
        s.open_preferences();
        s.run(action);
        s.preferences_ok_in(Some(&dir));
        assert_eq!(s.ui.toasts.len(), 1);
        assert_eq!(s.ui.toasts[0].action, (!on).then_some(("See what differs", Action::ComingFromKicad)));
        assert_eq!(s.keymap.preset, preset);
        assert_eq!(s.ui.habits, Habits { two_finger_pans: on, smooth_motion: on, steady_zoom: on });
        let q = KeyEvent { key: Key::Text("q".to_owned()), mods: Default::default() };
        assert_eq!(s.keymap.actions(&q, &Tx::default(), Area::Board).contains(&Action::RouteSingleTrack), !on);
        let settings: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("kelvin.json")).unwrap()).unwrap();
        assert_eq!(settings["keymap"]["preset"], name);
        assert_eq!(settings["habits"]["two_finger_pans"], on);
        assert_eq!(settings["habits"]["smooth_motion"], on);
        assert_eq!(settings["habits"]["steady_zoom"], on);
        assert_eq!(fs::read(dir.join("kicad_common.json")).unwrap(), common);
        assert_eq!(fs::read_to_string(dir.join("user.hotkeys")).unwrap(), HOTKEYS);
        for canvas in &mut s.canvases {
            canvas.fly_to(([100.0, 200.0], canvas.points_per_nm), crate::theme::motion::SLOW.into());
            assert_eq!(canvas.flying(), on);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_two_commands_are_disabled_when_nothing_would_change() {
    let mut s = State::blank();
    for (current, other) in [(Action::WorkLikeKicad, Action::WorkLikeFalcon), (Action::WorkLikeFalcon, Action::WorkLikeKicad)] {
        s.run(current);
        assert_eq!(palette::reason_for_action(&s, current), Some("Already on."));
        assert_eq!(palette::reason_for_action(&s, other), None);
        s.ui.habits.smooth_motion = !s.ui.habits.smooth_motion;
        assert_eq!(palette::reason_for_action(&s, current), None);
    }
}

#[test]
fn a_precise_scroll_zooms_after_work_like_kicad() {
    let mut s = State::blank();
    let wheel = WheelEvent::new(0.0, 10.0).precise(true);
    if cfg!(target_os = "macos") {
        assert_eq!(stage::scroll(&s).gestures(&wheel), [Gesture::Pan(0.0, 10.0)]);
    }
    s.run(Action::WorkLikeKicad);
    let scroll = stage::scroll(&s);
    assert!(!scroll.touchpad_pans);
    assert_eq!(scroll.gestures(&wheel), [Gesture::Zoom(if cfg!(target_os = "linux") { 10 } else { 30 })]);
}

#[test]
fn the_first_run_import_with_keys_applies_the_whole_switch() {
    let base = crate::test_ref::scratch("work-like-import");
    let source = base.join("kicad/10.0");
    let dir = base.join("falcon/10.0");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("kicad_common.json"), r#"{"meta":{"version":4}}"#).unwrap();
    fs::write(source.join("user.hotkeys"), HOTKEYS).unwrap();
    for (name, table) in [("sym-lib-table", "sym_lib_table"), ("fp-lib-table", "fp_lib_table"), ("design-block-lib-table", "design_block_lib_table")] {
        fs::write(source.join(name), format!("({table} (version 7))")).unwrap();
    }
    let mut open = FirstRun::new(dir.clone(), Environment::new(), Agents::default()).unwrap();
    open.take_found(vec![carry_over::look(&source).unwrap()]);
    open.boards.clear();
    let mut s = State::blank();
    s.open_first_run(open);
    for _ in 0..3 {
        s.first_run_primary(false);
    }
    assert_eq!(fs::read_to_string(dir.join("user.hotkeys")).unwrap(), HOTKEYS);
    assert!(s.first_run.is_none());
    assert_eq!((s.keymap.preset, s.ui.habits), (Preset::KiCad, Habits::KICAD));
    assert_eq!(s.ui.toasts.len(), 1);
    assert_eq!(s.ui.toasts[0].action, Some(("See what differs", Action::ComingFromKicad)));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn steady_zoom_follows_the_work_like_switch_and_the_zoom_speed_scales_its_step() {
    let mut s = State::blank();
    assert_eq!(stage::scroll(&s).steady, Some(1.0), "automatic speed is one 1.2 step per notch");
    s.ui.common.input_zoom_speed_auto = false;
    s.ui.common.input_zoom_speed = 10;
    assert_eq!(stage::scroll(&s).steady, Some(2.0));
    s.ui.common.input_zoom_speed = 5;
    assert_eq!(stage::scroll(&s).steady, Some(1.0));
    s.run(Action::WorkLikeKicad);
    assert_eq!(stage::scroll(&s).steady, None, "KiCad's controller keeps the zoom after Work like KiCad");
    s.run(Action::WorkLikeFalcon);
    assert_eq!(stage::scroll(&s).steady, Some(1.0));
}

#[test]
fn the_steady_zoom_switch_on_the_mouse_page_is_saved_and_greys_the_acceleration_it_replaces() {
    use crate::preferences::pages::{PAGES, Row};

    let dir = crate::test_ref::scratch("steady-zoom-switch");
    let page = PAGES.iter().position(|page| page.title == "Mouse and Touchpad").unwrap();
    let steady = PAGES[page].rows.iter().position(|row| matches!(row, Row::Habit(_, "steady_zoom"))).unwrap();
    let acceleration = PAGES[page].rows.iter().position(|row| matches!(row, Row::Check(_, "input.zoom_acceleration"))).unwrap();
    let mut s = State::blank();
    s.open_preferences();
    assert!(s.preferences.as_ref().unwrap().greyed(page, acceleration), "acceleration is ignored while zoom is steady");
    s.preferences_toggle(page, steady);
    assert!(!s.preferences.as_ref().unwrap().greyed(page, acceleration));
    s.preferences_ok_in(Some(&dir));
    assert!(!s.ui.habits.steady_zoom);
    assert!(s.ui.habits.two_finger_pans, "the touchpad switch is a separate choice");
    assert_eq!(stage::scroll(&s).steady, None);
    let settings: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("kelvin.json")).unwrap()).unwrap();
    assert_eq!(settings["habits"]["steady_zoom"], false);
    assert_eq!(settings["habits"]["two_finger_pans"], true);
    fs::remove_dir_all(dir).unwrap();
}
