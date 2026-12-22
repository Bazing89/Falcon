use std::path::Path;

use falcon_engine::jobs::jobset::DestinationType;

use crate::shell::State;

fn form(s: &mut State) -> &mut super::DestinationDialog {
    s.destination_dialog.as_mut().expect("open")
}



#[test]
fn a_path_inside_the_project_is_kept_relative_and_an_archive_gets_its_extension() {
    let mut s = State::blank();
    crate::project_manager::scene(&mut s, "jobset");
    s.destination_new(DestinationType::Archive);
    let root = s.manager.editor.as_ref().and_then(|editor| editor.path.parent()).map(Path::to_path_buf).expect("a jobset is open");
    s.destination_choose_path(&root.join("out").join("release"));
    assert_eq!(form(&mut s).path.text, "out/release.zip");
    assert!(form(&mut s).relative.is_none());
    let outside = root.parent().expect("the scene folder has a parent").join("elsewhere").join("pack.zip");
    s.destination_choose_path(&outside);
    let kept = outside.to_string_lossy().into_owned();
    assert_eq!(form(&mut s).path.text, kept, "a path outside the project and under no variable stays whole");
    assert_eq!(form(&mut s).relative.as_deref(), Some("../elsewhere/pack.zip"), "the dialog asks whether to use the path relative to the project");
    s.destination_use_relative(true);
    assert_eq!(form(&mut s).path.text, "../elsewhere/pack.zip");
    s.destination_choose_path(&outside);
    s.destination_use_relative(false);
    assert_eq!((form(&mut s).path.text.clone(), form(&mut s).relative.clone()), (kept, None));
}


#[test]
fn an_archive_picker_can_only_change_the_destination_that_opened_it() {
    let mut s = State::blank();
    crate::project_manager::scene(&mut s, "jobset");
    let root = s.destination_project_dir().unwrap();
    s.destination_new(DestinationType::Archive);
    let mut rt = rune::Runtime::new(s, |_, _| rune::el(), (100.0, 100.0), rune::Env::default());
    rt.frame(0.0);
    rt.update(|s, tx| s.destination_browse(tx));
    rt.update(|s, _| {
        s.destination_close();
        s.destination_new(DestinationType::Folder);
    });
    rt.resolve_file_dialog(Some(root.join("old.zip"))).unwrap();
    rt.frame(0.1);
    rt.update(|s, tx| {
        assert_eq!(form(s).path.text, "");
        s.destination_browse(tx);
        s.destination_close();
    });
    rt.resolve_file_dialog(Some(root.join("closed"))).unwrap();
    rt.frame(0.2);
    rt.update(|s, tx| {
        s.destination_new(DestinationType::Archive);
        s.destination_browse(tx);
    });
    rt.resolve_file_dialog(Some(root.join("release"))).unwrap();
    rt.frame(0.3);
    rt.update(|s, _| assert_eq!(form(s).path.text, "release.zip"));
}
