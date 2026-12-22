use std::path::{Path, PathBuf};

use falcon_engine::core::Engine;
use falcon_engine::fab::choice;
use falcon_engine::jobs::jobset::Jobset;
use falcon_engine::pcb::design_settings::BoardDesignSettings;
use falcon_engine::project::backup::{AutoBackup, BackupFormat, BackupLocation};
use falcon_engine::project::template::{Category, ProjectTemplate, ensure_default_project_template};

use super::{Ask, Pane, jobset, open, open_directory};
use crate::shell::keymap::{Action, Scope};
use crate::shell::State;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = crate::test_ref::scratch(&format!("control-{name}"));
        Scratch(dir)
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn row_of(s: &State, action: Action) -> (&'static str, Scope) {
    let binding = s.keymap.binding(action);
    (binding.id, binding.scope)
}

#[test]
fn kicad_control_newjobs_asks_for_a_file_and_replaces_an_existing_one_with_an_empty_jobset_that_opens() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::NewJobset), ("kicad.Control.newJobs", Scope::Everywhere));
    s.run(Action::NewJobset);
    assert_eq!(s.manager.ask, Some(Ask::NewJobset));

    let scratch = Scratch::new("newjobs");
    let path = scratch.file("release.kicad_jobset", "not a jobset");
    jobset::create(&mut s, &path);
    let written = std::fs::read_to_string(&path).unwrap();
    let parsed = Jobset::parse(&written).expect("the file is a jobset now");
    assert!(parsed.jobs.is_empty() && parsed.destinations.is_empty());
    let editor = s.manager.editor.as_ref().expect("the new jobset is open");
    assert!(editor.path == path && s.manager.pane == Pane::Jobset && !editor.dirty());
}

#[test]
fn failing_to_create_a_replacement_jobset_keeps_the_previous_file() {
    let scratch = Scratch::new("jobset-replace");
    let path = scratch.0.canonicalize().unwrap().join(format!("{}.kicad_jobset", "x".repeat(235)));
    std::fs::write(&path, "previous content").unwrap();
    let mut s = State::blank();
    jobset::create(&mut s, &path);
    assert_eq!(std::fs::read_to_string(&path).as_deref().ok(), Some("previous content"));
    assert!(s.manager.editor.is_none());
    assert_eq!(s.ui.toasts.last().unwrap().title, "Not saved");
}

#[test]
fn creating_a_jobset_waits_for_unsaved_edits_before_replacing_any_file() {
    let scratch = Scratch::new("jobset-unsaved");
    let path = scratch.file("release.kicad_jobset", "previous content");
    let mut s = State::blank();
    let current = scratch.file("open.kicad_jobset", "{}");
    jobset::open(&mut s, &current);
    jobset::add(&mut s, "pcb_drc");
    jobset::create(&mut s, &current);
    assert_eq!(std::fs::read_to_string(&current).unwrap(), "{}");
    assert!(s.manager.editor.as_ref().unwrap().dirty());
    assert!(s.manager.prompt.is_none());
    jobset::create(&mut s, &path);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "previous content");
    jobset::open_after_unsaved(&mut s, false);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), Jobset::new(Vec::new(), Vec::new()).to_text());
    assert_eq!(s.manager.editor.as_ref().unwrap().path, path);
}

#[test]
fn kicad_control_openproject_and_opendemoproject_ask_with_the_right_start_folder() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::OpenProject), ("kicad.Control.openProject", Scope::Everywhere));
    assert_eq!(row_of(&s, Action::OpenDemoProject), ("kicad.Control.openDemoProject", Scope::Everywhere));
    s.run(Action::OpenProject);
    assert_eq!(s.manager.ask, Some(Ask::OpenProject));
    s.run(Action::OpenDemoProject);
    assert_eq!(s.manager.ask, Some(Ask::OpenDemo));

    let project = Path::new("C:/work/board/board.kicad_pro");
    let stock = Scratch::new("stock");
    let folder = Some(PathBuf::from("C:/work/board"));
    assert_eq!(open_directory(Ask::OpenProject, Some(project), Some(stock.0.clone())), folder, "the dialog starts in the folder of the open project");
    assert_eq!(open_directory(Ask::OpenDemo, Some(project), Some(stock.0.clone())), folder, "an install without demos starts the demo dialog in the folder of the open project");
    stock.file("demos/pic_programmer/pic_programmer.kicad_pro", "{}");
    assert_eq!(open_directory(Ask::OpenProject, Some(project), Some(stock.0.clone())), folder);
    assert_eq!(open_directory(Ask::OpenDemo, Some(project), Some(stock.0.clone())), Some(stock.0.join("demos")), "the demo dialog starts in the demos folder of the stock data");
}

#[test]
fn kicad_control_archiveproject_needs_an_open_project_and_unarchiveproject_does_not() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::ArchiveProject), ("kicad.Control.archiveProject", Scope::Everywhere));
    assert_eq!(row_of(&s, Action::UnarchiveProject), ("kicad.Control.unarchiveProject", Scope::Everywhere));
    s.run(Action::ArchiveProject);
    assert_eq!(s.manager.ask, None, "no project, no archive dialog");
    s.run(Action::UnarchiveProject);
    assert_eq!(s.manager.ask, Some(Ask::Unarchive));

    let scratch = Scratch::new("archive");
    let project = scratch.file("board.kicad_pro", "{}");
    scratch.file("board.kicad_pcb", "(kicad_pcb)");
    let mut s = State::blank();
    open(&mut s, &project, false);
    s.run(Action::ArchiveProject);
    assert_eq!(s.manager.ask, Some(Ask::Archive));

    let zip = scratch.0.join("board.zip");
    let made = falcon_engine::core::project_op("project.archive", &serde_json::json!({ "project": project, "output": zip }));
    assert!(made.is_ok() && zip.is_file(), "{made:?}");
    let target = scratch.0.join("restored");
    std::fs::create_dir_all(&target).unwrap();
    let restored = falcon_engine::core::project_op("project.unarchive", &serde_json::json!({ "archive": zip, "dest": target }));
    assert!(restored.is_ok(), "{restored:?}");
    assert!(target.join("board.kicad_pro").is_file() && target.join("board.kicad_pcb").is_file());
}

#[test]
fn a_project_backup_that_fails_in_the_background_reaches_the_user() {
    let dir = crate::test_ref::scratch("app-backup");
    let project = dir.join("demo.kicad_pro");
    std::fs::write(&project, "{}").unwrap();
    std::fs::write(dir.join("demo-backups"), "not a folder").unwrap();
    let settings = AutoBackup { enabled: true, format: BackupFormat::Zip, location: BackupLocation::ProjectDir, limit_total_files: 0, limit_daily_files: 0, min_interval: 0, limit_total_size: 0 };
    let mut s = State::blank();
    let failures = s.manager.backup_failures.0.clone();
    std::thread::spawn(move || super::back_up(&project, &settings, &failures)).join().unwrap();
    assert!(super::report_backup_failures(&mut s));
    let toast = s.ui.toasts.last().expect("a toast");
    assert!(toast.title == "Project backup failed" && toast.detail.contains("demo-backups"), "{}: {}", toast.title, toast.detail);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kicad_control_openjobset_with_a_broken_file_opens_no_editor_and_reports_why() {
    let mut s = State::blank();
    assert_eq!(row_of(&s, Action::OpenJobset), ("kicad.Control.openJobset", Scope::Everywhere));
    s.run(Action::OpenJobset);
    assert_eq!(s.manager.ask, Some(Ask::OpenJobset));

    let scratch = Scratch::new("openjobset");
    let broken = scratch.file("broken.kicad_jobset", "[1, 2");
    jobset::open(&mut s, &broken);
    assert!(s.manager.editor.is_none(), "a file that does not parse opens no editor");
    let toast = s.ui.toasts.last().expect("invalid jobset");
    assert_eq!(toast.detail, "broken.kicad_jobset is not a valid jobset. Check the file or open another jobset.");
    assert_eq!(toast.details.as_deref(), Some("EOF while parsing a list at line 1 column 5"));
}

fn fab_state(scratch: &Scratch, template: ProjectTemplate, default_dir: PathBuf, name: &str) -> State {
    let mut s = State::blank();
    s.manager.templates = vec![template];
    s.manager.template = Some(0);
    s.manager.template_folders.default = Some(default_dir);
    s.manager.name = rune::TextEdit::new(name);
    s.manager.folder = rune::TextEdit::new(scratch.0.to_string_lossy().into_owned());
    s.manager.new_folder = false;
    s.manager.fab_choice = 1;
    s
}

#[test]
fn creating_from_the_default_template_sets_the_fab_rules() {
    let scratch = Scratch::new("fab-default");
    let default_dir = ensure_default_project_template(&scratch.0.join("templates")).unwrap();
    let mut s = fab_state(
        &scratch,
        ProjectTemplate { base_path: default_dir.clone(), title: "default".to_string(), description: String::new(), icon: None, category: Category::System, error: None },
        default_dir,
        "board-a",
    );
    super::new::create(&mut s, false);
    assert!(s.manager.form_error.is_none(), "{:?}", s.manager.form_error);
    let toast = s.ui.toasts.iter().find(|toast| toast.title.starts_with("Rules set from")).expect("the notice");
    assert_eq!(toast.detail, "Change under Board Setup.");
    let engine = Engine::open(&scratch.0.join("board-a.kicad_pro")).unwrap();
    let settings = BoardDesignSettings::load(engine.project.as_ref().map(|project| &project.file), engine.design().pcb());
    assert_eq!(settings.track_min_width, 100_000);
    assert_eq!(settings.solder_mask_min_width, 100_000);
    assert_eq!(choice::read(&engine.project.as_ref().unwrap().file).unwrap().stackup.id, "jlcpcb-2");
}

#[test]
fn the_copied_projects_rules_win_over_the_fab_rules() {
    let scratch = Scratch::new("fab-copy-rules");
    let default_dir = ensure_default_project_template(&scratch.0.join("templates")).unwrap();
    let mine = "(version 1)\n(rule \"house style\" (constraint clearance (min 0.3mm)))\n";
    scratch.file("source/source.kicad_pro", "{}\n");
    scratch.file("source/source.kicad_dru", mine);
    let mut s = fab_state(
        &scratch,
        ProjectTemplate { base_path: default_dir.clone(), title: "default".to_string(), description: String::new(), icon: None, category: Category::System, error: None },
        default_dir,
        "board-c",
    );
    s.manager.recent = vec![super::Recent { name: "source".to_string(), folder: "source".to_string(), file: scratch.0.join("source/source.kicad_pro"), exists: true }];
    s.manager.copy_from = Some(0);
    s.waker = Some(std::sync::Arc::new(|| {}));
    super::new::create(&mut s, false);
    assert_eq!(s.palette.exports.len(), 1, "project setup runs off the frame thread");
    let start = std::time::Instant::now();
    while !super::form_export::poll(&mut s) {
        assert!(start.elapsed().as_secs() < 30, "the project creation job did not finish");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(s.manager.form_error.is_none(), "{:?}", s.manager.form_error);
    let engine = Engine::open(&scratch.0.join("board-c.kicad_pro")).unwrap();
    assert!(engine.design().drc_rules.as_deref().is_some_and(|text| text.contains("house style")), "{:?}", engine.design().drc_rules);
}

#[test]
fn creating_from_a_user_template_never_sets_the_fab_rules() {
    let scratch = Scratch::new("fab-user");
    let templates = scratch.0.join("templates");
    let default_dir = ensure_default_project_template(&templates).unwrap();
    let user_dir = templates.join("mine");
    scratch.file("templates/mine/meta/info.html", "<html><head><title>Mine</title></head><body></body></html>");
    scratch.file("templates/mine/mine.kicad_pro", "{}\n");
    let mut s = fab_state(
        &scratch,
        ProjectTemplate { base_path: user_dir, title: "Mine".to_string(), description: String::new(), icon: None, category: Category::User, error: None },
        default_dir,
        "board-b",
    );
    super::new::create(&mut s, false);
    assert!(s.manager.form_error.is_none(), "{:?}", s.manager.form_error);
    assert!(s.ui.toasts.iter().all(|toast| !toast.title.starts_with("Rules set from")), "{:?}", s.ui.toasts);
    let engine = Engine::open(&scratch.0.join("board-b.kicad_pro")).unwrap();
    let settings = BoardDesignSettings::load(engine.project.as_ref().map(|project| &project.file), engine.design().pcb());
    assert_eq!(settings.track_min_width, 200_000);
    assert!(choice::read(&engine.project.as_ref().unwrap().file).is_none());
}

#[test]
fn overwrite_approval_does_not_cover_a_file_created_while_the_worker_was_queued() {
    let scratch = Scratch::new("template-overwrite");
    scratch.file("templates/mine/meta/info.html", "<html><head><title>Mine</title></head></html>");
    scratch.file("templates/mine/mine.kicad_pro", "{}\n");
    scratch.file("templates/mine/sheets/mine.kicad_wks", "template");
    let template = ProjectTemplate::new(&scratch.0.join("templates/mine"), Category::User);
    let mut s = fab_state(&scratch, template.clone(), scratch.0.join("default"), "board");
    let original = scratch.file("board.kicad_pro", "existing project");
    super::new::create(&mut s, false);
    let Some(super::Prompt::Overwrite { project, files }) = s.manager.prompt.take() else { panic!("expected the overwrite prompt") };
    assert_eq!(project, original);
    assert_eq!(files, [original.clone()]);
    let late = scratch.file("sheets/mine.kicad_wks", "user worksheet");
    let result = super::new::create_files(&project, &template, &files, None, None);
    assert_eq!(std::fs::read_to_string(&late).unwrap(), "user worksheet");
    assert_eq!(std::fs::read_to_string(&original).unwrap(), "existing project");
    let error = result.unwrap_err();
    assert_eq!(Path::new(error.strip_suffix(" now exists. Choose Create again to review the files.").unwrap()), late);

    super::new::create(&mut s, false);
    s.manager.name = rune::TextEdit::new("another");
    super::new::create(&mut s, true);
    assert!(!scratch.0.join("another.kicad_pro").exists());
    assert_eq!(std::fs::read_to_string(&late).unwrap(), "user worksheet");
}

#[test]
fn reopening_a_demo_preserves_the_installed_files_and_edits_to_earlier_copies() {
    let stock = Scratch::new("demo-source");
    let project = stock.file("board.kicad_pro", "{}");
    let board = stock.file("board.kicad_pcb", "installed");
    stock.file("parts.pretty/R.kicad_mod", "local part");
    let projects = Scratch::new("demo-copies");
    let first = super::demo::copy_into(&project, &projects.0).unwrap();
    assert_eq!(first, projects.0.join("board/board.kicad_pro"));
    std::fs::write(first.with_extension("kicad_pcb"), "my edits").unwrap();
    let second = super::demo::copy_into(&project, &projects.0).unwrap();
    assert_eq!(second, projects.0.join("board 2/board.kicad_pro"));
    assert_eq!(std::fs::read_to_string(first.with_extension("kicad_pcb")).unwrap(), "my edits");
    assert_eq!(std::fs::read_to_string(second.with_extension("kicad_pcb")).unwrap(), "installed");
    assert_eq!(std::fs::read_to_string(second.parent().unwrap().join("parts.pretty/R.kicad_mod")).unwrap(), "local part");
    assert_eq!(std::fs::read_to_string(board).unwrap(), "installed");
}

fn demo_link(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        let result = std::process::Command::new("cmd")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(link.components().collect::<PathBuf>())
            .arg(target.components().collect::<PathBuf>())
            .output().unwrap();
        assert!(result.status.success(), "junction creation failed: {}", String::from_utf8_lossy(&result.stderr));
    }
}

#[test]
fn demo_boundary_parent_components_open_the_users_own_project_in_place() {
    let tree = Scratch::new("demo-parent");
    tree.file("demos/sample/sample.kicad_pro", "{}");
    let own = tree.file("other/own.kicad_pro", "{}");
    let mut s = State::blank();
    let root = tree.0.join("demos");
    s.manager.welcome.demo_root = Some(root.clone());
    let path = root.join("../other/own.kicad_pro");
    let launched = super::demo::launch_file(&mut s, path.clone()).unwrap();
    assert_eq!(launched.canonicalize().unwrap(), own.canonicalize().unwrap());
    assert_eq!(s.manager.project().unwrap().canonicalize().unwrap(), own.canonicalize().unwrap());
}

#[test]
fn demo_boundary_directory_aliases_and_project_links_copy_only_the_real_project() {
    let tree = Scratch::new("demo-alias");
    let project = tree.file("demos/sample/source.kicad_pro", "{}");
    let board = tree.file("demos/sample/source.kicad_pcb", "installed board");
    tree.file("private.txt", "unrelated");
    let alias = tree.0.join("alias");
    demo_link(project.parent().unwrap(), &alias);
    let mut s = State::blank();
    s.manager.welcome.demo_root = Some(tree.0.join("demos"));
    let first = super::demo::launch_file(&mut s, alias.clone()).unwrap();
    assert!(super::demo::is_copy(&first), "launch claimed {}", first.display());
    assert_eq!(std::fs::read_to_string(first.with_extension("kicad_pcb")).unwrap(), "installed board");
    std::fs::write(first.with_extension("kicad_pcb"), "my changes").unwrap();
    super::demo::reopen(&mut s, alias.join("source.kicad_pro"), |_, _| panic!("reopened the installation"));
    let second = s.manager.project().unwrap();
    assert_ne!(second, first.as_path());
    assert!(super::demo::is_copy(second));
    assert_eq!(std::fs::read_to_string(second.with_extension("kicad_pcb")).unwrap(), "installed board");
    assert_eq!(std::fs::read_to_string(&board).unwrap(), "installed board");
    let link = tree.0.join("renamed.kicad_pro");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&project, &link).unwrap();
    #[cfg(windows)]
    let link = match std::os::windows::fs::symlink_file(&project, &link) {
        Ok(()) => link,
        Err(error) if error.raw_os_error() == Some(1314) => alias.join("source.kicad_pro"),
        Err(error) => panic!("could not create the demo link: {error}"),
    };
    open(&mut s, &link, false);
    let copied = s.manager.project().unwrap();
    assert!(super::demo::is_copy(copied));
    assert_eq!(copied.file_name(), project.file_name());
    assert_eq!(std::fs::read_to_string(copied.with_extension("kicad_pcb")).unwrap(), "installed board");
    assert!(!copied.parent().unwrap().join("private.txt").exists());
}

#[test]
fn demo_boundary_refuses_nested_links_and_destinations_inside_the_source() {
    let tree = Scratch::new("demo-nested");
    let project = tree.file("demos/sample/sample.kicad_pro", "{}");
    let outside = tree.file("other/private.txt", "unrelated");
    demo_link(outside.parent().unwrap(), &tree.0.join("demos/sample/outside"));
    let output = tree.0.join("copies");
    assert!(super::demo::copy_into(&project, &output).is_err());
    assert!(!output.join("sample/outside/private.txt").exists());
    let alias = tree.0.join("alias");
    demo_link(project.parent().unwrap(), &alias);
    assert!(super::demo::copy_into(&project, &alias.join("new")).is_err());
    assert!(!project.parent().unwrap().join("new").exists());
}
