use super::{State, View, confirm, plot, project_less_save};

impl State {
    pub(super) fn quit_editor(&mut self) {
        if self.ui.view == View::Board3d {
            self.set_view(View::Board);
            return;
        }
        if self.symbol_editor.schematic_symbol.is_some() && self.symbol_editor.edited {
            return self.can_close_symbol_from_schematic(State::quit_editor);
        }
        let Some(engine) = self.engine.as_ref() else { return };
        if !plot::unsaved(engine) {
            self.manager.shown = true;
            return;
        }
        let name = self.manager.project().and_then(|project| project.file_name()).map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let close = |s: &mut State| {
            if s.engine.as_ref().is_some_and(plot::unsaved) {
                s.reopen();
            }
            s.manager.shown = true;
        };
        confirm::handle_unsaved_changes(
            self,
            &format!("Save changes to \"{name}\" before closing?"),
            move |s| {
                if project_less_save::drops_bus_aliases(s) {
                    project_less_save::save_then(s, falcon_engine::core::Editor::Board, move |s| {
                        s.save_now();
                        if s.engine.as_ref().is_some_and(|engine| !plot::unsaved(engine)) {
                            close(s);
                        }
                    });
                    return false;
                }
                s.save_now();
                s.engine.as_ref().is_some_and(|engine| !plot::unsaved(engine))
            },
            close,
        );
    }
}
