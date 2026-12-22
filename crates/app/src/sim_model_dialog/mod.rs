// Port of KiCad 10.0.8 eeschema/dialogs/dialog_sim_model.cpp (the model source, device, type, parameters, pin assignments and code preview of a symbol; OK writes the model into the symbol's fields).

use crate::shell::feedback::Kind;

pub mod scenes;
mod view;

use std::collections::HashSet;

use falcon_engine::core::{Call, CommandError};
use rune::TextEdit;
use rune_kit::Kit;
use serde_json::{Value, json};

pub use view::{content, view};

use crate::shell::State;
use crate::theme::kit;

pub const TITLE: &str = "Simulation Model Editor";

pub struct ParamEdit {
    pub name: String,
    pub edit: TextEdit,
}

pub enum SimTarget {
    Instance { id: String, sheet_path: String },
    Library { library: String, symbol: String },
}

impl SimTarget {
    fn query(&self) -> &'static str {
        match self {
            SimTarget::Instance { .. } => "sim.model_editor",
            SimTarget::Library { .. } => "sim.library_model_editor",
        }
    }

    fn command(&self) -> &'static str {
        match self {
            SimTarget::Instance { .. } => "sim.set_model",
            SimTarget::Library { .. } => "sim.set_library_model",
        }
    }

    fn args(&self, session: &Value) -> Value {
        match self {
            SimTarget::Instance { id, sheet_path } => json!({ "id": id, "sheet_path": sheet_path, "session": session }),
            SimTarget::Library { library, symbol } => json!({ "library": library, "symbol": symbol, "session": session }),
        }
    }
}

pub struct SimModelDialog {
    pub target: SimTarget,
    pub session: Value,
    pub dirty: bool,
    pub view: Value,
    pub params: Vec<ParamEdit>,
    pub library: TextEdit,
    filter: TextEdit,
    pub toggled: HashSet<String>,
    pub embed: bool,
    pub library_editing: bool,
    pub error: Option<String>,
    pub kit: Kit,
}

fn panel(s: &mut State) -> &mut SimModelDialog {
    s.sim_model_dialog.as_deref_mut()
        .or_else(|| s.lib_properties.as_mut()?.sim.as_deref_mut())
        .expect("the Simulation Model Editor is open")
}

pub fn sim_library_edit(s: &mut State) -> &mut TextEdit {
    &mut panel(s).library
}

pub fn sim_param_edit(s: &mut State, index: usize) -> &mut TextEdit {
    &mut panel(s).params[index].edit
}

fn refused(error: CommandError) -> String {
    match error {
        CommandError::Refused(reason) => reason,
        other => other.to_string(),
    }
}

impl SimModelDialog {
    fn install(&mut self, reply: &Value) {
        if self.view["source"] != reply["view"]["source"] || self.view["library"]["path"] != reply["view"]["library"]["path"] {
            self.filter = TextEdit::new("");
        }
        self.session = reply["session"].clone();
        self.view = reply["view"].clone();
        self.params = self.view["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|group| group["params"].as_array().into_iter().flatten())
            .map(|param| ParamEdit { name: param["name"].as_str().unwrap_or_default().to_owned(), edit: TextEdit::new(param["value"].as_str().unwrap_or_default()) })
            .collect();
        self.library = TextEdit::new(self.view["library"]["path"].as_str().unwrap_or_default());
    }

    pub fn open_group(&self, group: &Value) -> bool {
        let title = group["title"].as_str().unwrap_or_default();
        group["expanded"].as_bool().unwrap_or(false) != self.toggled.contains(title)
    }
}

impl State {
    pub fn open_sim_model_dialog(&mut self) {
        let symbols = self.shown_selection();
        let [id] = symbols.as_slice() else {
            self.say(Kind::Refusal { near: None }, TITLE, "Select one symbol first.");
            return;
        };
        let (Some(engine), Some(sheets)) = (self.engine.as_ref(), self.sheets.as_ref()) else { return };
        let Some(schematic) = engine.design().schematic.as_ref() else { return };
        let sheet_path = schematic.hierarchy[sheets.current].path.as_string();
        let target = SimTarget::Instance { id: id.to_string(), sheet_path };
        self.start_sim_model_dialog(target);
    }

    pub fn open_library_sim_model_dialog(&mut self) {
        let Some(p) = self.lib_properties.as_ref() else { return };
        if p.sim.is_some() {
            return;
        }
        let target = SimTarget::Library { library: p.library.clone(), symbol: p.symbol.clone() };
        self.start_sim_model_dialog(target);
    }

    fn start_sim_model_dialog(&mut self, target: SimTarget) {
        let Some(engine) = self.engine.as_ref() else { return };
        let reply = match engine.query(target.query(), &target.args(&Value::Null)) {
            Ok(reply) => reply,
            Err(error) => {
                let reason = refused(error);
                self.say(Kind::Refusal { near: None }, TITLE, reason);
                return;
            }
        };
        let mut dialog = SimModelDialog {
            target,
            session: Value::Null,
            dirty: false,
            view: Value::Null,
            params: Vec::new(),
            library: TextEdit::new(""),
            filter: TextEdit::new(""),
            toggled: HashSet::new(),
            embed: false,
            library_editing: false,
            error: None,
            kit: kit(&self.theme.c),
        };
        dialog.install(&reply);
        if matches!(dialog.target, SimTarget::Library { .. }) {
            let Some(p) = self.lib_properties.as_mut() else { return };
            p.sim = Some(Box::new(dialog));
            p.tab = crate::lib_properties::Tab::Simulation;
        } else {
            self.sim_model_dialog = Some(Box::new(dialog));
            self.ui.palette_open = false;
        }
    }

    pub fn close_sim_model_dialog(&mut self) {
        self.sim_model_dialog = None;
    }

    pub fn sim_model_edit(&mut self, edit: Value) {
        let dialog = panel(self);
        let mut args = dialog.target.args(&dialog.session);
        args["edit"] = edit;
        let query = dialog.target.query();
        let Some(engine) = self.engine.as_ref() else { return };
        let reply = engine.query(query, &args);
        let dialog = panel(self);
        match reply {
            Ok(reply) => {
                dialog.error = None;
                dialog.dirty |= dialog.session != reply["session"];
                dialog.install(&reply);
            }
            Err(error) => dialog.error = Some(refused(error)),
        }
    }

    pub fn sim_model_param_edited(&mut self, index: usize) {
        let dialog = panel(self);
        let Some(param) = dialog.params.get(index) else { return };
        let edit = json!({ "op": "set_param", "name": param.name, "value": param.edit.text });
        self.sim_model_edit(edit);
    }

    pub fn sim_model_library_edited(&mut self) {
        let path = panel(self).library.text.clone();
        if path != panel(self).view["library"]["path"].as_str().unwrap_or_default() {
            self.sim_model_edit(json!({ "op": "set_library", "path": path }));
        }
    }

    pub fn sim_model_toggle_embed(&mut self) {
        let dialog = panel(self);
        dialog.embed = !dialog.embed;
    }

    pub fn sim_model_toggle_group(&mut self, title: &str) {
        let toggled = &mut panel(self).toggled;
        if !toggled.remove(title) {
            toggled.insert(title.to_owned());
        }
    }

    pub(crate) fn sim_model_call(&mut self) -> Result<Call, String> {
        self.sim_model_edit(json!({ "op": "evaluate_params" }));
        if let Some(error) = panel(self).error.clone() {
            return Err(error);
        }
        let dialog = panel(self);
        Ok(Call { command: dialog.target.command().into(), args: dialog.target.args(&dialog.session) })
    }

    pub fn apply_sim_model_dialog(&mut self) {
        let Ok(call) = self.sim_model_call() else { return };
        match self.engine_apply(call) {
            Ok(applied) => {
                if let Some((description, _)) = applied {
                    self.say(Kind::HiddenEdit { undo: true }, description, "The simulation model is written into the symbol.");
                }
                self.close_sim_model_dialog();
            }
            Err(error) => panel(self).error = Some(error),
        }
    }
}
