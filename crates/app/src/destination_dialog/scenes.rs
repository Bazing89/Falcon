use falcon_engine::jobs::jobset::DestinationType;

use crate::shell::State;

pub fn folder(s: &mut State) {
    crate::project_manager::scene(s, "jobset");
    s.destination_new(DestinationType::Folder);
}

pub fn archive(s: &mut State) {
    crate::project_manager::scene(s, "jobset");
    s.destination_new(DestinationType::Archive);
}

pub fn relative(s: &mut State) {
    crate::project_manager::scene(s, "jobset");
    s.destination_edit(0);
    let outside = s.destination_project_dir().and_then(|root| root.parent().map(|parent| parent.join("elsewhere").join("fab"))).expect("a jobset is open");
    s.destination_choose_path(&outside);
}
