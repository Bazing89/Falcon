use falcon_engine::settings::common_settings::new_common_settings;
use falcon_engine::settings::eeschema_settings::new_eeschema_settings;
use falcon_engine::settings::footprint_editor_settings::new_footprint_editor_settings;
use falcon_engine::settings::layer_ids::LAYER_RATSNEST;
use falcon_engine::settings::pcbnew_settings::new_pcbnew_settings;
use falcon_engine::settings::pl_editor_settings::new_pl_editor_settings;
use falcon_engine::settings::symbol_editor_settings::new_symbol_editor_settings;

use super::{State, habits, toolbar_config};
use crate::dialogs::app_settings;

impl State {
    pub(crate) fn load_app_settings(&mut self) {
        self.ui.common = Box::new(app_settings(new_common_settings));
        self.ui.habits = habits::Habits::load(falcon_engine::project::user_settings_dir().as_deref());
        self.apply_habits();
        self.ui.toolbars = Box::new(toolbar_config::Toolbars::load());
        self.ui.eeschema = Box::new(app_settings(new_eeschema_settings));
        self.ui.pcbnew = Box::new(app_settings(new_pcbnew_settings));
        self.appearance.set_visible(LAYER_RATSNEST, self.ui.pcbnew.pcb_display_ratsnest_global);
        self.follow_system = crate::preferences::appearance::follows_system_at_start();
        *self.ui.symbol_editor = app_settings(new_symbol_editor_settings);
        *self.ui.footprint_editor = app_settings(new_footprint_editor_settings);
        *self.ui.pl_editor = app_settings(new_pl_editor_settings);
        self.load_editor_grids(None);
        self.symbol_editor.hide_electrical_types = !self.ui.symbol_editor.show_pin_electrical_type;
    }
}
