use std::collections::BTreeMap;
use std::fmt::Write;

use falcon_engine::ax::Doc;

const INDEX: &str = include_str!("pcbnew_index.tsv");
const LOAD_BOARD: &str = "Starts falcon api serve: set FALCON_BINARY to the falcon program. Inside a running plugin, GetBoard reads the open board instead.";

struct Callable {
    signature: &'static str,
    module: &'static str,
    origin: &'static str,
    doc: &'static str,
    effects: &'static str,
}

#[derive(Default)]
struct Index {
    functions: BTreeMap<&'static str, Callable>,
    classes: BTreeMap<&'static str, &'static str>,
    methods: BTreeMap<&'static str, BTreeMap<&'static str, (&'static str, Callable)>>,
}

fn index() -> Index {
    let mut index = Index::default();
    for line in INDEX.lines() {
        let cells: Vec<&'static str> = line.split('\t').map(|s| if s == "-" { "" } else { s }).collect();
        match cells[..] {
            ["F", name, signature, module, origin, doc, effects] => {
                index.functions.insert(name, Callable { signature, module, origin, doc, effects });
            }
            ["C", name, lineage] => {
                index.classes.insert(name, lineage);
            }
            ["M", owner, name, kind, signature, module, origin, doc, effects] => {
                index.methods.entry(owner).or_default().insert(name, (kind, Callable { signature, module, origin, doc, effects }));
            }
            _ => unreachable!("tools/ax/pcbnew_index.py writes no row of this shape: {line:?}"),
        }
    }
    index
}

fn effect(word: &str) -> &'static str {
    match word {
        "board" => "can edit the board, at once or at the next flush",
        "files" => "writes or removes files",
        "falcon" => "can start the falcon program",
        "plot" => "can write plot files in the output directory of the plot options, relative to the board's folder (that folder when unset)",
        "raises" => "every call raises an error",
        _ => unreachable!("tools/ax/pcbnew_index.py writes no effect of this name: {word:?}"),
    }
}

fn notes(name: &str, call: &Callable) -> Vec<String> {
    let gap = super::table(super::GAPS_START, super::GAPS_END)
        .find(|cells| matches!(cells[..], [module, origin, _] if module.trim_matches('`') == call.module && origin.trim_matches('`') == call.origin))
        .and_then(|cells| cells.last().copied());
    let doc = (!call.doc.is_empty()).then(|| call.doc.to_owned());
    let load = (name == "LoadBoard").then(|| LOAD_BOARD.to_owned());
    let effects = (!call.effects.is_empty()).then(|| format!("Effects: {}.", call.effects.split(',').map(effect).collect::<Vec<_>>().join("; ")));
    doc.into_iter().chain(load).chain(effects).chain(gap.map(|why| format!("NotImplementedError: {why}"))).collect()
}

fn spaced(name: &str) -> String {
    let mut words = String::new();
    let mut after_lower = false;
    for c in name.chars() {
        if c == '_' || (c.is_uppercase() && after_lower) {
            words.push(' ');
        }
        after_lower = c.is_lowercase();
        if c != '_' {
            words.extend(c.to_lowercase());
        }
    }
    words
}

fn row(wanted: &str, about: String) -> Doc {
    let about = format!("{about} Print it with falcon plugin api --python {wanted}.");
    Doc { name: format!("pcbnew.{wanted}"), via: "python", about, args: Vec::new() }
}

fn function_row(name: &str, call: &Callable) -> Doc {
    let notes = notes(name, call).join(" ").replace('`', "");
    row(name, format!("Python plugin function pcbnew.{name}{} ({}). {notes}", call.signature, spaced(name)))
}

fn method_row(class: &str, name: &str, exact: bool, (owner, kind, call): (&str, &str, &Callable)) -> Doc {
    let kind = if kind == "method" { String::new() } else { format!("{kind} ") };
    let mut said = vec![format!("Python plugin {kind}{class}.{name}{}.", call.signature)];
    if owner != class {
        said.push(format!("Inherited from {}.", owner.rsplit('.').next().unwrap_or(owner)));
    }
    said.extend(notes(name, call).iter().map(|note| note.replace('`', "")));
    if exact {
        row(&format!("{class}.{name}"), said.join(" "))
    } else {
        Doc { name: format!("pcbnew.{class}.{name}"), via: "python", about: said.join(" "), args: Vec::new() }
    }
}

pub(super) fn docs() -> Vec<Doc> {
    index().functions.iter().map(|(name, call)| function_row(name, call)).collect()
}

pub(in crate::ax) struct Unknown {
    pub cause: String,
    pub hint: String,
    pub choices: Vec<String>,
}

pub(in crate::ax) fn named(query: &str) -> Option<Result<Vec<Doc>, Unknown>> {
    let asked = query.strip_suffix("()").unwrap_or(query);
    let (wanted, prefixed) = asked.strip_prefix("pcbnew.").map_or((asked, false), |rest| (rest, true));
    let identifiers = wanted.split('.').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    if !identifiers || !(prefixed || wanted.contains('.')) {
        return None;
    }
    index().rows(wanted, prefixed)
}

fn entry(title: &str, name: &str, call: &Callable) -> String {
    let mut text = format!("{title}{}\n", call.signature);
    for note in notes(name, call) {
        writeln!(text, "    {note}").expect("a String takes text");
    }
    text
}

impl Index {
    fn members(&self, class: &str) -> Option<BTreeMap<&'static str, (&'static str, &'static str, &Callable)>> {
        let mut members = BTreeMap::new();
        for owner in self.classes.get(class)?.split(',') {
            for (&name, (kind, call)) in self.methods.get(owner).into_iter().flatten() {
                members.entry(name).or_insert((owner, *kind, call));
            }
        }
        Some(members)
    }

    fn rows(&self, wanted: &str, prefixed: bool) -> Option<Result<Vec<Doc>, Unknown>> {
        if let Some(call) = self.functions.get(wanted).filter(|_| prefixed) {
            return Some(Ok(vec![function_row(wanted, call)]));
        }
        let (class, name) = wanted.split_once('.').map_or((wanted, None), |(class, name)| (class, Some(name)));
        let Some(members) = self.members(class) else {
            return prefixed.then(|| {
                Err(Unknown {
                    cause: format!("pcbnew has no {wanted}"),
                    hint: "falcon plugin api --python lists the functions and classes; constants are not listed".to_owned(),
                    choices: self.cased(wanted).into_iter().collect(),
                })
            });
        };
        Some(match name {
            None if members.is_empty() => Ok(vec![row(class, format!("Python plugin class {class} with no public methods. Constants are not listed."))]),
            None => Ok(members.into_iter().map(|(name, member)| method_row(class, name, false, member)).collect()),
            Some(name) => members.get(name).map(|&member| vec![method_row(class, name, true, member)]).ok_or_else(|| Unknown {
                cause: format!("pcbnew class {class} has no method {name}"),
                hint: format!("search {{query: \"pcbnew.{class}\"}} lists its methods"),
                choices: vec![self.cased(wanted).unwrap_or_else(|| format!("pcbnew.{class}"))],
            }),
        })
    }

    fn cased(&self, wanted: &str) -> Option<String> {
        let (class, name) = wanted.split_once('.').map_or((wanted, None), |(class, name)| (class, Some(name)));
        let same = |known: &&&str, asked: &str| known.eq_ignore_ascii_case(asked);
        if name.is_none() && let Some(function) = self.functions.keys().find(|known| same(known, class)) {
            return Some(format!("pcbnew.{function}"));
        }
        let class = self.classes.keys().find(|known| same(known, class))?;
        let Some(name) = name else { return Some(format!("pcbnew.{class}")) };
        self.members(class)?.keys().find(|known| same(known, name)).map(|name| format!("pcbnew.{class}.{name}"))
    }

    fn method(class: &str, name: &str, kind: &str, call: &Callable) -> String {
        let kind = if kind == "method" { String::new() } else { format!("{kind} ") };
        entry(&format!("{kind}{class}.{name}"), name, call)
    }

    fn everything(&self) -> String {
        let mut text = "# The pcbnew package of Falcon. `falcon plugin api --python NAME` prints a function, a class or Class.method. Constants are not listed.\n".to_owned();
        for (name, call) in &self.functions {
            text.push_str(&entry(&format!("pcbnew.{name}"), name, call));
        }
        text.push_str("\n# Classes\n");
        for name in self.classes.keys().filter(|name| !name.contains('.') && !name.starts_with('_')) {
            writeln!(text, "{name}").expect("a String takes text");
        }
        text
    }

    fn one(&self, wanted: &str) -> Option<String> {
        if let Some(call) = self.functions.get(wanted) {
            return Some(entry(&format!("pcbnew.{wanted}"), wanted, call));
        }
        if let Some(members) = self.members(wanted) {
            let methods = members.iter().map(|(name, (_, kind, call))| Self::method(wanted, name, kind, call));
            return Some(std::iter::once(format!("class {wanted}\n")).chain(methods).collect());
        }
        let (class, name) = wanted.split_once('.')?;
        let members = self.members(class)?;
        let (_, kind, call) = members.get(name)?;
        Some(Self::method(class, name, kind, call))
    }
}

pub(crate) fn api(wanted: Option<&str>) -> Result<String, String> {
    let index = index();
    let Some(wanted) = wanted else { return Ok(index.everything()) };
    index
        .one(wanted.strip_prefix("pcbnew.").unwrap_or(wanted))
        .ok_or_else(|| format!("pcbnew has no {wanted}: falcon plugin api --python lists the functions and classes"))
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use falcon_engine::ax::Doc;
    use serde_json::{Value, json};

    use super::super::super::{Syntax, Views, call};
    use super::api;

    fn search(docs: &[Doc], mut args: Value) -> Result<Value, String> {
        args["format"] = json!("json");
        call(None, &mut Views::default(), docs, "search", args, Syntax::Mcp).map(|reply| serde_json::from_str(&reply.text).unwrap())
    }

    fn names(found: &Value) -> Vec<String> {
        found["results"].as_array().unwrap().iter().map(|hit| hit["name"].as_str().unwrap().to_owned()).collect()
    }

    #[test]
    fn contract_an_mcp_search_gives_an_inherited_method_with_its_gap_under_each_spelling() {
        let docs = crate::codemode::docs();
        for query in ["pcbnew.PAD.Flip", "PAD.Flip", "PAD.Flip()", "api:PAD.Flip"] {
            let found = search(&docs, json!({ "query": query })).unwrap();
            assert_eq!(names(&found), ["pcbnew.PAD.Flip"], "{query}: {found}");
            let about = found["results"][0]["about"].as_str().unwrap();
            for said in ["PAD.Flip(centre, direction).", "Inherited from BOARD_ITEM.", "NotImplementedError: Not for an item inside a footprint", "falcon plugin api --python PAD.Flip."] {
                assert!(about.contains(said), "{query}: {about}");
            }
        }
        let batch = search(&docs, json!({ "query": "PAD.Flip; pcbnew.LoadBoard" })).unwrap();
        assert_eq!(names(&batch), ["PAD.Flip", "pcbnew.LoadBoard"], "{batch}");
        assert!(!docs.iter().any(|doc| doc.name == "pcbnew.PAD.Flip"), "methods are built on demand");
    }

    #[test]
    fn contract_the_pages_of_a_class_search_hold_each_method_of_the_shell_listing_once() {
        let docs = crate::codemode::docs();
        let listed: Vec<String> = api(Some("PAD"))
            .unwrap()
            .lines()
            .filter(|line| !line.starts_with(' ') && *line != "class PAD")
            .map(|line| format!("pcbnew.{}", line.split('(').next().unwrap().rsplit(' ').next().unwrap()))
            .collect();
        let (mut paged, mut from) = (Vec::new(), 0);
        loop {
            let found = search(&docs, json!({ "query": "pcbnew.PAD", "from": from })).unwrap();
            assert_eq!(found["matches"].as_u64(), Some(listed.len() as u64), "{found}");
            let page = names(&found);
            assert!((1..=10).contains(&page.len()), "{found}");
            paged.extend(page);
            let Some(next) = found["next_from"].as_u64() else { break };
            assert_eq!(next, paged.len() as u64);
            from = next;
        }
        assert_eq!(paged, listed);
        assert!(paged.iter().any(|name| name == "pcbnew.PAD.Flip"));
        assert!(paged.iter().any(|name| name == "pcbnew.PAD.ClassOf"));
        assert_eq!(names(&search(&docs, json!({ "query": "pcbnew.PAD", "limit": 3 })).unwrap()), listed[..3]);
        let past = search(&docs, json!({ "query": "pcbnew.PAD", "from": listed.len() })).unwrap_err();
        assert!(past.contains("past the end"), "{past}");
    }

    #[test]
    fn contract_a_wrong_pcbnew_name_is_refused_with_the_near_name_and_other_words_stay_ranked() {
        let docs = crate::codemode::docs();
        for (query, cause, near) in [
            ("PAD.flip", "pcbnew class PAD has no method flip", "pcbnew.PAD.Flip"),
            ("pcbnew.PAD.Nope", "pcbnew class PAD has no method Nope", "pcbnew.PAD"),
            ("pcbnew.pad", "pcbnew has no pad", "pcbnew.PAD"),
            ("pcbnew.loadboard", "pcbnew has no loadboard", "pcbnew.LoadBoard"),
        ] {
            let refused: Value = serde_json::from_str(&search(&docs, json!({ "query": query })).unwrap_err()).unwrap();
            assert_eq!(refused["cause"], cause, "{query}: {refused}");
            assert_eq!(refused["next"][0]["args"]["query"], near, "{query}: {refused}");
        }
        for query in ["PAD", "pad.flip", "flip a pad"] {
            let ranked = search(&docs, json!({ "query": query })).map_or_else(|refused| refused, |found| found.to_string());
            assert!(!ranked.contains("pcbnew.PAD") && !ranked.contains("pcbnew has no"), "{query}: {ranked}");
        }
    }

    #[test]
    fn contract_the_compiled_pcbnew_list_matches_the_package() {
        let python = if cfg!(windows) { "python" } else { "python3" };
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/ax/pcbnew_index.py");
        let checked = Command::new(python).args(["-B", script, "--check"]).output().expect("Python starts");
        assert!(checked.status.success(), "{}", String::from_utf8_lossy(&checked.stderr));
    }

    #[test]
    fn contract_the_python_api_prints_the_signature_the_need_and_the_gap_of_a_call() {
        let load = api(Some("LoadBoard")).unwrap();
        assert!(load.starts_with("pcbnew.LoadBoard(filename, *_format)\n") && load.contains("FALCON_BINARY"), "{load}");
        let gap = api(Some("PCB_TABLE.Autosize")).unwrap();
        assert!(gap.contains("NotImplementedError: Needs the text polygons of each cell, which no board query returns."), "{gap}");
        let inherited = api(Some("PAD.Flip")).unwrap();
        assert!(inherited.starts_with("PAD.Flip(") && inherited.contains("Not for an item inside a footprint"), "{inherited}");
        assert!(api(Some("LoadBord")).is_err());
    }

    #[test]
    fn contract_the_python_api_says_what_a_call_does_also_through_a_subclass() {
        let said = |name| api(Some(name)).unwrap();
        assert!(said("PLOT_CONTROLLER.PlotLayer").contains("plot files in the output directory of the plot options"));
        assert!(said("PCB_TRACK.IsType").contains("Effects: every call raises an error."));
        let stroke = said("BOARD.GetStroke");
        assert!(stroke.contains("Effects: every call raises an error.") && stroke.contains("NotImplementedError: Only for item classes that have a stroke."), "{stroke}");
        assert!(said("PCB_TRACK.SetWidth").contains("can edit the board"));
        assert!(!said("PAD.GetNetname").contains("Effects:"));
    }
}
