use super::*;

pub(super) const SPLIT_MENU: [Item; 7] = [
    L("falcon.Workspace.splitWithSchematic", "Split with Schematic"), L("falcon.Workspace.splitWithBoard", "Split with Board"),
    L("falcon.Workspace.splitWith3d", "Split with 3D Viewer"), Sep,
    L("falcon.Workspace.toggleSplitLink", "Link Selection"),
    L("falcon.Workspace.swapSplitSides", "Swap Sides"), L("falcon.Workspace.closeSplit", "Close Split"),
];
pub(crate) fn split_rows(s: &State) -> Vec<Row> {
    menu_rows(s, &SPLIT_MENU)
}

pub(super) fn offered(s: &State, name: &str) -> bool {
    use crate::shell::workspace::split;
    let partner = match name {
        "falcon.Workspace.splitWithSchematic" => View::Schematic,
        "falcon.Workspace.splitWithBoard" => View::Board,
        "falcon.Workspace.splitWith3d" => View::Board3d,
        "falcon.Workspace.toggleSplitLink" | "falcon.Workspace.swapSplitSides" => return split::active(s),
        "falcon.Workspace.closeSplit" => return s.split.on,
        _ => return true,
    };
    s.ui.view != partner && split::available(s, partner)
}

pub(super) fn paired(s: &State, action: Action) -> Option<bool> {
    let pair = *s.split;
    let paired = |partner| Some(pair.on && pair.holds(s.ui.view) && pair.holds(partner));
    match action {
        Action::SplitWithSchematic => paired(View::Schematic),
        Action::ToggleSplitLink => Some(pair.linked),
        Action::SplitWithBoard => paired(View::Board),
        Action::SplitWith3d => paired(View::Board3d),
        _ => None,
    }
}
