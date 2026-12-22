use serde_json::json;

use crate::project::project_file::ProjectFile;

use super::house::House;
use super::stackup::Preset;

pub struct Choice {
    pub stackup: &'static Preset,
}

pub fn read(file: &ProjectFile) -> Option<Choice> {
    let id = file.get("falcon.fab.stackup")?.as_str()?;
    Preset::find(id).map(|stackup| Choice { stackup })
}

pub fn write(file: &mut ProjectFile, preset: &Preset) {
    file.set("falcon.fab.stackup", json!(preset.id));
}

impl Choice {
    pub fn house(&self) -> House {
        self.stackup.house
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_choice_survives_a_save_of_the_project_file() {
        let mut file = ProjectFile::parse(r#"{"meta": {"version": 1}, "net_settings": {"unknown": 1}, "text_variables": {"REV": "A"}}"#).unwrap();
        write(&mut file, Preset::find("jlcpcb-4-7628").unwrap());
        let saved = file.write();
        let reopened = ProjectFile::load(&saved).unwrap();
        let choice = read(&reopened).expect("the choice survives the save");
        assert_eq!(choice.stackup.id, "jlcpcb-4-7628");
        assert_eq!(choice.house(), House::Jlcpcb);
        assert_eq!(reopened.get("net_settings.unknown"), Some(&json!(1)));
        assert_eq!(reopened.text_variables()["REV"], "A");
        let mut unknown = ProjectFile::parse("{}").unwrap();
        unknown.set("falcon.fab.stackup", json!("no-such-preset"));
        assert!(read(&unknown).is_none());
        let mut absent = ProjectFile::parse("{}").unwrap();
        absent.set("falcon.other", json!(true));
        assert!(read(&absent).is_none());
    }
}
