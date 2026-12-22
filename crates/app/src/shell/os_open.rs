use std::path::{Path, PathBuf};

use rune::Tx;

use super::State;
use crate::shell::feedback::Kind;

pub(crate) fn toast_no_project(s: &mut State, folder: &Path) {
    let name = folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned());
    s.say(Kind::Refusal { near: None }, format!("No project in {name}"), "This folder has no .kicad_pro file. Open a project with Open Project.");
}

pub fn open_from_os(s: &mut State, path: &Path, _tx: &mut Tx) {
    match classify(path) {
        OsOpen::Open(file) => crate::project_manager::open(s, &file, false),
        OsOpen::NoProject(ref folder) => toast_no_project(s, folder),
        OsOpen::CannotOpen => {
            let name = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
            s.say(Kind::Refusal { near: None }, format!("Falcon cannot open {name}"), "Falcon opens projects, boards and schematics. Open a project with Open Project.");
        }
    }
}

pub fn reopened(s: &mut State, has_visible_windows: bool, _tx: &mut Tx) -> bool {
    if !has_visible_windows {
        crate::project_manager::start(s);
    }
    false
}

pub(crate) fn accepts_drop(path: &Path) -> bool {
    const DROPPED: [&str; 10] = ["svg", "dxf", "kicad_pcb", "kicad_sch", "png", "jpg", "jpeg", "kicad_mod", "kicad_sym", "kicad_pro"];
    path.is_dir() || path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| DROPPED.iter().any(|known| known.eq_ignore_ascii_case(extension)))
}

#[derive(Debug, PartialEq)]
pub(crate) enum OsOpen {
    Open(PathBuf),
    NoProject(PathBuf),
    CannotOpen,
}

pub(crate) fn classify(path: &Path) -> OsOpen {
    if path.is_dir() {
        return match super::open::project_file(path) {
            Ok(file) => OsOpen::Open(file),
            Err(_) => OsOpen::NoProject(path.to_path_buf()),
        };
    }
    let extension = path.extension().and_then(|extension| extension.to_str()).map(|extension| extension.to_ascii_lowercase());
    match extension.as_deref() {
        Some("kicad_pro" | "kicad_pcb" | "kicad_sch") => OsOpen::Open(path.to_path_buf()),
        _ => OsOpen::CannotOpen,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_open_classifies_what_finder_hands_over() {
        let folder = crate::test_ref::scratch("os-open");
        let write = |relative: &str| {
            let path = folder.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "").unwrap();
            path
        };
        let project = write("boardy/boardy.kicad_pro");
        let board = write("boardy/boardy.kicad_pcb");
        let sheet = write("lonely/lonely.kicad_sch");
        let with_project = folder.join("boardy");
        let without_project = folder.join("empty");
        std::fs::create_dir_all(&without_project).unwrap();
        let module = write("boardy/boardy.kicad_mod");
        let note = write("notes.txt");
        assert_eq!(classify(&project), OsOpen::Open(project.clone()));
        assert_eq!(classify(&board), OsOpen::Open(board.clone()), "a board beside its project opens the project");
        assert_eq!(classify(&sheet), OsOpen::Open(sheet.clone()));
        assert_eq!(classify(&with_project), OsOpen::Open(project.clone()), "a folder opens the project in it");
        assert_eq!(classify(&without_project), OsOpen::NoProject(without_project.clone()));
        assert_eq!(classify(&module), OsOpen::CannotOpen, "a footprint library file is not a project");
        assert_eq!(classify(&note), OsOpen::CannotOpen);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
