use std::collections::{BTreeMap, BTreeSet};

use falcon_engine::ax::{Doc, engine_docs};
use falcon_engine::core::{ArgDef, ArgKind, FileArg, PROJECT_OPS, VCS_COMMANDS, VCS_QUERIES};
use serde_json::Value;

use crate::policy::{self, Route};
use crate::sugar;

pub const FILE_NAME: &str = "falcon-operations.d.ts";

const WAYPOINT_KEYS: [&str; 5] = ["from", "to", "layer", "width", "net"];
const PAD_ENDS: [(&str, &str); 2] = [("board.add_track", "start"), ("board.add_track", "end")];

const PREAMBLE: &str = r#"// Argument types of every Falcon command and query, generated from the engine registries.
// It goes beside falcon.d.ts. To read one operation, search this file for its quoted name, such as "item.move":
//
// FalconCommandArgs: falcon.apply. FalconQueryArgs: falcon.query. FalconPlanArgs: only a plan step of the `do` tool.
//
// With this file, a direct falcon.apply or falcon.query with a literal name is checked: an unknown name, a wrong
// argument or a missing one is an error. A name held in a `string` variable is not checked. TypeScript widens the
// name in a call object built before the call to `string`, so give such an object a type:
//   /** @type {FalconCommandCall} */
//   const call = { command: "item.move", args: { ids: ["R1"], dx: "1mm" } };
//   falcon.apply(call);
//
// A length is a whole number of nanometres or a string with its unit. A plain number between 1 and 999 is refused on a
// board. On a sheet a length is also a multiple of 100 nm. Other spellings that the host forgives (`id` for `ids`, a
// count as a string) are not declared.
//
// The reply of falcon.query is typed for a literal name: FalconQueryResults, at the end of this file, names the type of
// each query. A reply of falcon.query("setup", {page}) follows the page, see FalconSetupPages. A name held in a `string`
// variable gives any.

/// <reference path="./falcon.d.ts" />

/** A UUID, a handle, a reference such as "U1", a pad such as "U1.3", or a "pcb:" or "sch:" name. A Git or project step takes a UUID. */
type FalconId = string;
type FalconUnit = "nm" | "um" | "µm" | "mm" | "cm" | "mil" | "mils" | "thou" | "in" | "inch";
/** A number is nanometres. */
type FalconLength = number | `${number}${FalconUnit}` | `${number} ${FalconUnit}`;
type FalconPoint = [FalconLength, FalconLength];
/** A point, or a pad as "REF.PIN" or "REF:PIN". */
type FalconAnchor = FalconPoint | `${string}.${string}` | `${string}:${string}`;
/** Any JSON value. The operation checks its shape; the comment of the argument describes it. */
type FalconJson = unknown;
type FalconFieldEdit = { reference: string; field: string; value: string };
"#;

const EPILOGUE: &str = r#"
/** One call of falcon.apply. */
type FalconCommandCall = FalconCall<FalconCommandArgs>;
/** One step of a `do` plan. */
type FalconPlanStep = FalconCommandCall | FalconCall<FalconQueryArgs> | FalconCall<FalconPlanArgs>;
"#;

const QUERY_RESULTS: &str = include_str!("operation_types/query_results.d.ts");

#[derive(Clone, Copy, PartialEq)]
enum Surface {
    Script,
    Plan,
    Direct,
}

struct Entry<'a> {
    name: &'a str,
    title: &'a str,
    args: &'a [ArgDef],
    surface: Surface,
    note: String,
}

pub fn declarations() -> String {
    let docs: BTreeMap<String, Doc> = engine_docs().into_iter().map(|doc| (doc.name.clone(), doc)).collect();
    let mut operations: Vec<policy::Operation> = policy::operations().collect();
    operations.sort_by_key(|op| op.name);
    let (mut commands, mut queries, mut plans) = (Vec::new(), Vec::new(), Vec::new());
    for op in &operations {
        let route = policy::route_of(op.name);
        let reads_files = op.args.iter().any(|def| def.file == Some(FileArg::Reads));
        let script = route == Route::Script;
        if script {
            let list = if op.command { &mut commands } else { &mut queries };
            list.push(Entry { name: op.name, title: op.title, args: op.args, surface: Surface::Script, note: sugar::text_for(op.name).unwrap_or_default() });
        }
        if !script || reads_files {
            let git = VCS_COMMANDS.iter().any(|def| def.name == op.name) || VCS_QUERIES.iter().any(|def| def.name == op.name);
            let level = match route {
                Route::Step { needs } => format!(" It needs level {}.", needs.name()),
                Route::Script | Route::Project | Route::Interactive => String::new(),
            };
            let surface = if git { Surface::Direct } else { Surface::Plan };
            plans.push(Entry { name: op.name, title: op.title, args: op.args, surface, note: format!("Plan step only.{level}") });
        }
    }
    plans.extend(PROJECT_OPS.iter().map(|def| Entry { name: def.name, title: def.title, args: def.args, surface: Surface::Direct, note: "Project operation, plan step only.".to_owned() }));
    plans.sort_by_key(|entry| entry.name);

    let mut out = PREAMBLE.to_owned();
    for (interface, entries) in [("FalconCommandArgs", commands), ("FalconQueryArgs", queries), ("FalconPlanArgs", plans)] {
        out.push_str(&format!("\ninterface {interface} {{\n"));
        for entry in &entries {
            declare(&mut out, entry, &docs[entry.name]);
        }
        out.push_str("}\n");
    }
    out.push_str(EPILOGUE);
    out.push_str(QUERY_RESULTS);
    out
}

fn comment(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").replace("*/", "* /")
}

fn declare(out: &mut String, entry: &Entry, doc: &Doc) {
    let about = comment(&format!("{}. {} {}", entry.title, doc.about, entry.note));
    out.push_str(&format!("  /** {about} */\n  {}: ", Value::from(entry.name)));
    let waypoints = entry.surface == Surface::Script && sugar::SUGAR.iter().any(|(command, arg, _)| *command == entry.name && *arg == "waypoints");
    let mut seen = BTreeSet::new();
    let args: Vec<&ArgDef> = entry.args.iter().filter(|def| seen.insert(def.name)).collect();
    let mut properties = Vec::new();
    for def in &args {
        let unit = doc.args.iter().find(|arg| arg.name == def.name);
        let about = unit.map(|arg| comment(&arg.about)).unwrap_or_default();
        let length = unit.is_some_and(|arg| arg.kind == "nm");
        if entry.surface == Surface::Script && def.file == Some(FileArg::Reads) {
            properties.push(property(def.name, "never", false, "Names a file, which a script cannot read; use a plan step."));
            continue;
        }
        let kind = if entry.surface == Surface::Script && PAD_ENDS.contains(&(entry.name, def.name)) { "FalconAnchor".to_owned() } else { type_of(def, length, entry.surface) };
        properties.push(property(def.name, &kind, def.required && def.default.is_none(), &about));
    }
    if entry.surface == Surface::Script {
        for (_, arg, text) in sugar::SUGAR.iter().filter(|(command, arg, _)| *command == entry.name && !args.iter().any(|def| def.name == *arg)) {
            let kind = if *arg == "waypoints" { "never" } else { "string" };
            properties.push(property(arg, kind, false, &comment(text)));
        }
    }
    if properties.is_empty() {
        out.push_str("{ [key: symbol]: never }");
    } else {
        out.push_str(&format!("{{\n{}  }}", properties.concat()));
    }
    if waypoints {
        let mut straight = vec![property("waypoints", "FalconPoint[]", true, "Corners of straight segments between from and to. No router runs.")];
        for def in &args {
            straight.push(if WAYPOINT_KEYS.contains(&def.name) {
                let length = doc.args.iter().any(|arg| arg.name == def.name && arg.kind == "nm");
                property(def.name, &type_of(def, length, entry.surface), matches!(def.name, "from" | "to" | "layer"), "")
            } else {
                property(def.name, "never", false, "")
            });
        }
        out.push_str(&format!(" | {{\n{}  }}", straight.concat()));
    }
    out.push_str(";\n");
}

fn property(name: &str, kind: &str, required: bool, about: &str) -> String {
    let about = if about.is_empty() { String::new() } else { format!("    /** {about} */\n") };
    let optional = if required { "" } else { "?" };
    let null = if required || matches!(kind, "never" | "FalconJson") { "" } else { " | null" };
    format!("{about}    {name}{optional}: {kind}{null};\n")
}

fn literals(values: &[&str]) -> String {
    values.iter().map(|value| Value::from(*value).to_string()).collect::<Vec<_>>().join(" | ")
}

fn type_of(def: &ArgDef, length: bool, surface: Surface) -> String {
    let direct = surface == Surface::Direct;
    let scalar = if length && !direct { "FalconLength" } else { "number" };
    let point = if direct { "[number, number]" } else { "FalconPoint" };
    let anchor = if direct { "([number, number] | `${string}:${string}`)" } else { "FalconAnchor" };
    match def.kind {
        ArgKind::Id => "FalconId".to_owned(),
        ArgKind::Ids => "FalconId[]".to_owned(),
        ArgKind::Text if !def.values.is_empty() => literals(def.values),
        ArgKind::Text => "string".to_owned(),
        ArgKind::Texts if !def.values.is_empty() => format!("({} | (string & {{}}))[]", literals(def.values)),
        ArgKind::Texts => "string[]".to_owned(),
        ArgKind::Integer | ArgKind::Length | ArgKind::Number => scalar.to_owned(),
        ArgKind::Angle => "0 | 90 | 180 | 270".to_owned(),
        ArgKind::Bool => "boolean".to_owned(),
        ArgKind::Json if length => scalar.to_owned(),
        ArgKind::Json => "FalconJson".to_owned(),
        ArgKind::Point => point.to_owned(),
        ArgKind::Points => format!("{point}[]"),
        ArgKind::Box => format!("[{scalar}, {scalar}, {scalar}, {scalar}]"),
        ArgKind::Anchor => anchor.to_owned(),
        ArgKind::Anchors => format!("{anchor}[]"),
        ArgKind::FieldEdits => "FalconFieldEdit[]".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use falcon_engine::ax::nm_of;
    use falcon_engine::core::Call;
    use serde_json::{Map, json};

    use super::*;

    fn section<'a>(text: &'a str, interface: &str) -> &'a str {
        let from = &text[text.find(&format!("\ninterface {interface} {{\n")).expect("the interface is declared")..];
        &from[..from.find("\n}\n").expect("the interface is closed")]
    }

    fn entry<'a>(section: &'a str, name: &str) -> Option<&'a str> {
        let from = &section[section.find(&format!("\n  \"{name}\": "))? + 1..];
        Some(&from[..from.find("\n  /** ").unwrap_or(from.len())])
    }

    #[test]
    fn each_operation_is_declared_only_where_it_can_run() {
        let text = declarations();
        let (commands, queries, plans) = (section(&text, "FalconCommandArgs"), section(&text, "FalconQueryArgs"), section(&text, "FalconPlanArgs"));
        for op in policy::operations() {
            let script = entry(if op.command { commands } else { queries }, op.name);
            assert!(entry(if op.command { queries } else { commands }, op.name).is_none(), "{}", op.name);
            if op.refusal().is_some() {
                assert!(script.is_none() && entry(plans, op.name).is_some(), "{} is refused in a script", op.name);
            } else {
                assert!(script.is_some() || entry(plans, op.name).is_some(), "{} is missing", op.name);
            }
        }
        for def in PROJECT_OPS {
            assert!(entry(plans, def.name).is_some() && entry(commands, def.name).is_none(), "{}", def.name);
        }
    }

    #[test]
    fn every_script_query_and_setup_page_has_a_reply_type() {
        let text = declarations();
        let (queries, results, pages) = (section(&text, "FalconQueryArgs"), section(&text, "FalconQueryResults"), section(&text, "FalconSetupPages"));
        for op in policy::operations().filter(|op| !op.command) {
            assert!(entry(queries, op.name).is_none() || results.contains(&format!("\n  \"{}\": ", op.name)), "{} has no reply type", op.name);
        }
        let setup = policy::operation("setup").expect("setup exists");
        for page in setup.args.iter().flat_map(|def| def.values) {
            assert!(pages.lines().any(|line| line.strip_prefix("  ").is_some_and(|line| line.strip_prefix(page).is_some_and(|rest| rest.starts_with(':')))), "setup page {page} has no reply type");
        }
    }

    #[test]
    fn a_command_that_writes_files_is_a_plan_step_and_placing_a_design_block_is_not() {
        let text = declarations();
        let (commands, plans) = (section(&text, "FalconCommandArgs"), section(&text, "FalconPlanArgs"));
        for name in ["project.create", "design_block.delete", "design_block.save_selection", "sheet.add", "symbol_library.add"] {
            assert!(entry(commands, name).is_none() && entry(plans, name).is_some(), "{name}: a script's draft refuses the file it stages");
        }
        for name in ["design_block.place", "design_block.place_linked", "footprint.new"] {
            assert!(entry(commands, name).is_some() && entry(plans, name).is_none(), "{name}");
        }
    }

    #[test]
    fn a_move_requires_its_items_and_takes_offsets_with_units() {
        let text = declarations();
        let moved = entry(section(&text, "FalconCommandArgs"), "item.move").expect("item.move is declared");
        assert!(moved.contains("\n    ids: FalconId[];\n"), "{moved}");
        assert!(moved.contains("\n    dx?: FalconLength | null;\n"), "{moved}");
    }

    #[test]
    fn every_unit_the_type_allows_is_one_the_host_reads() {
        let line = PREAMBLE.lines().find_map(|line| line.strip_prefix("type FalconUnit = ")).expect("the unit type");
        let units: Vec<&str> = line.trim_end_matches(';').split(" | ").map(|unit| unit.trim_matches('"')).collect();
        assert_eq!(units.len(), 10);
        for unit in units {
            assert!(nm_of(&format!("1{unit}")).is_some() && nm_of(&format!("1 {unit}")).is_some(), "{unit}");
        }
    }

    #[test]
    fn the_waypoint_form_takes_exactly_the_keys_the_host_takes() {
        let route = policy::operation("board.route").expect("board.route exists");
        assert!(WAYPOINT_KEYS.iter().all(|key| route.args.iter().any(|def| def.name == *key)));
        let expand = |extra: Option<&str>| {
            let mut args: Map<String, Value> = WAYPOINT_KEYS.iter().map(|key| ((*key).to_owned(), json!("A"))).collect();
            args.insert("waypoints".to_owned(), json!([[1_000_000, 0]]));
            if let Some(extra) = extra {
                args.insert(extra.to_owned(), json!(true));
            }
            let mut calls = vec![Call { command: "board.route".to_owned(), args: Value::Object(args) }];
            sugar::expand_routes(&mut calls, &mut vec![None]).is_ok()
        };
        assert!(expand(None));
        for def in route.args.iter().filter(|def| !WAYPOINT_KEYS.contains(&def.name)) {
            assert!(!expand(Some(def.name)), "{}", def.name);
        }
    }

    #[test]
    fn a_script_type_declares_each_extra_argument_the_host_rewrites() {
        let text = declarations();
        let commands = section(&text, "FalconCommandArgs");
        for (command, arg, _) in sugar::SUGAR {
            let declared = entry(commands, command).expect("a rewritten command is declared");
            assert!(declared.contains(&format!("    {arg}: ")) || declared.contains(&format!("    {arg}?: ")), "{command} {arg}: {declared}");
        }
    }
}
