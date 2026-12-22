// Port of KiCad 10.0.8 pcbnew/dialogs/panel_fp_user_layer_names.cpp (the User Layer Names page of the footprint editor: the map design_settings.default_footprint_layer_names).

use std::collections::BTreeMap;

use falcon_engine::pcb::layer::{Lset, PcbLayerId};
use rune::TextEdit;
use serde_json::Value;

use super::pages::File;
use super::{Preferences, panel};
use crate::shell::State;

pub const PATH: &str = "design_settings.default_footprint_layer_names";

pub fn user_layers() -> Vec<PcbLayerId> {
    Lset::user_defined_layers().ui_order()
}

fn layer_of(text: &str) -> Option<PcbLayerId> {
    let text = text.trim();
    let number = text.strip_prefix("User.").unwrap_or(text);
    let layer = PcbLayerId::name_to_layer(&format!("User.{}", number.trim().parse::<u32>().ok()?))?;
    user_layers().contains(&layer).then_some(layer)
}

impl Preferences {
    pub fn layer_names(&self) -> BTreeMap<String, String> {
        let Some(Value::Object(map)) = self.json(File::FootprintEditor, PATH) else { return BTreeMap::new() };
        map.iter()
            .filter_map(|(key, name)| Some((key.clone(), name.as_str()?.to_owned())))
            .filter(|(key, _)| layer_of(key).is_some())
            .collect()
    }

    fn store_layer_names(&mut self, names: &BTreeMap<String, String>) {
        let map = names.iter().map(|(key, name)| (key.clone(), Value::from(name.clone()))).collect();
        self.put(File::FootprintEditor, PATH, Value::Object(map));
    }

    pub fn layer_name_edits(&self) -> Vec<(PcbLayerId, TextEdit)> {
        let names = self.layer_names();
        user_layers().into_iter().map(|layer| (layer, TextEdit::new(names.get(&layer.name()).map_or("", String::as_str)))).collect()
    }
}

impl State {
    pub fn layer_name_edited(&mut self) {
        let p = panel(self);
        let mut names = BTreeMap::new();
        p.layer_name_error = None;
        for (layer, edit) in &p.layer_name_edits {
            let name = edit.text.trim();
            if name.is_empty() {
                continue;
            }
            if names.values().any(|other| other == name) {
                p.layer_name_error = Some(format!("Choose a different name for {}. {name} is already in use.", layer.name()));
                return;
            }
            names.insert(layer.name(), name.to_owned());
        }
        p.store_layer_names(&names);
    }
}
