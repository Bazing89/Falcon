use rune::Icon;

macro_rules! glyph {
    ($id:ident, $name:literal, $body:literal) => {
        pub static $id: Icon = Icon {
            name: $name,
            view: 16.0,
            body: concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</g>"
            ),
        };
    };
}

glyph!(LAYERS, "falcon-layers", r#"<path d="M8 2.5L13.5 5.5L8 8.5L2.5 5.5Z"/><path d="M2.5 8.5L8 11.5L13.5 8.5"/><path d="M2.5 11L8 14L13.5 11"/>"#);
glyph!(CHECKS, "falcon-checks", r#"<circle cx="8" cy="8" r="5.5"/><path d="M5.6 8.2L7.2 9.8L10.4 6.4"/>"#);
glyph!(INSPECT, "falcon-inspect", r#"<path d="M2.5 5H13.5M2.5 11H13.5"/><circle cx="6" cy="5" r="1.5" fill="currentColor"/><circle cx="10" cy="11" r="1.5" fill="currentColor"/>"#);
glyph!(MENU, "falcon-menu", r#"<path d="M3 4.5H13M3 8H13M3 11.5H13"/>"#);
glyph!(ANNOTATE, "falcon-annotate", r#"<path d="M2.5 4.5H9.75L13.25 8L9.75 11.5H2.5Z"/><path d="M5.5 6L5 10M7.5 6L7 10M4.25 7.25H8.25M4 8.75H8"/>"#);
glyph!(ASSIGN_FOOTPRINTS, "falcon-assign-footprints", r#"<rect x="5" y="3" width="6" height="10" rx="1"/><path d="M2.75 5.5H5M2.75 8H5M2.75 10.5H5M11 5.5H13.25M11 8H13.25M11 10.5H13.25"/>"#);
glyph!(MARK, "falcon-mark", r#"<circle cx="8" cy="8" r="5.25" stroke-width="1.5"/><circle cx="8" cy="8" r="1.75" fill="currentColor" stroke="none"/>"#);
glyph!(PART, "falcon-part", r#"<rect x="3.5" y="3.5" width="9" height="9" rx="1.5"/><circle cx="6" cy="6" r="0.75" fill="currentColor" stroke="none"/>"#);
glyph!(NET, "falcon-net", r#"<circle cx="3.75" cy="8" r="1.5"/><circle cx="12.25" cy="4.5" r="1.5"/><circle cx="12.25" cy="11.5" r="1.5"/><path d="M5.25 8H8.5L10.75 4.5M8.5 8L10.75 11.5"/>"#);
glyph!(COMMAND,"falcon-command", r#"<path d="M4.5 5.5L7 8L4.5 10.5M8.5 10.5H11.5"/>"#);
glyph!(BACK, "falcon-back", r#"<path d="M9.5 4L5.5 8L9.5 12"/>"#);
glyph!(CHEVRON_DOWN, "falcon-chevron-down", r#"<path d="M4 6.5L8 10.5L12 6.5"/>"#);
glyph!(FORWARD, "falcon-forward", r#"<path d="M6.5 4L10.5 8L6.5 12"/>"#);
glyph!(SHEETS, "falcon-sheets", r#"<rect x="3.5" y="2.5" width="9" height="11" rx="1"/><path d="M5.5 5.5H10.5M5.5 8H10.5M5.5 10.5H8"/>"#);
glyph!(COLUMNS, "falcon-columns", r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><path d="M6 2.5v11m4-11v11"/>"#);
glyph!(SIDEBAR, "falcon-sidebar", r#"<rect x="2.5" y="3" width="11" height="10" rx="1.5"/><path d="M6.5 3V13"/>"#);
glyph!(INSPECTOR, "falcon-inspector", r#"<rect x="2.5" y="3" width="11" height="10" rx="1.5"/><path d="M9.5 3V13"/>"#);
glyph!(PANEL_HIDE, "falcon-panel-hide", r#"<path d="M4 8H12"/>"#);
glyph!(PLUS, "falcon-plus", r#"<path d="M4 8H12M8 4V12"/>"#);
glyph!(SPLIT, "falcon-split", r#"<rect x="2.5" y="3.5" width="11" height="9" rx="1.5"/><path d="M8 3.5V12.5"/>"#);
glyph!(POINTER, "falcon-pointer", r#"<path d="M4.5 2.5V12.5L7 10L8.75 13.5L10.25 12.75L8.5 9.25H12Z"/>"#);
glyph!(LINE, "falcon-line", r#"<path d="M4.5 11.5L11.5 4.5"/><circle cx="3.5" cy="12.5" r="1.25"/><circle cx="12.5" cy="3.5" r="1.25"/>"#);
glyph!(RECTANGLE, "falcon-rectangle", r#"<rect x="2.5" y="4" width="11" height="8" rx="0.75"/>"#);
glyph!(PIN, "falcon-pin", r#"<path d="M2.5 8H9"/><circle cx="2.5" cy="8" r="1" fill="currentColor" stroke="none"/><path d="M10.5 3.5V12.5"/>"#);
glyph!(CIRCLE, "falcon-circle", r#"<circle cx="8" cy="8" r="5.25"/>"#);
glyph!(ARC, "falcon-arc", r#"<path d="M3 12.5A7 7 0 0 1 12.5 3"/><circle cx="3" cy="12.5" r="1" fill="currentColor" stroke="none"/><circle cx="12.5" cy="3" r="1" fill="currentColor" stroke="none"/>"#);
glyph!(ROUTE, "falcon-route", r#"<path d="M2.5 11.5H6.5L9.5 6.5H12"/><circle cx="12.5" cy="6.5" r="1.5"/><circle cx="2.5" cy="11.5" r="1" fill="currentColor" stroke="none"/>"#);
glyph!(POLYGON, "falcon-polygon", r#"<path d="M3 11.5L4.5 4.5L10 3L13.5 8L9 13Z"/>"#);
glyph!(ZONE, "falcon-zone", r#"<path d="M3 12L4 4.5L12.5 3.5L13 11.5Z"/><path d="M4.5 9.5L9.5 4.5M7 12L12.75 6.25"/>"#);
glyph!(RULE_AREA, "falcon-rule-area", r#"<path d="M3 12L4 4.5L12.5 3.5L13 11.5Z" stroke-dasharray="2 1.5"/>"#);
glyph!(SELECT, "falcon-select", r#"<path d="M4 2.5L12 8L8.2 9L10 13L8.3 13.7L6.5 9.8L4 12Z"/>"#);
glyph!(CROSS_SMALL, "falcon-cross-small", r#"<path d="M8 5V11M5 8H11"/>"#);
glyph!(CROSS_FULL, "falcon-cross-full", r#"<path d="M8 2V14M2 8H14"/>"#);
glyph!(CROSS_45, "falcon-cross-45", r#"<path d="M3 3L13 13M13 3L3 13"/>"#);
glyph!(PLUGIN, "falcon-plugin", r#"<rect x="2.5" y="2.5" width="11" height="11" rx="2"/><path d="M6.5 5.5L10.5 8L6.5 10.5Z"/>"#);
glyph!(RULER, "falcon-ruler", r#"<path d="M2.5 10.5L10.5 2.5L13.5 5.5L5.5 13.5Z"/><path d="M5.5 7.5L7 9M7.5 5.5L9 7M3.5 9.5L4.5 10.5"/>"#);
glyph!(ROUTE_PAIR, "falcon-route-pair", r#"<path d="M2.5 8.5H6L8.5 5H13.5M2.5 12H6.5L9 8.5H13.5"/><circle cx="2.5" cy="8.5" r="1" fill="currentColor" stroke="none"/><circle cx="2.5" cy="12" r="1" fill="currentColor" stroke="none"/>"#);
glyph!(POLYLINE, "falcon-polyline", r#"<path d="M2.5 12L6 5L9.5 10L13.5 3.5"/>"#);
glyph!(TEXT, "falcon-text", r#"<path d="M3.5 4.5V3.5H12.5V4.5M8 3.5V12.5M6.25 12.5H9.75"/>"#);
glyph!(CAMERA, "falcon-camera", r#"<path d="M2.5 5.5H5L6 4H10L11 5.5H13.5V12.5H2.5Z"/><circle cx="8" cy="8.75" r="2.25"/>"#);
glyph!(TURNTABLE, "falcon-turntable", r#"<rect x="2" y="4.5" width="8.5" height="7" rx="1"/><path d="M10.5 7.25L14 5.25V10.75L10.5 8.75"/>"#);
glyph!(IMAGE, "falcon-image", r#"<rect x="2.5" y="3" width="11" height="10" rx="1"/><path d="M2.5 11.25L6 8L9 10.75L10.75 9.25L13.5 11.5"/><circle cx="10.25" cy="5.75" r="1"/>"#);
glyph!(PACKAGE, "falcon-package", r#"<path d="M8 2L13.5 5V11L8 14L2.5 11V5L8 2Z"/><path d="M2.5 5L8 8L13.5 5M8 8V14"/>"#);
glyph!(ADD, "falcon-add", r#"<path d="M8 3.5V12.5M3.5 8H12.5"/>"#);
glyph!(REFRESH, "falcon-refresh", r#"<path d="M12.5 8A4.5 4.5 0 1 1 11.2 4.8"/><path d="M11.6 2.4V5.2H8.8"/>"#);
glyph!(UNARCHIVE, "falcon-unarchive", r#"<path d="M2.5 9.5V13H13.5V9.5"/><path d="M8 10.5V3M5 5.5L8 2.5L11 5.5"/>"#);
glyph!(MOVE_UP, "falcon-move-up", r#"<path d="M8 12.5V3.5M4.5 7L8 3.5L11.5 7"/>"#);
glyph!(MOVE_DOWN, "falcon-move-down", r#"<path d="M8 3.5V12.5M4.5 9L8 12.5L11.5 9"/>"#);
glyph!(REMOVE, "falcon-remove", r#"<path d="M3 4.5H13M6.5 4.5V3H9.5V4.5M4.5 4.5L5.2 13H10.8L11.5 4.5"/>"#);
glyph!(CALCULATOR, "falcon-calculator", r#"<rect x="3.5" y="2.5" width="9" height="11" rx="1.25"/><path d="M5.75 5.25H10.25"/><circle cx="6" cy="8.25" r="0.65" fill="currentColor" stroke="none"/><circle cx="8" cy="8.25" r="0.65" fill="currentColor" stroke="none"/><circle cx="10" cy="8.25" r="0.65" fill="currentColor" stroke="none"/><circle cx="6" cy="10.75" r="0.65" fill="currentColor" stroke="none"/><circle cx="8" cy="10.75" r="0.65" fill="currentColor" stroke="none"/><circle cx="10" cy="10.75" r="0.65" fill="currentColor" stroke="none"/>"#);
glyph!(DEMO, "falcon-demo", r#"<rect x="2.5" y="3.5" width="11" height="9" rx="1.5"/><path d="M7 6.25L9.75 8L7 9.75Z"/>"#);
glyph!(BRANCH, "falcon-branch", r#"<circle cx="5" cy="3.75" r="1.5"/><circle cx="5" cy="12.25" r="1.5"/><circle cx="11" cy="5.25" r="1.5"/><path d="M5 5.25V10.75M11 6.75C11 9 8.5 9 5 10.75"/>"#);
glyph!(PUSH, "falcon-push", r#"<path d="M8 12.5V3.5M4.5 7L8 3.5L11.5 7"/>"#);
glyph!(PULL, "falcon-pull", r#"<path d="M8 3.5V12.5M4.5 9L8 12.5L11.5 9"/>"#);
glyph!(MIXED, "falcon-mixed", r#"<path d="M4.5 8H11.5"/>"#);
glyph!(WIRE, "falcon-wire", r#"<path d="M3 12.5H8V3.5H13"/><circle cx="3" cy="12.5" r="1" fill="currentColor" stroke="none"/><circle cx="13" cy="3.5" r="1" fill="currentColor" stroke="none"/>"#);
glyph!(BUS, "falcon-bus", r#"<path d="M2.5 11.5H7.5V4.5H13.5" stroke-width="2.5"/>"#);
glyph!(JUNCTION, "falcon-junction", r#"<path d="M2.5 8H13.5M8 2.5V13.5"/><circle cx="8" cy="8" r="2" fill="currentColor"/>"#);
glyph!(NO_CONNECT, "falcon-no-connect", r#"<path d="M4.5 4.5L11.5 11.5M11.5 4.5L4.5 11.5"/>"#);
glyph!(LABEL, "falcon-label", r#"<path d="M2.5 8H5"/><path d="M5 5.5H12L13.5 8L12 10.5H5Z"/>"#);
glyph!(GLOBAL_LABEL, "falcon-global-label", r#"<path d="M2.5 8L4.5 5.5H12.5V10.5H4.5Z"/>"#);
glyph!(HIER_LABEL, "falcon-hier-label", r#"<path d="M2.5 5.5H10.5L13.5 8L10.5 10.5H2.5Z"/>"#);
glyph!(SYMBOL, "falcon-symbol", r#"<rect x="5" y="4" width="6" height="8" rx="0.75"/><path d="M2.5 6.5H5M2.5 9.5H5M11 6.5H13.5M11 9.5H13.5"/>"#);
glyph!(POWER, "falcon-power", r#"<path d="M8 2.5V8.5M4.5 8.5H11.5M5.75 11H10.25M7 13.5H9"/>"#);
glyph!(SHEET, "falcon-sheet", r#"<rect x="3" y="3.5" width="10" height="9" rx="0.75" stroke-dasharray="2 1.5"/><path d="M13 8H14.5"/>"#);
glyph!(BUS_ENTRY, "falcon-bus-entry", r#"<path d="M3 3.5H6L10 12.5H13"/><path d="M2.5 12.5H3.5" stroke-width="2.5"/>"#);
glyph!(SHEET_PIN, "falcon-sheet-pin", r#"<rect x="2.5" y="3.5" width="8" height="9" rx="0.75"/><path d="M10.5 8H14"/><path d="M12 6.25L14 8L12 9.75"/>"#);
glyph!(BEZIER, "falcon-bezier", r#"<path d="M3 12.5C3 4 13 12 13 3.5"/><circle cx="3" cy="12.5" r="1" fill="currentColor" stroke="none"/><circle cx="13" cy="3.5" r="1" fill="currentColor" stroke="none"/>"#);
glyph!(ANCHOR, "falcon-anchor", r#"<circle cx="8" cy="8" r="2.5"/><path d="M8 2V5.5M8 10.5V14M2 8H5.5M10.5 8H14"/>"#);
glyph!(TEXT_BOX, "falcon-text-box", r#"<rect x="2.5" y="3.5" width="11" height="9" rx="0.75"/><path d="M5.5 6.5H10.5M8 6.5V10.5"/>"#);
glyph!(TABLE, "falcon-table", r#"<rect x="2.5" y="3.5" width="11" height="9" rx="0.75"/><path d="M2.5 7H13.5M2.5 10H13.5M7 3.5V12.5"/>"#);
glyph!(CLASS_LABEL, "falcon-class-label", r#"<path d="M3 5.5H11L13 8L11 10.5H3Z"/><path d="M5.5 8H9"/>"#);
glyph!(FLASHED, "falcon-flashed", r#"<circle cx="8" cy="8" r="5"/><circle cx="8" cy="8" r="1.75"/>"#);
glyph!(LINE_OUTLINE, "falcon-line-outline", r#"<path d="M3 10.5L10.5 3A1.5 1.5 0 0 1 13 5.5L5.5 13A1.5 1.5 0 0 1 3 10.5Z"/>"#);
glyph!(NEGATIVE, "falcon-negative", r#"<path d="M2.5 2.5H13.5V13.5H2.5Z M8 5.25A2.75 2.75 0 1 0 8 10.75A2.75 2.75 0 1 0 8 5.25Z" fill="currentColor" fill-rule="evenodd"/>"#);
glyph!(DCODE, "falcon-dcode", r#"<path d="M4.5 3.5V12.5H7.5A4.5 4.5 0 0 0 7.5 3.5Z"/>"#);
glyph!(OPACITY, "falcon-opacity", r#"<path d="M8 2.5C8 2.5 12.5 7 12.5 9.5A4.5 4.5 0 0 1 3.5 9.5C3.5 7 8 2.5 8 2.5Z"/>"#);
glyph!(XOR, "falcon-xor", r#"<circle cx="6" cy="8" r="3.75"/><circle cx="10" cy="8" r="3.75"/>"#);
glyph!(CONTRAST, "falcon-contrast", r#"<circle cx="8" cy="8" r="5.25"/><path d="M8 2.75A5.25 5.25 0 0 0 8 13.25Z" fill="currentColor"/>"#);
glyph!(FLIP, "falcon-flip", r#"<path d="M8 2.5V13.5" stroke-dasharray="1.5 1.5"/><path d="M6.5 5L2.5 11H6.5Z"/><path d="M9.5 5L13.5 11H9.5Z"/>"#);
glyph!(ZOOM_FIT, "falcon-zoom-fit", r#"<path d="M3 6V3H6M10 3H13V6M13 10V13H10M6 13H3V10"/>"#);
glyph!(COPY, "falcon-copy", r#"<rect x="5.5" y="5.5" width="8" height="8" rx="1"/><path d="M10.5 5.5V3.5H2.5V10.5H5.5"/>"#);
glyph!(RAYS, "falcon-rays", r#"<circle cx="8" cy="8" r="2.5"/><path d="M8 2V3.75M8 12.25V14M2 8H3.75M12.25 8H14M3.8 3.8L5 5M11 11L12.2 12.2M12.2 3.8L11 5M5 11L3.8 12.2"/>"#);
glyph!(MOVE_LEFT, "falcon-move-left", r#"<path d="M12.5 8H3.5M7 4.5L3.5 8L7 11.5"/>"#);
glyph!(MOVE_RIGHT, "falcon-move-right", r#"<path d="M3.5 8H12.5M9 4.5L12.5 8L9 11.5"/>"#);
glyph!(ROTATE_X_CW, "falcon-rotate-x-cw", r#"<path d="M12.5 8A4.5 4.5 0 1 1 11.2 4.8"/><path d="M11.6 2.4V5.2H8.8"/><path d="M6.6 6.6L9.4 9.4M9.4 6.6L6.6 9.4"/>"#);
glyph!(ROTATE_X_CCW, "falcon-rotate-x-ccw", r#"<path d="M3.5 8A4.5 4.5 0 1 0 4.8 4.8"/><path d="M4.4 2.4V5.2H7.2"/><path d="M6.6 6.6L9.4 9.4M9.4 6.6L6.6 9.4"/>"#);
glyph!(ROTATE_Y_CW, "falcon-rotate-y-cw", r#"<path d="M12.5 8A4.5 4.5 0 1 1 11.2 4.8"/><path d="M11.6 2.4V5.2H8.8"/><path d="M6.6 6.4L8 8L9.4 6.4M8 8V9.8"/>"#);
glyph!(ROTATE_Y_CCW, "falcon-rotate-y-ccw", r#"<path d="M3.5 8A4.5 4.5 0 1 0 4.8 4.8"/><path d="M4.4 2.4V5.2H7.2"/><path d="M6.6 6.4L8 8L9.4 6.4M8 8V9.8"/>"#);
glyph!(ROTATE_Z_CW, "falcon-rotate-z-cw", r#"<path d="M12.5 8A4.5 4.5 0 1 1 11.2 4.8"/><path d="M11.6 2.4V5.2H8.8"/><path d="M6.6 6.6H9.4L6.6 9.4H9.4"/>"#);
glyph!(ROTATE_Z_CCW, "falcon-rotate-z-ccw", r#"<path d="M3.5 8A4.5 4.5 0 1 0 4.8 4.8"/><path d="M4.4 2.4V5.2H7.2"/><path d="M6.6 6.6H9.4L6.6 9.4H9.4"/>"#);
glyph!(REDRAW, "falcon-redraw", r#"<rect x="3" y="3" width="10" height="10" rx="1.5" stroke-dasharray="2 2"/><path d="M6 8H10M8 6V10"/>"#);
glyph!(PAD, "falcon-pad", r#"<rect x="2.5" y="5" width="11" height="6" rx="3"/><circle cx="8" cy="8" r="1" fill="currentColor" stroke="none"/>"#);
glyph!(MORE, "falcon-more", r#"<circle cx="4" cy="8" r="0.9" fill="currentColor" stroke="none"/><circle cx="8" cy="8" r="0.9" fill="currentColor" stroke="none"/><circle cx="12" cy="8" r="0.9" fill="currentColor" stroke="none"/>"#);
glyph!(DOWNLOAD, "falcon-download", r#"<path d="M8 2.75V9.75M5.25 7L8 9.75L10.75 7"/><path d="M3 11V13H13V11"/>"#);
glyph!(STOP, "falcon-stop", r#"<rect x="4.75" y="4.75" width="6.5" height="6.5" rx="1"/>"#);
