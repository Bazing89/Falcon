
// Reply types of falcon.query. FalconQueryResults maps each engine query to its reply; FalconSetupPages maps each page
// of the "setup" query. Coordinates and lengths are nanometres unless the field name or a comment says otherwise.

type FalconXY = [number, number];
type FalconTriple = [number, number, number];
/** [left, top, right, bottom], or what the query's comment says. */
type FalconQuad = [number, number, number, number];
type FalconDocumentKind = "board" | "drawing_sheet" | "footprint" | "schematic";
type FalconLibraryScope = "global" | "project";

interface FalconSummaryReply {
  project: string | null;
  directory: string;
  revision: number;
  undo: number;
  redo: number;
  documents: { document: string; kind: FalconDocumentKind; items: number; counts: Record<string, number>; modified: boolean }[];
  sheets: { path: string; page: string; document: string }[];
  load_errors: string[];
}
interface FalconItemsReply { document: string; total: number; offset: number; items: { id: string; kind: string; x?: number; y?: number; label?: string }[]; next_offset?: number }
interface FalconItemReply { document: string; id: string; kind: string; label: string; text: string; x?: number; y?: number }
interface FalconItemProperty {
  name: string;
  group: string;
  type: "integer" | "number" | "boolean" | "string" | "enum" | "color" | "angle" | "integer or null" | "number or null";
  writable: boolean;
  unit?: "nm" | "nm2" | "deg" | "decideg" | "ratio" | "ps";
  choices?: { value: number; name: string }[] | string[];
  value?: number | boolean | string | { value: number; name?: string } | { r: number; g: number; b: number; a: number } | null;
  error?: string;
  incomplete?: string;
}
interface FalconItemPropertiesReply { document: string; id: string; kind: string; holder: string; properties: FalconItemProperty[] }
interface FalconHistoryReply { revision: number; applied: number; entries: { label: string; author: { kind: "human" } | { kind: "agent"; name: string }; state: "applied" | "undone" }[] }
interface FalconComponentsReply {
  footprints: { id: string; reference: string; value: string; footprint: string; layer: string; x: number; y: number; path: string }[];
  symbols: { id: string; document: string; sheet: string; page: string; reference: string; value: string; lib_id: string; x: number; y: number; path: string }[];
}
interface FalconNetsReply { nets: { code: number; name: string; class: string; pads: number }[] }
type FalconLayersReply =
  | { layers: []; copper_layers?: undefined; active?: undefined; opacity?: undefined; high_contrast_mode?: undefined; visible_items?: undefined }
  | {
      layers: { id: number; name: string; user_name: string; copper: boolean; visible: boolean }[];
      copper_layers: number;
      active: number;
      opacity: { tracks: number; vias: number; pads: number; zones: number; images: number; shapes: number };
      high_contrast_mode: number;
      visible_items: string[];
    };
interface FalconVariantList { names: string[]; descriptions: Record<string, string>; current: string }
interface FalconVariantsReply { schematic?: FalconVariantList; board?: FalconVariantList }
interface FalconVariantItemReply {
  id: string;
  variant: string;
  sheet_path: string | null;
  attributes: { dnp?: boolean; exclude_from_bom?: boolean; exclude_from_sim?: boolean; exclude_from_board?: boolean; exclude_from_pos_files?: boolean };
  fields: { name: string; text: string | null }[];
}
interface FalconTextReply { text: string }
interface FalconIdsReply { ids: string[] }
interface FalconItemIdsReply { items: string[] }

type FalconAnnotationReply = { kind: "unannotated" | "extra_units" | "duplicate_reference" | "different_unit_value"; message: string; items: { symbol: string; document: string; sheet_path: string }[] }[];
interface FalconGridSnapReply { at: FalconXY; grid: number; snapped_to: "grid" | "anchor" | "none"; item: string | null; document?: string }
interface FalconTerminalReply { terminal: boolean; document?: string }
interface FalconWireLabelReply { name: string; document?: string }
interface FalconBusMember { name: string; ui: string; members: FalconBusMember[]; submenu: boolean }
interface FalconSymbolFieldsReply {
  rows: {
    reference: string;
    unit: number;
    id: string;
    sheet: string;
    fields: Record<string, string>;
    dnp: boolean;
    exclude_from_board: boolean;
    exclude_from_bom: boolean;
    exclude_from_pos_files: boolean;
    exclude_from_sim: boolean;
  }[];
}
interface FalconBomField { name: string; label: string; show: boolean; group_by: boolean }
interface FalconBomPreset {
  name: string;
  sort_field: string;
  sort_asc: boolean;
  filter_string: string;
  group_symbols: boolean;
  exclude_dnp: boolean;
  include_excluded_from_bom: boolean;
  fields_ordered?: FalconBomField[];
}
interface FalconBomFormat { name: string; field_delimiter: string; string_delimiter: string; ref_delimiter: string; ref_range_delimiter: string; keep_tabs: boolean; keep_line_breaks: boolean }
interface FalconFieldsTableReply {
  reference_column: string;
  preset: FalconBomPreset;
  columns: FalconBomField[];
  rows: { cells: string[]; inherited: boolean[]; symbols: { id: string; reference: string; unit: number; sheet: string }[] }[];
  export?: string;
}
interface FalconSchematicFindReply { matches: { document: string; sheet: string; item: string; kind: string; name: string | null; text: string }[] }
interface FalconSchematicSearchReply { columns: string[]; rows: { id: string; sheet: string; cells: string[] }[] }
type FalconDiffSymbolReply = { pages: { title: "Summary"; lines: string[] }[] };
interface FalconBomGeneratorReply { ok: boolean; name: string; command: string; info: string; file: string; searched: string[] }
interface FalconBomNetlistReply { xml: string; duplicate_sheet_names: boolean; base: string; project_dir: string }
/** driver_at is in units of 100 nm. */
interface FalconBusMigrationsReply { migrations: { sheet: number; path: string; labels: { id: string; text: string }[]; proposals: string[]; driver_at: FalconXY }[] }
interface FalconDragCollisionReply { collisions: { at: FalconXY; radius: number }[]; disconnections: { a: FalconXY; b: FalconXY; radius: number }[] }
interface FalconExpandConnectionReply { stop: "junction" | "pin" | "never" | null; items: string[]; pins: { symbol: string; pin: string; uuid: string }[] }
/** at is in units of 100 nm. */
interface FalconNetNavigatorReply {
  root: string;
  single_net: boolean;
  selection_net: string;
  nets: { name: string; net: string; expanded: boolean; sheets: { path: string; sheet: number; items: { text: string; id: string; parent: string | null; sheet: number; at: FalconXY }[] }[] }[];
  error?: string;
}
/** body is [left, top, right, bottom] in units of 100 nm. */
interface FalconDropTargetReply { sheet: string | null; body: FalconQuad | null }
interface FalconPinSyncReply {
  matched: { label: string; pin: string; text: string; shape: string }[];
  /** Labels with no pin. */
  labels: { id: string; text: string; shape: string }[];
  /** Pins with no label. */
  pins: { id: string; text: string; shape: string }[];
}
interface FalconRescueReply { candidates: { symbol: string; new_symbol: string; action: string; instances: { reference: string; value: string }[] }[] }
interface FalconCircuitReply { schematic: string; board: string; references: string[]; footprints: number; tracks: number; left_out: number }
interface FalconNetclassAssignmentReply { patterns: string[]; pattern: string; netclasses: string[]; candidates: string[]; matching: string[] }

interface FalconMarker { key: string; severity: "error" | "warning" | "exclusion"; text: string; items: { id: string; text: string }[]; comment?: string }
interface FalconMarkerPage { title: string; markers: FalconMarker[] }
interface FalconIgnoredTests { title: string; tests: { code: string; text: string }[] }
interface FalconDrcMarkersReply {
  /** Violations, unconnected items and schematic parity, in that order. */
  pages: [FalconMarkerPage, FalconMarkerPage, FalconMarkerPage];
  errors: number;
  errors_overflowed: boolean;
  warnings: number;
  warnings_overflowed: boolean;
  exclusions: number;
  ignored: FalconIgnoredTests;
  /** Present with refill. */
  zone_fill?: { refilled: true; complete: boolean; zones: number; filled: number; empty: string[]; refused: string[]; refill_converged: boolean; footprint_zones_as_filled: number; warnings?: string[] };
}
interface FalconErcMarkersReply { pages: [FalconMarkerPage]; errors: number; warnings: number; exclusions: number; ignored: FalconIgnoredTests }
interface FalconCheckReportReply { format: string; text: string }
interface FalconDrcRulesReply { file: string | null; exists: boolean; modified: boolean; text: string }
interface FalconDrcMatchesReply { rule: string; count: number; items: { id: string; description: string }[] }
interface FalconRulesCheckReply { messages: { severity: "error" | "warning" | "info"; message: string; line?: number; offset?: number }[] }
interface FalconInspectionReply { pages: { title: string; lines: string[]; layers?: { name: string; lines: string[] }[] }[] }
type FalconAuditReply =
  | { check: "rail_mismatch"; net: string; rows: { ref: string; pin: string; schematic_net: string; board_net: string }[] }
  | { check: "missing_3d"; net?: undefined; rows: { ref: string; reason: string }[] };

interface FalconAutorouteFailure {
  net: string;
  from?: string;
  to?: string;
  why?: string;
  blocker?: string;
  /** This and the fields below come from the router's diagnostics, which do not fix their types. */
  kind?: unknown;
  blocker_reason?: unknown;
  fix?: unknown;
  fix_reason?: unknown;
  gap_um?: unknown;
  need_um?: unknown;
  at_mm?: unknown;
  layer?: unknown;
}
/** Long rows lose or shorten the optional keys. */
interface FalconAutorouteFailedReply { run_id: string; failed: FalconAutorouteFailure[]; next_cursor: string | null; historical?: true }
type FalconNetRole = "ground" | "power" | "diff_pair" | "clock" | "high_speed_bus" | "reset_strap" | "signal" | "analog_sensitive" | "switch_node" | "high_voltage" | "rf_protected";
interface FalconAutorouteIntentReply {
  intent_rev: string;
  board_only: boolean;
  layers: string[];
  plane_layers: string[];
  total_nets: number;
  /** Only the roles that some net has. */
  role_counts: Partial<Record<FalconNetRole, number>> & { Decoupling: number };
  blocking: { net: string; reason: string }[];
  warnings: string[];
  nets: {
    net: string;
    role: FalconNetRole;
    confidence: number;
    evidence: { source: string; detail: string; weight: number }[];
    hard: boolean;
    tier: number;
    protect: boolean;
    skip: boolean;
    pair_mate: string | null;
    max_skew_mm: number | null;
    forbid_plane_split: boolean;
    current_a: number | null;
    min_vias_per_jump: number | null;
    preferred_width_mm: Record<string, number>;
    clearance_mm: number | null;
    voltage: number | null;
    width_mm: number | null;
    min_width_mm: number | null;
  }[];
  decoupling: { ic_pad: string; cap_pad: string; rail: string; ground: string; distance_mm: number }[];
  next_cursor: string | null;
}
interface FalconSelectBoxReply { ids: string[]; untested: string[] }
interface FalconSelectLassoReply { ids: string[]; mode: "inside" | "touching"; untested: string[] }
interface FalconSelectPointReply { ids: string[]; entered_group: string | null; untested: string[] }
interface FalconExportTextReply { text: string; errors: string[] }
interface FalconFieldRow {
  id: string;
  name: string;
  text: string;
  mandatory: boolean;
  shown: boolean;
  width: number;
  height: number;
  thickness: number;
  italic: boolean;
  layer: string;
  /** Degrees, relative to the footprint. */
  orientation: number;
  upright: boolean;
  x: number;
  y: number;
  knockout: boolean;
  mirrored: boolean;
}
interface FalconGeneratorsReply { tables: { name: string; rows: { id: string; net: string; tuning: string }[] }[] }
interface FalconImportLayersReply { format: string; layers: { name: string; auto: string; permitted: string[]; required: boolean }[] }
interface FalconMeasureReply { x: number; y: number; r: number; angle: number }
type FalconMissingModelsReply = { name: string; chosen: string | null; candidates: { path: string; display: string; score: number }[] }[];
interface FalconModel3dReply {
  units: "mm";
  layers: {
    layer: "Board" | "TopCopper" | "TopPaste" | "TopSolderMask" | "BottomCopper" | "BottomPaste" | "BottomSolderMask" | "PlatedHoles" | "TopSilk" | "BottomSilk";
    shapes: {
      material: { diffuse: FalconTriple; specular: FalconTriple; emissive: FalconTriple; ambient: number; shininess: number; transparency: number } | null;
      coords: FalconTriple[];
      normals: FalconTriple[];
      triangles: number[];
    }[];
  }[];
  models: {
    footprint: number;
    reference: string;
    filename: string;
    unspecified: boolean;
    dnp: boolean;
    rotation_axis: FalconTriple;
    rotation_angle: number;
    translation: FalconTriple;
    scale: FalconTriple;
    opacity: number;
  }[];
  warnings: string[];
}
interface FalconArea { id: string; name: string; source: "sheet" | "component_class" | "group"; components: string[] }
type FalconAreaPreview =
  | { skip: string; id?: undefined; anchor?: undefined }
  | { id: string; skip: string; anchor?: undefined }
  | { id: string; anchor: string; old: FalconXY; proposed: FalconXY; skip?: string };
/** Without args.reference the reply holds areas; with it, reference and targets. preview, revision and move need source, anchor and after. */
type FalconMultichannelReply =
  | { areas: FalconArea[]; reference?: undefined; targets?: undefined; revision?: undefined; move?: undefined }
  | {
      areas?: undefined;
      reference: FalconArea;
      targets: (FalconArea & { ok: boolean; error: string; reasons: string[]; preview?: FalconAreaPreview })[];
      revision?: number;
      move?: { source: string; anchor: string; before: FalconXY; after: FalconXY };
    };
interface FalconRuleAreaSourcesReply { sources: { kind: "sheet" | "component_class" | "group"; key: string; sheet_file: string; components: string[]; exists: boolean }[] }
/** color is [r, g, b, a]. */
interface FalconNetColorsReply { nets: { code: number; name: string; color: FalconQuad; source: "net" | "netclass" }[] }
interface FalconNetInspectorReply {
  nets: {
    code: number;
    name: string;
    netclass: string;
    pads: number;
    vias: number;
    via_length: number;
    track_length: number;
    die_length: number;
    total_length: number;
    layers: Record<string, number>;
    via_delay?: number;
    track_delay?: number;
    die_delay?: number;
    total_delay?: number;
    layer_delays?: Record<string, number>;
  }[];
  copper_layers: number;
}
interface FalconNetItemsReply { net: string; items: { id: string; kind: "pad" | "segment" | "arc" | "via" | "zone" | "shape" }[] }
interface FalconBoardNetsReply { nets: { code: number; name: string; pads: number; nodes: number; unconnected: number }[] }
interface FalconRatsnestEnd { id: string; at: FalconXY; pad?: string }
interface FalconRatsnestReply { total?: number; nets?: Record<string, number>; next_from?: number; edges: { net: string; source: FalconRatsnestEnd; target: FalconRatsnestEnd; visible: boolean }[] }
interface FalconRouteAnchorsReply { anchors: { item: string; net: string; at: FalconXY; other_item: string; other: FalconXY }[] }
interface FalconSnapReply {
  point: FalconXY;
  snapped: "held" | "anchor" | "element" | "grid" | "none";
  items: string[];
  types: ("center" | "end" | "mid" | "quadrant" | "corner" | "intersection" | "on_element")[];
  untested: string[];
  /** Present when snapped is "anchor". */
  constructed?: boolean;
}
/** format "text" gives text alone; format "json", the default, gives the rest. Values are display strings in args.units. */
type FalconStatisticsReply =
  | { text: string; metadata?: undefined; board?: undefined; pads?: undefined; vias?: undefined; components?: undefined; drill_holes?: undefined }
  | {
      text?: undefined;
      metadata: { date: string; generator: string; project: string; board_name: string };
      board: {
        has_outline: boolean;
        width: string | null;
        height: string | null;
        area: string | null;
        front_component_density: string | null;
        back_component_density: string | null;
        front_copper_area: string;
        back_copper_area: string;
        min_track_clearance: string;
        min_track_width: string;
        min_drill_diameter: string;
        board_thickness: string;
        front_footprint_area: string;
        back_footprint_area: string;
        front_footprint_density: string | null;
        back_footprint_density: string | null;
      };
      pads: Record<string, number>;
      vias: Record<string, number>;
      components: Record<string, { front: number; back: number; total: number }>;
      drill_holes: { count: number; shape: string; x_size: string; y_size: string; plated: boolean; source: "Pad" | "Via"; start_layer: string; stop_layer: string }[];
    };
/** On tab nets and ratsnest the id is a net code; members and keys are on tab drills. */
interface FalconBoardSearchReply { columns: string[]; rows: { id: string; cells: string[]; members?: string[]; keys?: number[] }[] }
interface FalconEditLine { origin: number; end: number; center: FalconXY | null }
interface FalconPointsReply { points: FalconXY[]; lines: FalconEditLine[] }
/** outline and constrainers are absent for pads, table cells, groups and tuning patterns. */
interface FalconBoardEditPointsReply extends FalconPointsReply { outline?: boolean; constrainers?: (FalconXY | null)[] }
interface FalconCourtyardReply { conflicts: { item: string; kind: "footprint" | "zone"; outlines: FalconXY[][] }[] }
/** width comes with solve "width", diff_pair_gap with solve "diff_pair_gap". */
interface FalconTuningCalculateReply { width?: number; diff_pair_gap?: number; delay: number }

type FalconSymbolListing = {
  name: string;
  description: string;
  keywords: string;
  footprint_filters: string[];
  derived_from: string | null;
  sub_library?: string;
  power: boolean;
  units: number;
  body_styles: number;
  pins: number;
};
type FalconFootprintListing = { name: string; description: string; keywords: string; pad_count: number; unique_pad_count: number; smd: boolean; through_hole: boolean };
type FalconSymbolDetail = FalconSymbolListing & {
  lib_id: string;
  datasheet: string;
  reference: string;
  value: string;
  default_footprint: string;
  fields: { name: string; value: string; visible: boolean }[];
  unit_names: { unit: number; name: string }[];
  body_style_names: string[];
  units_locked: boolean;
  exclude_from_bom: boolean;
  exclude_from_board: boolean;
  exclude_from_sim: boolean;
  pin_list: { unit: number; body_style: number; number: string; name: string; type: string; shape: string; visible: boolean; alternates: string[] }[];
};
type FalconFootprintDetail = FalconFootprintListing & {
  lib_id: string;
  reference: string;
  value: string;
  datasheet: string;
  attributes: string[];
  layers: string[];
  pads: { number: string; type: string; shape: string; x: number; y: number; width: number; height: number; drill_width: number; drill_height: number; layers: string[] }[];
  models_3d: string[];
};
interface FalconLibraryListReply {
  kind: "symbol" | "footprint";
  libraries: { nickname: string; library_type: string; uri: string; path: string; options: string; description: string; disabled: boolean; hidden: boolean; scope: FalconLibraryScope; table: string; exists: boolean }[];
  problems: { table: string; message: string }[];
}
type FalconLibraryItemsReply = { library: string; total: number; offset: number; next_offset?: number } & (
  | { kind: "symbol"; items: FalconSymbolListing[]; errors: [] }
  | { kind: "footprint"; items: FalconFootprintListing[]; errors: { name: string; message: string }[] }
);
type FalconLibraryItemReply = { kind: "symbol"; item: FalconSymbolDetail } | { kind: "footprint"; item: FalconFootprintDetail };
interface FalconLibrarySearchReply {
  total: number;
  hits: { lib_id: string; library: string; name: string; description: string; keywords: string; score: number; exact: boolean; pins: number }[];
  problems: string[];
  offset: number;
  next_offset?: number;
}
interface FalconPartSearchReply {
  total: number;
  exact: boolean;
  parts: { number: string; mpn: string; manufacturer: string; package: string; category: string; description: string; datasheet: string; stock: number; basic: boolean; price: number | null; url: string }[];
  stale: boolean;
}
interface FalconDesignBlockLibrariesReply { libraries: { nickname: string; path: string; description: string; scope: FalconLibraryScope; writable: boolean; blocks: number }[]; errors: string[] }
interface FalconDesignBlock { id: string; library: string; name: string; description: string; keywords: string; has_schematic: boolean; has_board: boolean }
interface FalconDesignBlockListReply { blocks: FalconDesignBlock[]; errors: string[] }
interface FalconDesignBlockInfoReply extends FalconDesignBlock { fields: [string, string][]; schematic_file: string | null; board_file: string | null }
/** A box is [x, y, width, height]. */
interface FalconDesignBlockLayoutReply { reference: FalconXY | null; boxes: FalconQuad[] }

interface FalconSheetProperty {
  name: string;
  label: string;
  group: string;
  type: "string" | "length" | "angle" | "integer" | "bool" | "enum" | "colour";
  unit: "mm" | "deg" | null;
  choices: string[] | null;
  value: string | number | boolean | { r: number; g: number; b: number; a: number } | null;
  writable: boolean;
}
interface FalconSheetItemReply { index: number; type: string; properties: FalconSheetProperty[] }
interface FalconSheetItemsReply {
  title: string;
  rows: ({ index: null; kind?: undefined; type: "Layout"; count: "-"; comment: string; text: string } | { index: number; kind: "line" | "rectangle" | "text" | "polygon" | "bitmap"; type: string; count: string; comment: string; text: string })[];
}
interface FalconSheetPreviewReply { page: string; portrait: boolean; width_mm: number; height_mm: number; page_types: string[]; title: string; date: string; revision: string; company: string; comments: string[] }

interface FalconFootprintCheckReply { document: string; markers: { code: string; title: string; severity: string; detail: string; items: string[]; descriptions: string[]; position: FalconXY }[] }
interface FalconPadTableReply {
  document: string;
  /** shape, size_x and size_y are null when the layers differ. */
  pads: {
    id: string;
    number: string;
    type: "aperture" | "through_hole" | "smd" | "connector" | "npth";
    shape: string | null;
    x: number;
    y: number;
    size_x: number | null;
    size_y: number | null;
    drill_x?: number;
    drill_y?: number;
    pad_to_die_length?: number;
    pad_to_die_delay?: number;
  }[];
}
interface FalconWizardsReply {
  wizards: { name: string; description: string; pages: string[]; parameters: { key: string; page: string; name: string; unit: string; default: string; hint: string; designator: string; min: number | null; max: number | null }[] }[];
}
interface FalconAssignmentsReply {
  components: { index: number; reference: string; value: string; footprint: string; library: string; part: string; footprint_filters: string[]; pin_count: number; ids: string[]; missing: boolean; pin_functions: { pin: string; function: string }[] }[];
  unassigned: number;
  libraries: { nickname: string; pinned: boolean; footprints: number }[];
  load_errors: string[];
}
interface FalconAutoAssociateReply { equivalences_found: number; message: string; associations: { reference: string; footprint: string }[]; errors: string[]; load_errors: string[] }
interface FalconCandidatesReply { total: number; offset: number; status: string; footprints: { library: string; name: string; id: string; pads: number; keywords: string; description: string }[]; next_offset?: number }
interface FalconLegacyReply { components: { reference: string; legacy: string; footprint: string | null; problem: "not found" | "multiple" | null }[]; messages: string[] }

interface FalconLibSymbolItemsReply {
  name: string;
  derived_from: string | null;
  unit_count: number;
  body_style_count: number;
  fields: { name: string; text: string; visible: boolean; at: FalconXY }[];
  /** number to visible are on pins. */
  items: { id: string; kind: string; unit: number; body_style: number; at: FalconXY; number?: string; name?: string; type?: string; shape?: string; orientation?: string; length?: number; visible?: boolean }[];
}
type FalconPinRow = { number: string; name: string; type: string; shape: string; orientation: string; number_size: number; name_size: number; length: number; at: FalconXY; visible: boolean; unit: number; body_style: number };
interface FalconLibraryFieldsReply { columns: { name: string; label: string; show: boolean; check: boolean; generated: boolean }[]; rows: { symbol: string; values: Record<string, string> }[] }

interface FalconTeardrop { max_length: number; max_width: number; length_ratio: number; width_ratio: number; width_to_size_filter_ratio: number; curved_edges: boolean; allow_two_tracks: boolean }
interface FalconMeander { min_amplitude: number; max_amplitude: number; spacing: number; corner_radius_percentage: number; corner_style: "fillet" | "chamfer"; single_sided: boolean }
type FalconSeverityRule = { heading: string | null; key: string; title: string; severity: "error" | "warning" | "ignore"; pin_map?: true };

interface FalconSetupPages {
  text_variables: { variables: Record<string, string> };
  net_classes: {
    classes: {
      name: string;
      clearance: number | null;
      track_width: number | null;
      via_diameter: number | null;
      via_drill: number | null;
      microvia_diameter: number | null;
      microvia_drill: number | null;
      diff_pair_width: number | null;
      diff_pair_gap: number | null;
      tuning_profile: string;
      pcb_color: string;
      wire_width: number | null;
      bus_width: number | null;
      schematic_color: string;
      line_style: number | null;
    }[];
    patterns: { pattern: string; netclass: string }[];
  };
  board_severities: { rules: FalconSeverityRule[] };
  schematic_severities: { rules: FalconSeverityRule[] };
  constraints: {
    min_clearance: number;
    min_track_width: number;
    min_connection: number;
    min_via_annular_width: number;
    min_via_diameter: number;
    min_hole_clearance: number;
    min_copper_edge_clearance: number;
    min_groove_width: number;
    min_through_hole_diameter: number;
    min_hole_to_hole: number;
    min_microvia_diameter: number;
    min_microvia_drill: number;
    min_silk_clearance: number;
    min_text_height: number;
    min_text_thickness: number;
    max_error: number;
    min_resolved_spokes: number;
    zones_allow_external_fillets: boolean;
    use_height_for_length_calcs: boolean;
  };
  predefined_sizes: { track_widths: number[]; via_dimensions: { diameter: number; drill: number | null }[]; diff_pair_dimensions: { width: number; gap: number | null; via_gap: number | null }[] };
  teardrops: { round: FalconTeardrop & { prefer_zone_connection: boolean }; rect: FalconTeardrop & { prefer_zone_connection: boolean }; track: FalconTeardrop & { prefer_zone_connection?: undefined } };
  tuning_patterns: { single_track: FalconMeander; diff_pair: FalconMeander; diff_pair_skew: FalconMeander };
  mask_paste: {
    solder_mask_expansion: number;
    solder_mask_min_width: number;
    solder_mask_to_copper_clearance: number;
    solder_paste_margin: number;
    solder_paste_margin_ratio: number;
    tent_vias_front: boolean;
    tent_vias_back: boolean;
    allow_soldermask_bridges_in_fps: boolean;
  };
  board_formatting: { dash_ratio: number; gap_ratio: number; style_fp_fields: boolean; style_fp_text: boolean; style_fp_shapes: boolean; style_fp_dimensions: boolean; style_fp_barcodes: boolean };
  component_classes: { sheet_component_classes: boolean; assignments: { component_class: string; match_all: boolean; conditions: { type: string; primary: string; secondary: string }[] }[] };
  custom_rules: { text: string; exists: boolean };
  board_layers: { layers: { id: string; name: string; type: string | null; enabled: boolean; mandatory: boolean }[] };
  /** The keys are the arguments of board_defaults.set. */
  board_defaults: Record<string, number | boolean>;
  board_stackup:
    | { items: []; copper_layers?: undefined; impedance_controlled?: undefined }
    | {
        copper_layers: number;
        impedance_controlled: boolean;
        items: {
          type: string;
          layer: string | null;
          name: string;
          copper_index: number | null;
          dielectric_id: number | null;
          type_name: string;
          enabled: boolean;
          sublayers: { material: string; thickness: number; locked: boolean; color: string; epsilon_r: number; loss_tangent: number }[];
        }[];
      };
  board_finish: { finish?: undefined; edge_connector?: undefined; edge_plating?: undefined } | { finish: string; edge_connector: string; edge_plating: boolean };
  zone_hatch_offsets: { layers: { layer: string; name: string; offset: FalconXY | null }[] };
  tuning_profiles: {
    layers: { layer: string; name: string }[];
    profiles: {
      name: string;
      type: "single" | "differential";
      target_impedance: number;
      enable_time_domain_tuning: boolean;
      via_prop_delay: number;
      tracks: { signal_layer: string | null; top_reference_layer: string | null; bottom_reference_layer: string | null; width: number; diff_pair_gap: number; delay: number }[];
      via_overrides: { signal_layer_from: string | null; signal_layer_to: string | null; via_layer_from: string | null; via_layer_to: string | null; delay: number }[];
    }[];
  };
  schematic_formatting: {
    default_text_size: number;
    default_line_thickness: number;
    pin_symbol_size: number;
    connection_grid_size: number;
    text_offset_ratio: number;
    label_size_ratio: number;
    overbar_offset_ratio: number;
    dashed_lines_dash_length_ratio: number;
    dashed_lines_gap_length_ratio: number;
    junction_size_choice: number;
    hop_over_size_choice: number;
    operating_point_overlay_v_precision: number;
    operating_point_overlay_i_precision: number;
    intersheets_ref_show: boolean;
    intersheets_ref_own_page: boolean;
    intersheets_ref_short: boolean;
    intersheets_ref_prefix: string;
    intersheets_ref_suffix: string;
    operating_point_overlay_v_range: string;
    operating_point_overlay_i_range: string;
  };
  schematic_annotation: { unit_notation: number; sort_order: number; method: number; start_number: number; reuse_designators: boolean };
  field_name_templates: { templates: { name: string; visible: boolean; url: boolean }[] };
  /** 12 rows of 12 levels: 0 none, 1 warning, 2 error, 3 unconnected. */
  pin_map: { pin_map: number[][] };
  bus_aliases: { aliases: { name: string; members: string[] }[] };
  bom_presets: { bom_presets: FalconBomPreset[]; bom_fmt_presets: FalconBomFormat[]; bom_fmt_settings: FalconBomFormat; bom_export_filename: string };
  plot_settings:
    | { board_only: true; layers?: undefined }
    | {
        board_only?: undefined;
        format?: "gerber" | "post" | "svg" | "dxf" | "pdf";
        layers: string[];
        layers_to_include_on_all_layers: string[];
        output_directory: string;
        drill_shape: "none" | "small" | "full";
        scale_selection: number;
        dnp: "show" | "hide" | "crossout";
        black_and_white: boolean;
        gerber_precision: number;
        svg_precision: number;
        dxf_units: "in" | "mm";
        plot_drawing_sheet: boolean;
        subtract_solder_mask_from_silk: boolean;
        sketch_pads_on_fab_layers: boolean;
        plot_pad_numbers: boolean;
        use_drill_origin: boolean;
        mirror: boolean;
        negative: boolean;
        use_x2_format: boolean;
        include_netlist_attributes: boolean;
        use_protel_file_extension: boolean;
        create_gerber_job_file: boolean;
        disable_aperture_macros: boolean;
        fit_page_to_board: boolean;
        polygon_mode: boolean;
        single_file: boolean;
        pdf_metadata: boolean;
        front_fp_property_popups: boolean;
        back_fp_property_popups: boolean;
        force_a4: boolean;
      };
  layer_presets: { presets: { name: string; activeLayer: number; flipBoard: boolean; layers: number[]; renderLayers: string[] }[] };
  viewports: {
    viewports_2d: { name: string; x: number; y: number; w: number; h: number }[];
    viewports_3d: { name: string; xx: number; xy: number; xz: number; xw: number; yx: number; yy: number; yz: number; yw: number; zx: number; zy: number; zz: number; zw: number; wx: number; wy: number; wz: number; ww: number }[];
  };
  title_block:
    | { board_only: true; title?: undefined }
    | { board_only?: undefined; title: string; date: string; revision: string; company: string; comment1: string; comment2: string; comment3: string; comment4: string; comment5: string; comment6: string; comment7: string; comment8: string; comment9: string };
}

interface FalconSimTrace {
  command: string;
  type: string;
  signal: string;
  vector: string;
  x_axis: string;
  y_unit: "rad" | "V" | "A" | "W" | "";
  sweeps: number;
  sweep_size: number | null;
  run_labels: string[];
  x: number[];
  y: number[];
}
interface FalconSimRunReply {
  traces: FalconSimTrace[];
  csv: string | null;
  measurements: { row: number; expr: string; units: string | null; value: number | null; format: string; text: string }[];
  problems: string[];
  tuner_messages: string[];
  command: string;
  type: string;
  analysis: string;
  plot: string;
  plot_name: string | null;
  points: number | null;
  x_axis: string;
  vectors: string[];
  signals: string[];
  operating_points: { signal: string; key: string; vector: string; value: number; text: string }[];
  integrated_noise: { vector: string; value: number }[];
  netlist: string;
  log: string;
}
type FalconSimProbeReply = { kind: "current"; signal: string | null; reference: string } | { kind: "voltage"; signal: string | null; reference?: undefined };
interface FalconSimSession {
  fields: { name: string; text: string }[];
  memory: { type: number; fields: { name: string; text: string }[] }[];
  stored: boolean;
  library: boolean;
  pins: string[] | null;
  embedded: { name: string; data: string; hash: string }[];
}
interface FalconSimModelView {
  reference: string;
  source: "library" | "builtin";
  devices: { device: string; description: string; selected: boolean }[];
  types: { index: number; description: string; selected: boolean }[];
  groups: { title: string; expanded: boolean; params: { name: string; label: string; value: string; unit: string; default: string; kind: string; choices: string[] }[] }[];
  pins: { pin: string; name: string; label: string; model_pin: number | null }[];
  model_pins: string[];
  code: string;
  subckt: string;
  stored_in_value: boolean;
  store_label: string;
  store_enabled: boolean;
  library: { path: string; resolved: string; models: string[]; descriptions: (string | null)[]; model: string };
  ibis: null | {
    component: string;
    pins: { number: string; label: string; selected: boolean }[];
    models: string[];
    model: string;
    can_diff: boolean;
    diff: boolean;
    waveforms: { index: number; description: string; selected: boolean }[];
  };
  raw_spice: boolean;
  message: string;
}
interface FalconSimModelReply { session: FalconSimSession; view: FalconSimModelView }
interface FalconSimWorkbookReply {
  message: string | null;
  tabs: {
    tab: number;
    analysis: string;
    command: string;
    options: number;
    saved_cursors?: (number | null)[];
    saved_cursor_signals?: (string | null)[];
    traces?: { signal: string; vector: string; trace_type: number; x?: number[]; y?: number[] }[];
    measurements?: { expr: string; format: string; value?: string }[];
    plot_setup?: { dotted: boolean; grid: boolean; legend: boolean; margins: { top: number; right: number; bottom: number; left: number }; fixed: (FalconXY | null)[] };
    /** x_axis, cursors and log come with run. */
    x_axis?: string;
    cursors?: { cursor: string; signal: string; x: string; y: string }[];
    log?: string;
  }[];
  user_defined_signals: string[];
  cursor_formats: { x: string; y: string }[];
  workbook: string;
}
interface FalconSimSweep { scale: "dec" | "oct" | "lin"; points: string; start: string; stop: string }
interface FalconSimFormReply {
  title: string;
  new_tab: boolean;
  types: { page: string; label: string }[];
  page: string;
  fields: {
    ac: FalconSimSweep;
    sp: FalconSimSweep & { noise: boolean };
    dc: { type1: string; source1: string; start1: string; stop1: string; incr1: string; enable2: boolean; type2: string; source2: string; start2: string; stop2: string; incr2: string };
    tran: { step: string; final: string; initial: string; max_step: string; uic: boolean };
    fft: { signals: string[]; linearize: boolean };
    pz: { function: "vol" | "cur"; input: string; input_ref: string; output: string; output_ref: string; find: "both" | "poles" | "zeros" };
    noise: FalconSimSweep & { measured: string; reference: string; source: string; all: boolean };
    op: Record<string, never>;
    custom: { text: string };
  };
  nets: string[];
  sources: { V: string[]; I: string[]; R: string[]; TEMP: string[] };
  noise_sources: string[];
  directives: string;
}

interface FalconRegulatorReply {
  r1_min_ohm: number;
  r1_typ_ohm: number;
  r1_max_ohm: number;
  r2_min_ohm: number;
  r2_typ_ohm: number;
  r2_max_ohm: number;
  vout_min_v: number;
  vout_typ_v: number;
  vout_max_v: number;
  tolerance_total_min_percent: number;
  tolerance_total_max_percent: number;
}
interface FalconResistorChoice { resistance: { value_ohm: number; name: string; parts_ohm: number[] }; error_percent: number; error_text: string }
interface FalconResistorReply { two_resistors: FalconResistorChoice; three_resistors: FalconResistorChoice | null; four_resistors: FalconResistorChoice | null }
interface FalconIpc2221Reply {
  minimum_spacing_m: {
    B1InternalConductors: number;
    B2ExternalUncoatedBelow3050m: number;
    B3ExternalUncoatedAbove3050m: number;
    B4ExternalPermanentPolymerCoating: number;
    A5ExternalConformalCoating: number;
    A6ComponentLeadUncoated: number;
    A7ComponentLeadConformalCoating: number;
  };
}
/** inputs.overvoltage_category gives the impulse voltage; without it the reply is the distances. */
type FalconIec60664Reply =
  | { rated_impulse_withstand_voltage_v: number | null; clearance_mm?: undefined; creepage_mm?: undefined; min_groove_width_mm?: undefined }
  | { rated_impulse_withstand_voltage_v?: undefined; clearance_mm: number | null; creepage_mm: number | null; min_groove_width_mm: number | null };
interface FalconViaSizeReply {
  resistance_ohm: number;
  voltage_drop_v: number;
  power_loss_w: number;
  estimated_ampacity_a: number;
  thermal_resistance_c_per_w: number;
  capacitance_pf: number;
  rise_time_degradation_ps: number;
  inductance_nh: number;
  reactance_ohm: number;
  clearance_not_larger_than_pad: boolean;
}
interface FalconTrackLayer { width_m: number; area_m2: number; resistance_ohm: number; voltage_drop_v: number; power_loss_w: number }
interface FalconTrackWidthReply { current_a: number; external: FalconTrackLayer; internal: FalconTrackLayer }
interface FalconFusingReply { width_m: number; thickness_m: number; current_a: number; time_s: number; underestimated_for_long_fusing_time: boolean }
interface FalconCableReply {
  diameter_m: number;
  area_m2: number;
  resistivity_at_temperature_ohm_m: number;
  linear_resistance_ohm_per_m: number;
  max_frequency_hz: number;
  ampacity_a: number;
  resistance_dc_ohm: number;
  voltage_drop_v: number;
  dissipated_power_w: number;
}
interface FalconWavelengthReply { frequency_hz: number; period_s: number; wavelength_vacuum_m: number; wavelength_medium_m: number; speed_medium_m_per_s: number }
interface FalconAttenuatorReply { error: boolean; attenuation_db: number; z_in_ohm: number; minimum_attenuation_db: number; r1_ohm: number | null; r2_ohm: number | null; r3_ohm: number | null }
type FalconParamStatus = { param: string; status: "Ok" | "Warning" | "Error" };
/** microstrip and stripline. */
type FalconLineResult = { z0_ohm: number; angle_rad: number; width_m: number; length_m: number; epsilon_eff: number; unit_prop_delay_ps_per_cm: number; conductor_loss_db: number; dielectric_loss_db: number; skin_depth_m: number; statuses: FalconParamStatus[] };
/** coplanar and grounded_coplanar. */
type FalconCoplanarResult = FalconLineResult & { gap_m: number };
type FalconCoupledResult = {
  z0_even_ohm: number;
  z0_odd_ohm: number;
  z_diff_ohm: number;
  angle_rad: number;
  width_m: number;
  spacing_m: number;
  length_m: number;
  epsilon_eff_even: number;
  epsilon_eff_odd: number;
  unit_prop_delay_even_ps_per_cm: number;
  unit_prop_delay_odd_ps_per_cm: number;
  skin_depth_m: number;
  statuses: FalconParamStatus[];
};
type FalconCoupledMicrostripResult = FalconCoupledResult & { conductor_loss_even_db: number; conductor_loss_odd_db: number; dielectric_loss_even_db: number; dielectric_loss_odd_db: number };
type FalconRoundResult = { z0_ohm: number; angle_rad: number; inner_diameter_m: number; outer_diameter_m: number; length_m: number; epsilon_eff: number; conductor_loss_db: number; dielectric_loss_db: number; statuses: FalconParamStatus[] };
type FalconTwistedPairResult = FalconRoundResult & { skin_depth_m: number };
type FalconCoaxResult = FalconRoundResult & { te_modes: string; tm_modes: string };
type FalconWaveguideResult = { z0_ohm: number; z_field_ohm: number; angle_rad: number; width_a_m: number; height_b_m: number; length_m: number; epsilon_eff: number; conductor_loss_db: number; dielectric_loss_db: number; te_modes: string; tm_modes: string; statuses: FalconParamStatus[] };
/** result follows args.model. */
interface FalconTranslineReply { converged: boolean; result: FalconLineResult | FalconCoplanarResult | FalconCoupledResult | FalconCoupledMicrostripResult | FalconTwistedPairResult | FalconCoaxResult | FalconWaveguideResult }
interface FalconBoardClassReply { classes: { class: number; min_line_width_m: number; min_clearance_m: number; min_via_diameter_over_hole_m: number | null; min_plated_pad_diameter_over_hole_m: number | null; min_unplated_pad_diameter_over_hole_m: number | null }[] }
interface FalconGalvanicReply {
  entries: { name: string; symbol: string; potential_v: number }[];
  cells: { difference_mv: number; difference_mv_text: string; verdict: "SameMetal" | "WithinThreshold" | "RowIsMoreNoble" | "RowIsMoreAnodic"; shade: number }[][];
}

interface FalconQueryResults {
  "summary": FalconSummaryReply;
  "items": FalconItemsReply;
  "item": FalconItemReply;
  "item.properties": FalconItemPropertiesReply;
  "history": FalconHistoryReply;
  "components": FalconComponentsReply;
  "nets": FalconNetsReply;
  "layers": FalconLayersReply;
  "variants": FalconVariantsReply;
  "variant.item": FalconVariantItemReply;
  "annotation.check": FalconAnnotationReply;
  "grid.snap": FalconGridSnapReply;
  "terminal.point": FalconTerminalReply;
  "schematic.wire_label_name": FalconWireLabelReply;
  "bus.members": { members: FalconBusMember[] };
  "symbol.fields": FalconSymbolFieldsReply;
  "symbol.fields_table": FalconFieldsTableReply;
  "schematic.find": FalconSchematicFindReply;
  "schematic.search": FalconSchematicSearchReply;
  "board.search": FalconBoardSearchReply;
  "drc.markers": FalconDrcMarkersReply;
  "erc.markers": FalconErcMarkersReply;
  "drc.report": FalconCheckReportReply;
  "erc.report": FalconCheckReportReply;
  "drc_rules": FalconDrcRulesReply;
  "drc_rules.matches": FalconDrcMatchesReply;
  "custom_rules.check": FalconRulesCheckReply;
  "board.diff_footprint": FalconInspectionReply;
  "board.inspect_clearance": FalconInspectionReply;
  "board.inspect_constraints": FalconInspectionReply;
  "board.inspect_violation": FalconInspectionReply;
  "sch.diff_symbol": FalconDiffSymbolReply;
  "design.audit": FalconAuditReply;
  "board.autoroute_failed": FalconAutorouteFailedReply;
  "board.autoroute_intent": FalconAutorouteIntentReply;
  "board.expand_connection": FalconIdsReply;
  "board.filter_selection": FalconIdsReply;
  "board.select_net": FalconIdsReply;
  "board.select_sheet": FalconIdsReply;
  "board.sync_selection": FalconIdsReply;
  "board.unroute_segment_remainder": FalconIdsReply;
  "board.select_box": FalconSelectBoxReply;
  "board.select_lasso": FalconSelectLassoReply;
  "board.select_point": FalconSelectPointReply;
  "board.grab_unconnected": FalconItemIdsReply;
  "board.select_unconnected": FalconItemIdsReply;
  "board.export_hyperlynx": FalconExportTextReply;
  "board.export_specctra_dsn": FalconExportTextReply;
  "board.export_idf": { emn: string; emp: string };
  "board.export_vrml": { text: string; messages: string[] };
  "board.footprint_field_table": { footprint: string; fields: FalconFieldRow[] };
  "footprint.field_table": { document: string; fields: FalconFieldRow[] };
  "board.generators": FalconGeneratorsReply;
  "board.import_layers": FalconImportLayersReply;
  "board.measure": FalconMeasureReply;
  /** Nanometres. grid and drill are present when the call names no type. */
  "board.origin": { type: "grid" | "drill"; point: FalconXY; grid?: FalconXY; drill?: FalconXY };
  /** Nanometres, not the millimetres of falcon.find. Axis-aligned boxes. */
  "item.bounding_box": { items: { id: string; x: number; y: number; width: number; height: number }[]; missing: string[] };
  /** Nanometres. No solder mask or paste margin. */
  "pad.polygon": { pads: { id: string; layer: string; on_layer: boolean; outline_count: number; outline: FalconXY[] }[] };
  /** Nanometres. */
  "text.extents": { x: number; y: number; width: number; height: number; font: string; font_substituted: boolean };
  "board.migrate_3d_models_missing": FalconMissingModelsReply;
  "board.unresolved_wrl_references": { count: number; has_unresolved: boolean };
  "board.model3d": FalconModel3dReply;
  "board.multichannel_areas": FalconMultichannelReply;
  "board.rule_area_sources": FalconRuleAreaSourcesReply;
  "board.net_colors": FalconNetColorsReply;
  "board.net_inspector": FalconNetInspectorReply;
  "board.net_items": FalconNetItemsReply;
  "board.nets": FalconBoardNetsReply;
  "board.ratsnest": FalconRatsnestReply;
  "board.netclass_assignment": FalconNetclassAssignmentReply;
  "schematic.netclass_assignment": FalconNetclassAssignmentReply;
  "board.route_selected_anchors": FalconRouteAnchorsReply;
  "board.snap": FalconSnapReply;
  "board.statistics": FalconStatisticsReply;
  "board_item.edit_points": FalconBoardEditPointsReply;
  "sch_item.edit_points": FalconPointsReply;
  "lib_shape.edit_points": FalconPointsReply;
  "board_item.vertices": { vertices: FalconXY[] };
  "board_stackup.report": { report: string };
  "pcb.courtyard_conflicts": FalconCourtyardReply;
  "zone.auto_assigned_priorities": { changed: boolean; priorities: Record<string, number> };
  "tuning_profile.calculate": FalconTuningCalculateReply;
  "calc.regulator": FalconRegulatorReply;
  "calc.resistor_combination": FalconResistorReply;
  "calc.spacing_ipc2221": FalconIpc2221Reply;
  "calc.spacing_iec60664": FalconIec60664Reply;
  "calc.via_size": FalconViaSizeReply;
  "calc.track_width": FalconTrackWidthReply;
  "calc.fusing_current": FalconFusingReply;
  "calc.cable_size": FalconCableReply;
  "calc.wavelength": FalconWavelengthReply;
  "calc.attenuator": FalconAttenuatorReply;
  "calc.transline": FalconTranslineReply;
  "calc.eseries": { values_ohm: number[]; mantissas: number[] };
  "calc.color_code": { resistance_ohm: number; tolerance_percent: number };
  "calc.board_class": FalconBoardClassReply;
  "calc.galvanic_corrosion": FalconGalvanicReply;
  "library.list": FalconLibraryListReply;
  "library.items": FalconLibraryItemsReply;
  "library.item": FalconLibraryItemReply;
  "library.search": FalconLibrarySearchReply;
  "part.search": FalconPartSearchReply;
  "design_block.libraries": FalconDesignBlockLibrariesReply;
  "design_block.list": FalconDesignBlockListReply;
  "design_block.info": FalconDesignBlockInfoReply;
  "design_block.layout": FalconDesignBlockLayoutReply;
  "ds_item": FalconSheetItemReply;
  "ds_items": FalconSheetItemsReply;
  "ds_settings": { properties: FalconSheetProperty[] };
  "ds_preview": FalconSheetPreviewReply;
  "footprint.check": FalconFootprintCheckReply;
  "footprint.copy": { footprint: string; text: string };
  "footprint.export_file": { file_name: string; text: string };
  "footprint.pad_table": FalconPadTableReply;
  "footprint.wizards": FalconWizardsReply;
  "footprint.assignments": FalconAssignmentsReply;
  "footprint.auto_associate": FalconAutoAssociateReply;
  "footprint.candidates": FalconCandidatesReply;
  "footprint.legacy": FalconLegacyReply;
  "lib_symbol.check": { messages: string[] };
  "lib_symbol.file_symbols": { symbols: { name: string; derived: boolean; exists: boolean }[] };
  "lib_symbol.items": FalconLibSymbolItemsReply;
  "lib_symbol.text": FalconTextReply;
  "lib_item.copy": FalconTextReply;
  "clipboard.copy": FalconTextReply;
  "clipboard.copy_as_text": FalconTextReply;
  "schematic.kicad_netlist": FalconTextReply;
  "lib_symbol.pin_table": { csv: string; pins: (FalconPinRow & { id: string })[] };
  "lib_pin.parse_table": { pins: (FalconPinRow & { id: null })[]; messages: string[] };
  "lib_symbol.pin_table_text": { csv: string };
  "symbol.library_links": { rows: { lib_id: string; references: string; orphan: boolean; candidates: string[] }[] };
  "symbol_library.fields_table": FalconLibraryFieldsReply;
  "circuit.copy": FalconCircuitReply;
  "project.rescue_candidates": FalconRescueReply;
  "sch.bom_generator": FalconBomGeneratorReply;
  "sch.bom_netlist": FalconBomNetlistReply;
  "schematic.bus_migrations": FalconBusMigrationsReply;
  "schematic.connection_at": { net: string };
  "schematic.drag_net_collision": FalconDragCollisionReply;
  "schematic.expand_connection": FalconExpandConnectionReply;
  "schematic.item_name": { name: string | null };
  "schematic.net_navigator": FalconNetNavigatorReply;
  "schematic.update_symbol_fields": { names: string[] };
  "sheet.drop_target": FalconDropTargetReply;
  "sheet.pin_sync": FalconPinSyncReply;
  "setup": FalconSetupPages[keyof FalconSetupPages];
  "sim.run": FalconSimRunReply;
  "sim.trace": FalconSimTrace;
  "sim.signals": { command: string; type: string; signals: string[] };
  "sim.probe": FalconSimProbeReply;
  "sim.tuner": { reference: string; value: number; min: number; max: number };
  "sim.ngspice": { found: boolean; path: string | null; problem: string | null };
  "sim.model_editor": FalconSimModelReply;
  "sim.library_model_editor": FalconSimModelReply;
  "sim.workbook": FalconSimWorkbookReply;
  "sim.workbook_text": { workbook: string };
  "sim.command_form": FalconSimFormReply;
  "sim.command_build": { command: string; type: string };
}
