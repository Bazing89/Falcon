use rune::{El, Icon};

use super::chrome::tool_button;
use super::icons;
use super::keymap::Action;
use super::toolbar_config::ToolbarEditor;
use super::tools::{self, SheetDrawKind as DrawKind};
use super::view_strip::{self, Entry, Extras, Palette, Tool};
use super::{State, View, frame};

const MORE: &str = "sch-tool-more";

pub(super) static SHEET_FLYOUT: [(&str, &[&str]); 9] = [
    (
        "File",
        &["common.Control.new", "common.Control.open", "common.Control.save", "eeschema.EditorControl.schematicSetup", "common.Control.pageSettings", "common.Control.print", "common.Control.plot"],
    ),
    ("Edit", &["common.Interactive.paste", "common.Interactive.undo", "common.Interactive.redo", "common.Interactive.find", "common.Interactive.findAndReplace"]),
    ("Zoom", &["common.Control.zoomRedraw", "common.Control.zoomInCenter", "common.Control.zoomOutCenter", "common.Control.zoomFitScreen", "common.Control.zoomFitObjects", "common.Control.zoomTool"]),
    ("Navigate", &["eeschema.NavigateTool.back", "eeschema.NavigateTool.up", "eeschema.NavigateTool.forward", "eeschema.EditorTool.showHierarchy"]),
    (
        "Transform",
        &["eeschema.InteractiveEdit.rotateCCW", "eeschema.InteractiveEdit.rotateCW", "eeschema.InteractiveEdit.mirrorV", "eeschema.InteractiveEdit.mirrorH", "common.Interactive.group", "common.Interactive.ungroup"],
    ),
    (
        "Place",
        &["eeschema.InteractiveDrawing.syncAllSheetsPins", "eeschema.EditorControl.highlightNetTool", "common.Interactive.deleteTool", "common.Interactive.selectSetRect", "common.Interactive.selectSetLasso"],
    ),
    (
        "Grid",
        &[
            "common.Control.toggleGrid",
            "common.Control.editGrids",
            "common.Control.toggleGridOverrides",
            "common.Control.metricUnits",
            "common.Control.imperialUnits",
            "common.Control.mils",
            "common.Control.cursorSmallCrosshairs",
            "common.Control.cursorFullCrosshairs",
            "common.Control.cursor45Crosshairs",
            "eeschema.EditorControl.lineModeFree",
            "eeschema.EditorControl.lineModeOrthonal",
            "eeschema.EditorControl.lineMode45",
        ],
    ),
    ("Display", &["eeschema.EditorControl.showHiddenPins", "common.Control.showProperties", "common.Control.toggleBoundingBoxes"]),
    (
        "Editors",
        &[
            "eeschema.EditorControl.annotateAutomatically",
            "eeschema.EditorControl.annotate",
            "eeschema.InspectionTool.runERC",
            "eeschema.EditorControl.showSimulator",
            "eeschema.EditorControl.assignFootprints",
            "eeschema.EditorControl.editSymbolFields",
            "eeschema.EditorControl.generateBOM",
            "common.Control.showSymbolEditor",
            "common.Control.showSymbolBrowser",
            "common.Control.showFootprintEditor",
            "eeschema.EditorControl.showPcbNew",
        ],
    ),
];

pub(super) const GROUPS: [&[DrawKind]; 4] = [
    &[DrawKind::Symbol, DrawKind::Power],
    &[DrawKind::Wire, DrawKind::Bus, DrawKind::BusEntry, DrawKind::Junction, DrawKind::NoConnect],
    &[DrawKind::Label, DrawKind::GlobalLabel, DrawKind::HierLabel, DrawKind::ClassLabel, DrawKind::Text, DrawKind::TextBox, DrawKind::Table, DrawKind::Sheet, DrawKind::SheetPin],
    &[DrawKind::Line, DrawKind::Rectangle, DrawKind::Circle, DrawKind::Arc, DrawKind::Bezier, DrawKind::RuleArea, DrawKind::Image],
];

fn glyph(kind: DrawKind) -> &'static Icon {
    match kind {
        DrawKind::Text => &icons::TEXT,
        DrawKind::Sheet => &icons::SHEET,
        DrawKind::SheetPin => &icons::SHEET_PIN,
        DrawKind::Bezier => &icons::BEZIER,
        DrawKind::TextBox => &icons::TEXT_BOX,
        DrawKind::Table => &icons::TABLE,
        DrawKind::RuleArea => &icons::RULE_AREA,
        DrawKind::Image => &icons::IMAGE,
        DrawKind::ClassLabel => &icons::CLASS_LABEL,
        DrawKind::Import => &icons::IMAGE,
        DrawKind::BusEntry => &icons::BUS_ENTRY,
        DrawKind::Rectangle => &icons::RECTANGLE,
        DrawKind::Circle => &icons::CIRCLE,
        DrawKind::Arc => &icons::ARC,
        DrawKind::Symbol => &icons::SYMBOL,
        DrawKind::Power => &icons::POWER,
        DrawKind::Wire => &icons::WIRE,
        DrawKind::Bus => &icons::BUS,
        DrawKind::Line => &icons::POLYLINE,
        DrawKind::Junction => &icons::JUNCTION,
        DrawKind::NoConnect => &icons::NO_CONNECT,
        DrawKind::Label => &icons::LABEL,
        DrawKind::GlobalLabel => &icons::GLOBAL_LABEL,
        DrawKind::HierLabel => &icons::HIER_LABEL,
    }
}

fn glyph_of(action: Action) -> Option<&'static Icon> {
    GROUPS.iter().flat_map(|group| group.iter()).copied().find(|kind| kind.action() == action).map(glyph)
}

fn creating(action: Action) -> bool {
    GROUPS.iter().flat_map(|group| group.iter()).any(|kind| kind.action() == action)
}

fn symbol() -> Tool {
    Tool { key: "sch-tool-symbol", anchor: "sch-tool-symbol-group", name: "Symbol", glyph: &icons::SYMBOL, label: Some("Symbol"), main: Some(Action::PlaceSymbol), menu: &[] }
}

fn wire() -> Tool {
    Tool {
        key: "sch-tool-wire",
        anchor: "sch-tool-wire-group",
        name: "Wire",
        glyph: &icons::WIRE,
        label: Some("Wire"),
        main: Some(Action::DrawWires),
        menu: &[Action::DrawWires, Action::DrawBuses, Action::PlaceBusEntry, Action::PlaceJunction, Action::PlaceNoConnect],
    }
}

fn label() -> Tool {
    Tool {
        key: "sch-tool-label",
        anchor: "sch-tool-label-group",
        name: "Label",
        glyph: &icons::LABEL,
        label: None,
        main: Some(Action::PlaceLabel),
        menu: &[Action::PlaceLabel, Action::PlaceGlobalLabel, Action::PlaceHierLabel, Action::PlaceClassLabel],
    }
}

fn text() -> Tool {
    Tool { key: "sch-tool-text", anchor: "sch-tool-text-group", name: "Text", glyph: &icons::TEXT, label: None, main: Some(Action::PlaceSchText), menu: &[Action::PlaceSchText, Action::DrawTextBox, Action::DrawTable] }
}

fn draw() -> Tool {
    Tool {
        key: "sch-tool-draw",
        anchor: "sch-tool-draw-group",
        name: "Draw",
        glyph: &icons::RECTANGLE,
        label: None,
        main: None,
        menu: &[
            Action::DrawSheet,
            Action::PlaceSheetPin,
            Action::DrawGraphicLines,
            Action::SymbolRectangle,
            Action::SymbolCircle,
            Action::SymbolArc,
            Action::DrawBezier,
            Action::DrawRuleArea,
            Action::PlaceImage,
        ],
    }
}

fn curated() -> Vec<Entry> {
    vec![Entry::Gap, Entry::Tool(symbol()), Entry::Tool(wire()), Entry::Action(Action::PlacePower), Entry::Tool(label()), Entry::Tool(text()), Entry::Tool(draw())]
}

fn strip(s: &State, room: f32) -> Option<El> {
    if s.ui.view != View::Schematic || s.sheets.is_none() || super::proposal_review::occupies_palette(s) {
        return None;
    }
    let c = &s.theme.c;
    let size = super::chrome::toolbar_button(s).max(crate::theme::space::ICON_BUTTON);
    let running = tools::sheet_drawing_kind(s).map(DrawKind::action);
    let select = tool_button(c, "sch-tool-select".into(), &icons::POINTER, size, running.is_none())
        .label("Select")
        .help("Select")
        .help_keys(s.keymap.caps(Action::ClearSelection))
        .on_press(|s: &mut State| tools::selection_tool(s));
    let entries = if s.ui.toolbars.customized(ToolbarEditor::Schematic) { view_strip::flat_entries(s, ToolbarEditor::Schematic) } else { curated() };
    let spec = Palette { key: "sch-tools", prefix: "sch-tool", more: MORE, flyout: &SHEET_FLYOUT[..], running, underline: c.ink, creating, glyph: &glyph_of };
    Some(view_strip::palette(s, &spec, Extras { select, plugins: Vec::new(), agent: super::terminal::launcher(s) }, entries, room))
}

pub fn row_of(s: &State, frame: &frame::Frame) -> Option<El> {
    strip(s, view_strip::palette_room(s, frame)).map(|strip| view_strip::bottom_row(s, frame, "sch-tools-row", strip, None))
}
