use std::path::{Path, PathBuf};

use kelvin_engine::project::carry_over::{self, Problem, Scan};
use kelvin_engine::project::env_vars::{Environment, versioned_env_var_name};
use kelvin_engine::project::library_table::LibraryTableType;
use kelvin_engine::project::start_wizard::invalid_global_tables;

use super::{Blocked, FirstRun, Step};
use crate::connect_agents::Agents;
use crate::shell::State;
use crate::shell::keymap::Preset;

fn environment(base: &Path) -> Environment {
    let templates = base.join("templates");
    std::fs::create_dir_all(&templates).unwrap();
    std::fs::write(templates.join("sym-lib-table"), "(sym_lib_table\n)\n").unwrap();
    std::fs::write(templates.join("fp-lib-table"), "(fp_lib_table\n)\n").unwrap();
    std::fs::write(templates.join("design-block-lib-table"), "(design_block_lib_table\n)\n").unwrap();
    let mut environment = Environment::new();
    environment.set(&versioned_env_var_name("TEMPLATE_DIR"), &templates.to_string_lossy());
    environment
}

fn open(name: &str) -> (State, PathBuf, Environment) {
    let base = crate::test_ref::scratch(name);
    let dir = base.join("settings");
    let environment = environment(&base);
    let mut s = State::blank();
    let first_run = FirstRun::new(dir.clone(), environment.clone(), Agents::default()).expect("an empty settings folder needs the first run");
    s.open_first_run(first_run);
    (s, dir, environment)
}

#[test]
fn start_fresh_leaves_a_valid_settings_folder_so_the_screen_does_not_return() {
    let (mut s, dir, environment) = open("first-run-fresh");
    s.first_run_start_fresh();
    assert!(s.first_run.is_none(), "Start fresh closes the screen");
    assert_eq!(invalid_global_tables(&dir), Vec::<LibraryTableType>::new());
    assert!(FirstRun::new(dir, environment, Agents::default()).is_none(), "the next launch does not ask again");
}

#[test]
fn a_failed_part_keeps_the_screen_and_names_the_file() {
    let (mut s, dir, _) = open("first-run-failed");
    let source = crate::test_ref::scratch("first-run-failed-kicad").join("kicad").join("10.0");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("kicad_common.json"), "{\"meta\":{\"version\":4}}").unwrap();
    std::fs::write(source.join("pcbnew.json"), "{}").unwrap();
    std::fs::create_dir_all(dir.join("pcbnew.json")).unwrap();
    let found = carry_over::look(&source).expect("a KiCad folder");
    s.first_run.as_mut().unwrap().take_found(vec![found]);
    for _ in 0..3 {
        s.first_run_primary(false);
    }
    let first_run = s.first_run.as_ref().expect("a failed copy keeps the screen");
    assert_eq!(first_run.step, Step::Failed);
    assert!(first_run.failures.iter().any(|failure| failure.file.ends_with("pcbnew.json")), "the file is named: {:?}", first_run.failures);
}

#[test]
fn a_scan_with_no_kicad_an_unreadable_folder_or_only_a_newer_one_picks_its_state() {
    let (mut s, _, _) = open("gate-states");
    let first_run = s.first_run.as_mut().unwrap();
    first_run.take_scan(Scan::default(), None);
    assert_eq!(first_run.blocked, Some(Blocked::NoKicad));
    first_run.take_scan(Scan { unreadable: vec![Problem::Unreadable { path: PathBuf::from("/x/kicad/10.0"), error: "Permission denied".to_owned() }], too_new: vec!["KiCad 11.0".to_owned()], ..Scan::default() }, None);
    assert_eq!(first_run.blocked, Some(Blocked::Unreadable), "an unreadable folder is reported before a newer KiCad");
    first_run.take_scan(Scan { too_new: vec!["KiCad 11.0".to_owned()], ..Scan::default() }, None);
    assert_eq!(first_run.blocked, Some(Blocked::TooNew));
}

#[test]
fn cancelling_bring_it_again_leaves_the_settings_folder_unchanged() {
    let (mut s, dir, environment) = open("again-cancel");
    s.first_run_start_fresh();
    std::fs::remove_file(dir.join("kicad_common.json")).unwrap();
    let again = FirstRun::new_forced(dir.clone(), environment, Agents::default(), true);
    s.open_first_run(again);
    s.first_run_cancel();
    assert!(s.first_run.is_none(), "Cancel closes the screen");
    assert!(!dir.join("kicad_common.json").exists(), "Cancel writes no settings");
}

#[test]
fn showing_the_screen_again_keeps_the_keymap_preset_and_terminal_drawer() {
    let (mut s, dir, environment) = open("shown-again");
    s.first_run_start_fresh();
    s.keymap.preset = Preset::KiCad;
    s.terminal.open = true;
    s.open_first_run(FirstRun::new_forced(dir, environment, Agents::default(), false));
    let source = crate::test_ref::scratch("shown-again-kicad").join("kicad").join("10.0");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("kicad_common.json"), "{\"meta\":{\"version\":4}}").unwrap();
    s.first_run.as_mut().unwrap().take_found(vec![carry_over::look(&source).expect("a KiCad folder")]);
    s.first_run_primary(false);
    s.first_run_start_fresh();
    assert!(s.first_run.is_none());
    assert_eq!(s.keymap.preset, Preset::KiCad, "a preset the user chose is not reset");
    assert!(s.terminal.open, "the terminal drawer is not replaced by first-run state");
}

fn snapshot(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(path.strip_prefix(root).unwrap().to_path_buf(), std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    if dir.exists() {
        walk(dir, dir, &mut out);
    }
    out
}

#[test]
fn removing_what_was_brought_over_restores_the_files_and_forgets_the_brought_preset() {
    let (mut s, dir, environment) = open("remove-restores");
    s.first_run_start_fresh();
    let own = snapshot(&dir);
    let source = crate::test_ref::scratch("remove-restores-kicad").join("kicad").join("10.0");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("kicad_common.json"), "{\"meta\":{\"version\":4}}").unwrap();
    std::fs::write(source.join("pcbnew.json"), "{}").unwrap();
    std::fs::write(source.join("user.hotkeys"), "{}").unwrap();
    carry_over::bring_over(&dir, &source, carry_over::Parts { settings: true, keys: true, colours: true, libraries: true });
    assert!(dir.join("carry-over.json").exists(), "the import left its ledger");
    s.keymap.preset = Preset::KiCad;
    s.load_app_settings();
    let ledger = carry_over::read_ledger(&dir).unwrap().expect("the ledger reads back");
    s.open_first_run(FirstRun::report(dir.clone(), environment.clone(), ledger));
    s.first_run_remove();
    assert!(s.first_run.is_none(), "Remove closes the report");
    assert_eq!(snapshot(&dir), own, "the user's files are back byte for byte");
    assert!(carry_over::read_ledger(&dir).unwrap().is_none(), "the ledger is gone");
    assert_eq!(s.keymap.preset, Preset::Kelvin, "the brought preset is forgotten");
}

#[test]
fn quit_works_while_the_first_run_screen_is_open() {
    let (s, _, _) = open("first-run-quit");
    assert!(!crate::shell::leaving::holds(&s), "nothing keeps the window open on the first run");
}
