use std::rc::Rc;

use falcon_engine::core::{DocId, Engine};
use rune::{AppHandle, Tx};

use super::{State, bell, confirm, modal_open, plot};
use crate::project_manager::jobset;
use crate::shell::feedback::Kind;

#[derive(Default)]
pub struct Leaving {
    quit: Option<Rc<dyn Fn()>>,
    discarded: bool,
    after_exports: bool,
    after_command: bool,
}

impl Leaving {
    pub(super) fn hand_to(&mut self, next: &mut Leaving) {
        next.quit = self.quit.take();
    }
}

pub fn connect(handle: &AppHandle<State>) {
    let quit = handle.clone();
    handle.update_if(move |s, _| {
        s.leaving.quit = Some(Rc::new(move || quit.quit()));
        false
    });
}

fn a_dialog_is_open(s: &State) -> bool {
    let a_window_of_its_own_in_kicad = s.simulator.as_ref().is_some_and(|simulator| simulator.expanded) || s.assign.is_some() || s.footprint_viewer.is_some() || s.symbol_viewer.is_some() || s.image_converter.is_some();
    s.confirm.is_open() || (modal_open(s) && !a_window_of_its_own_in_kicad)
}

fn a_command_is_not_done(s: &State) -> bool {
    super::holds(s) || super::holds_input(s)
}

pub fn holds(s: &State) -> bool {
    a_command_is_not_done(s) || !s.palette.exports.is_empty() || s.saving.is_some() || a_dialog_is_open(s) || s.unsaved_work() || s.waits_for_the_backup() || super::workspace::holds(s)
}

pub fn asked(s: &mut State, _: &mut Tx) {
    ask(s);
}

pub fn after_the_exports(s: &mut State) {
    if std::mem::take(&mut s.leaving.after_exports) {
        ask(s);
    }
}

pub fn after_the_command(s: &mut State) -> bool {
    if !s.leaving.after_command || a_command_is_not_done(s) {
        return false;
    }
    s.leaving.after_command = false;
    ask(s);
    true
}

fn close_settings_dialogs(s: &mut State) -> Option<(&'static str, String)> {
    if s.pcm.as_ref().is_some_and(|pcm| pcm.progress.as_ref().is_some_and(|progress| !progress.finished)) {
        return Some(("Falcon quits when the install is done", "The Plugin and Content Manager is still installing.".into()));
    }
    if s.simulator.as_ref().is_some_and(|simulator| simulator.expanded && simulator.running.is_some()) {
        return Some(("Falcon quits when the simulation is done", "The simulator is still running.".into()));
    }
    if let Some(unanswered) = ask_about_dialog_edits(s) {
        return Some(("Answer the question, then quit again", unanswered.into()));
    }
    s.setup = None;
    s.manager.prompt = None;
    if s.fields_table.is_some() { s.close_fields_table(); }
    if s.pin_table.is_some() { s.close_pin_table(); }
    if s.symbol_checker.is_some() { s.close_symbol_checker(); }
    if s.lib_properties.is_some() { s.close_lib_properties(); }
    if s.pad_table.is_some() { s.close_pad_table(); }
    if s.fp_fields.is_some() { s.close_fp_fields(); }
    if s.lib_links.is_some() { s.close_lib_links(); }
    if s.lib_fields.is_some() { s.close_lib_fields(); }
    if s.simulator.as_ref().is_some_and(|simulator| simulator.expanded) { s.close_simulator(); }
    if s.board_statistics.is_some() { s.close_board_statistics(); }
    if s.embedded_files.is_some() { s.close_embedded_files(); }
    if s.database_settings.is_some() { s.close_database_settings(); }
    if s.syntax_help.is_some() { s.close_syntax_help(); }
    if s.image_converter.is_some() { s.close_image_converter(); }
    if s.remote_symbols.is_some() { s.close_remote_symbols(); }
    if s.check_job.is_some() { s.check_job_close(); }
    if s.render_job.is_some() { s.render_job_close(); }
    if s.job_settings.is_some() { s.job_settings_close(); }
    if s.destination_dialog.is_some() { s.destination_close(); }
    if s.preferences.is_some() { s.close_preferences(); }
    if s.library_tables.is_some() { s.close_library_tables(); }
    if s.configure_paths.is_some() { s.close_configure_paths(); }
    s.edit_advanced_config = None;
    if s.bom_dialog.is_some() { s.close_bom_dialog(); }
    if s.sim_model_dialog.is_some() { s.close_sim_model_dialog(); }
    if s.footprint_viewer.is_some() { s.fpv_close(); }
    if s.symbol_viewer.is_some() { s.sv_close(); }
    if s.viewer3d.export_dialog.is_some() { s.close_export_dialog(); }
    if s.viewer3d.models_panel.is_some() { s.close_footprint_models(); }
    None
}

fn ask_about_dialog_edits(s: &mut State) -> Option<&'static str> {
    if s.rule_editor.is_some() {
        s.close_rule_editor();
        if s.rule_editor.is_some() { s.close_rule_editor(); }
        if s.rule_editor.is_some() { return Some("The rule editor has unsaved changes."); }
    }
    if s.pcm.is_some() {
        s.close_pcm();
        if s.pcm.is_some() { return Some("The Plugin and Content Manager has changes that are not applied."); }
    }
    if s.assign.is_some() {
        s.fp_close();
        if s.assign.is_some() { return Some("Footprint assignment has changes that are not saved."); }
    }
    None
}

fn ask(s: &mut State) {
    if a_command_is_not_done(s) {
        s.leaving.after_command = true;
        return;
    }
    if s.confirm.is_open() {
        return;
    }
    if let Some((title, detail)) = close_settings_dialogs(s) {
        bell::ring();
        s.say(Kind::Refusal { near: None }, title, detail);
        return;
    }
    if let Some(running) = s.palette.exports.first() {
        let (title, detail) = ("Falcon quits when the export is done", format!("{} is still writing {}.", running.title, running.target.display()));
        s.leaving.after_exports = true;
        s.say(Kind::Refusal { near: None }, title, detail);
        return;
    }
    s.manager.shown = false;
    super::workspace::ask_before_quit(s, |s| {
        s.leaving.discarded = true;
        if let Some(quit) = s.leaving.quit.clone() {
            quit();
        }
    });
}

pub fn left(s: &mut State, _: &mut Tx) {
    super::frame::save_current(s);
    s.shutdown_plugin_processes();
    if s.away.is_some() {
        s.waker = None;
        s.take_engine_back();
        s.finish_edit();
    }
    super::palette::form_export::finish(s);
    s.finish_saving();
    let keep = s.unsaved_work() && !s.leaving.discarded;
    s.write_view_settings();
    s.close_autosave(keep);
    crate::project_manager::release(s, keep);
    super::workspace::left(s);
    if let Some(token) = &s.agents.token {
        token.remove();
    }
}

fn library_unsaved(engine: &Engine) -> bool {
    engine.modified().iter().any(|&doc| match doc {
        DocId::SymbolLib(_) => !engine.design().file(doc).as_os_str().is_empty(),
        DocId::Footprint(_) => engine.design().library_footprint(doc).board_origin.is_none(),
        _ => false,
    })
}

impl State {
    pub(crate) fn unsaved_work(&self) -> bool {
        self.unsaved_project() || self.unsaved_jobset().is_some()
    }

    pub(super) fn unsaved_jobset(&self) -> Option<&jobset::Editor> {
        self.manager.editor.as_deref().filter(|editor| editor.dirty())
    }

    pub(super) fn unsaved_project(&self) -> bool {
        self.engine.as_ref().is_some_and(|engine| plot::unsaved(engine) || library_unsaved(engine) || engine.settings_modified()) || (self.symbol_editor.schematic_symbol.is_some() && self.symbol_editor.edited)
    }

    pub(crate) fn before_leaving_the_project(&mut self, then: impl FnOnce(&mut State) + 'static) {
        self.before_dropping_the_project("closing", |s| s.save_now() && !s.unsaved_project(), then);
    }

    pub(crate) fn before_dropping_the_project(&mut self, doing: &'static str, save: impl FnOnce(&mut State) -> bool + 'static, then: impl FnOnce(&mut State) + 'static) {
        self.ask_to_save(doing, save, move |s| {
            s.manager.editor = None;
            s.forget_work_beside_the_frame();
            s.write_view_settings();
            s.close_autosave(false);
            then(s);
        });
    }

    pub(crate) fn before_quitting_the_tab(&mut self, then: impl FnOnce(&mut State) + 'static) {
        self.ask_to_save("closing", |s| s.save_now() && !s.unsaved_project(), then);
    }

    fn ask_to_save(&mut self, doing: &'static str, save: impl FnOnce(&mut State) -> bool + 'static, leave: impl FnOnce(&mut State) + 'static) {
        if self.waits_for_the_backup() {
            self.after_the_backup("Backup running", "Falcon goes on as soon as its backup of the project as it was is ready.", move |s| s.ask_to_save(doing, save, leave));
            return;
        }
        self.finish_saving();
        if self.symbol_editor.schematic_symbol.is_some() && self.symbol_editor.edited {
            return self.can_close_symbol_from_schematic(move |s| s.ask_to_save(doing, save, leave));
        }
        let leave = move |s: &mut State| {
            let Some(editor) = s.unsaved_jobset() else { return leave(s) };
            let name = editor.path.file_name().unwrap_or_default().to_string_lossy();
            let message = format!("Save changes to \"{name}\" before {doing}?");
            confirm::handle_unsaved_changes(s, &message, jobset::save, leave);
        };
        if !self.unsaved_project() {
            return leave(self);
        }
        let name = self.engine.as_ref().and_then(|engine| engine.project.as_ref()?.path.file_name()).map_or_else(|| self.doc.project.clone(), |name| name.to_string_lossy().into_owned());
        confirm::handle_unsaved_changes(self, &format!("Save changes to \"{name}\" before {doing}?"), save, leave);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::shell::engine_away::{Preview, Returned};
    use crate::shell::palette::form_export;
    use crate::shell::plot_board_tests::board_copy;

    fn counted(s: &mut State) -> Rc<Cell<u32>> {
        let quits = Rc::new(Cell::new(0));
        let counted = quits.clone();
        s.leaving.quit = Some(Rc::new(move || counted.set(counted.get() + 1)));
        quits
    }

    #[test]
    fn a_quit_during_an_export_waits_until_the_export_is_done() {
        let mut s = State::blank();
        let quits = counted(&mut s);
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let task = Box::new(move || {
            let _ = wait.recv();
            Ok(Default::default())
        });
        form_export::beside(&mut s, "Export VRML", "board.wrl".into(), false, Vec::new(), task, false, None);
        assert!(holds(&s), "a running export holds the quit");
        asked(&mut s, &mut Tx::default());
        form_export::poll(&mut s);
        assert_eq!(quits.get(), 0);
        assert!(s.ui.toasts.iter().any(|toast| toast.title == "Falcon quits when the export is done" && toast.detail == "Export VRML is still writing board.wrl."));
        release.send(()).unwrap();
        let started = std::time::Instant::now();
        while !s.palette.exports.is_empty() {
            form_export::poll(&mut s);
            assert!(started.elapsed().as_secs() < 30, "the export did not end");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(quits.get(), 1, "Falcon quits by itself after the export");
    }

    #[test]
    fn a_window_that_closes_without_asking_waits_for_the_files_of_a_running_export() {
        let mut s = State::blank();
        let file = crate::test_ref::scratch("leaving-export").join("export");
        let _ = std::fs::remove_file(&file);
        let target = file.clone();
        let task = Box::new(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::fs::write(&target, "whole").map_err(|error| error.to_string())?;
            Ok(Default::default())
        });
        form_export::beside(&mut s, "Export VRML", file.clone(), false, Vec::new(), task, false, None);
        left(&mut s, &mut Tx::default());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "whole");
        assert!(s.palette.exports.is_empty());
        let _ = std::fs::remove_file(file);
    }

    fn held_command(s: &mut State) -> std::sync::mpsc::Sender<()> {
        let (release, wait) = std::sync::mpsc::channel::<()>();
        s.send_away(Preview::None, None, move |_| {
            let _ = wait.recv();
            Returned::Scrubbed(None)
        });
        release
    }

    fn retitle(s: &mut State) {
        let call = falcon_engine::core::Call { command: "schematic.set_page_settings".into(), args: serde_json::json!({ "title": "not saved" }) };
        s.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
    }

    #[test]
    fn a_window_close_during_a_command_waits_for_the_engine_and_then_asks_about_unsaved_edits() {
        for edited in [true, false] {
            let (directory, mut s) = board_copy(if edited { "rv-close-edited" } else { "rv-close-clean" });
            if edited {
                retitle(&mut s);
            }
            let quits = counted(&mut s);
            let release = held_command(&mut s);
            assert!(holds(&s), "a running command holds the window, edited: {edited}");
            asked(&mut s, &mut Tx::default());
            assert!(!s.confirm.is_open() && quits.get() == 0, "nothing is decided while the engine is away");
            release.send(()).unwrap();
            let started = std::time::Instant::now();
            let mut quiet = 0;
            while quiet < 5 {
                crate::shell::poll(&mut s, started.elapsed().as_secs_f64(), &mut Tx::default());
                quiet = if s.away.is_none() { quiet + 1 } else { 0 };
                assert!(started.elapsed().as_secs() < 30, "the command did not end");
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            assert_eq!((s.confirm.is_open(), quits.get()), if edited { (true, 0) } else { (false, 1) }, "edited: {edited}");
            let _ = std::fs::remove_dir_all(directory);
        }
    }

    #[test]
    fn a_window_that_closes_without_asking_takes_the_engine_back_from_a_running_command() {
        let (directory, mut s) = board_copy("rv-close-forced");
        retitle(&mut s);
        let release = held_command(&mut s);
        let ends = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let _ = release.send(());
        });
        left(&mut s, &mut Tx::default());
        assert!(s.engine.is_some() && s.away.is_none() && s.unsaved_work(), "the edits are there for the auto-save copy");
        ends.join().unwrap();
        let _ = std::fs::remove_dir_all(directory);
    }


    #[test]
    fn quitting_with_a_dialog_open_closes_it_and_asks_about_the_work() {
        let mut s = State::blank();
        let quits = counted(&mut s);
        s.open_preferences();
        asked(&mut s, &mut Tx::default());
        assert!(s.preferences.is_none(), "the dialog closes as cancelled");
        assert_eq!(quits.get(), 1, "a clean project quits");
        let (directory, mut s) = board_copy("rv-quit-dialog");
        retitle(&mut s);
        let quits = counted(&mut s);
        s.open_preferences();
        asked(&mut s, &mut Tx::default());
        assert!(s.preferences.is_none(), "the dialog closes as cancelled");
        assert!(s.confirm.is_open(), "the unsaved-work question follows");
        assert_eq!(quits.get(), 0, "the question decides");
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn a_lingering_plugin_process_is_gone_after_the_window_is_left() {
        let (directory, mut s) = board_copy("window-plugin-left");
        s.waker = Some(std::sync::Arc::new(|| {}));
        s.ui.common.api_enable_server = false;
        let folder = directory.join("window");
        std::fs::create_dir_all(&folder).unwrap();
        let (script_name, script) = if cfg!(windows) {
            ("runner.cmd", "@echo off\r\npowershell -NoProfile -Command \"$d='%~dp0'; [IO.File]::WriteAllText($d+'pid.txt', [string][Diagnostics.Process]::GetCurrentProcess().Id); [Console]::Error.WriteLine('FALCON-PLUGIN-RETURNED'); Start-Sleep 3600\"\r\n")
        } else {
            ("runner.sh", "#!/bin/sh\necho $$ > \"$(dirname \"$0\")/pid.txt\"\necho FALCON-PLUGIN-RETURNED >&2\nsleep 3600\n")
        };
        let script_path = folder.join(script_name);
        std::fs::write(&script_path, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        s.ui.common.api_interpreter_path = script_path.to_string_lossy().into_owned();
        s.plugins.entries = vec![crate::shell::plugin_runner::Entry { index: 0, name: "Window plugin".to_owned(), category: String::new(), class_name: String::new(), description: String::new(), path: String::new(), show_toolbar_button: false }];
        s.run_plugin(0);
        let started = std::time::Instant::now();
        while s.plugin_runs() && started.elapsed() < std::time::Duration::from_secs(5) {
            s.take_plugin_run();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!s.plugin_runs(), "the run finishes at the marker");
        assert!(!s.plugins.lingering.is_empty(), "the process is lingering");
        let pid: u32 = std::fs::read_to_string(folder.join("pid.txt")).expect("the process wrote its pid").trim().parse().expect("the pid is a number");
        left(&mut s, &mut Tx::default());
        let alive = |pid: u32| -> bool {
            #[cfg(unix)]
            {
                std::process::Command::new("kill").args(["-0", &pid.to_string()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|status| status.success())
            }
            #[cfg(windows)]
            {
                std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"]).output().is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains(&pid.to_string()))
            }
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < deadline && alive(pid) {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(!alive(pid), "the lingering process ended when the window was left");
        let _ = std::fs::remove_dir_all(&directory);
    }
}
