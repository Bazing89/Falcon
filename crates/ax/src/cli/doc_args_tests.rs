use std::collections::BTreeSet;

use falcon_engine::ax::{Doc, DocArg};
use serde_json::Value;

use crate::cli::{argparse, execute, shell_docs, tree};

fn doc<'d>(docs: &'d [Doc], name: &str) -> &'d Doc {
    docs.iter().find(|doc| doc.name == name).unwrap_or_else(|| panic!("no shell doc {name}"))
}

fn arg<'d>(doc: &'d Doc, name: &str) -> &'d DocArg {
    doc.args.iter().find(|arg| arg.name == name).unwrap_or_else(|| panic!("{} lists no {name}: {:?}", doc.name, doc.args))
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(|word| word.trim_matches('\'').to_string()).collect()
}

fn examples(docs: &[Doc]) -> Vec<String> {
    docs.iter()
        .flat_map(|doc| &doc.args)
        .flat_map(|arg| arg.about.split('`').skip(1).step_by(2))
        .filter(|text| text.starts_with("falcon ") && !text.ends_with("--help"))
        .map(str::to_string)
        .collect()
}

#[test]
fn contract_shell_search_offers_no_removed_hpgl_command() {
    let docs = shell_docs();
    let offered: Vec<&str> = falcon_engine::ax::search(&docs, "hpgl", 20, 0).1.iter().map(|doc| doc.name.as_str()).filter(|name| name.ends_with(" hpgl")).collect();
    assert_eq!(offered, Vec::<&str>::new());
    assert!(docs.iter().all(|doc| !doc.name.ends_with(" hpgl")));
}

#[test]
fn contract_shell_docs_carry_flags_and_only_real_defaults() {
    let docs = shell_docs();
    let step = doc(&docs, "falcon pcb export step");
    assert_eq!(arg(step, "input").need, "required");
    assert_eq!(arg(step, "-f|--force").kind, "flag");
    let output = arg(step, "-o|--output");
    assert!(output.need == "optional" && !output.about.contains("Default") && output.about.contains("OUTPUT_FILE"), "{output:?}");
    let units = arg(doc(&docs, "falcon pcb export drill"), "-u|--excellon-units");
    assert!(units.need == "has default" && units.about.ends_with(" Default mm."), "{units:?}");
    assert!(arg(doc(&docs, "falcon sim netlist"), "--timeout").about.ends_with(" Default 10."));
    assert_eq!(arg(doc(&docs, "falcon sim netlist"), "--signal").need, "required");
    let gencad = doc(&docs, "falcon pcb export gencad");
    assert_eq!(arg(gencad, "--unique-pins").kind, "flag");
    assert!(docs.iter().flat_map(|doc| &doc.args).all(|arg| arg.name != "-h|--help" && !arg.name.starts_with('|') && arg.name != "--plot-sequence"));
}

#[test]
fn contract_the_hand_listed_falcon_flags_match_the_help_of_their_command() {
    let docs = shell_docs();
    for command in ["sim netlist", "sch sim", "fab check"] {
        let mut argv = words(&format!("kicad-cli {command}"));
        argv.push("--help".to_string());
        let help = execute(&argv).stdout;
        let in_help: BTreeSet<&str> = help
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .filter(|word| word.starts_with("--") && word.len() > 2 && *word != "--help")
            .collect();
        let doc = doc(&docs, &format!("falcon {command}"));
        let listed: BTreeSet<&str> = doc.args.iter().flat_map(|arg| arg.name.split('|')).filter(|name| name.starts_with("--")).collect();
        assert_eq!(listed, in_help, "{command}: {help}");
        for arg in doc.args.iter().filter(|arg| arg.need == "has default") {
            let default = arg.about.rsplit_once(" Default ").expect("a default").1.trim_end_matches('.');
            assert!(help.contains(&format!("[default: {default}]")), "{command} {}: {default} is not in {help}", arg.name);
        }
    }
}

#[test]
fn contract_every_example_in_the_shell_docs_is_accepted() {
    let found = examples(&shell_docs());
    assert_eq!(found.len(), 9, "{found:?}");
    for example in found {
        let mut argv = words(&example);
        if argv[1] == "sim" {
            argv[0] = "kicad-cli".to_string();
            argv[3] = "no-such-file.cir".to_string();
            let outcome = execute(&argv);
            assert_eq!(outcome.code, crate::cli::common::ERR_INVALID_INPUT_FILE, "{example}: {}", outcome.stderr);
        } else if argv[1..3] == ["sch", "sim"] {
            assert_parses(&argv, &example);
        } else {
            argv[0] = "kicad-cli".to_string();
            let commands = tree();
            let parsed = argparse::parse(&commands, &argv);
            assert!(parsed.is_ok(), "{example}: {:?}", parsed.err());
        }
    }
}

fn assert_parses(argv: &[String], line: &str) {
    let mut argv: Vec<String> = argv
        .iter()
        .map(|word| if word == "." || word.ends_with(".kicad_sch") || word.ends_with(".cir") { "no-such-file".to_string() } else { word.clone() })
        .collect();
    argv[0] = "kicad-cli".to_string();
    let outcome = execute(&argv);
    assert_ne!(outcome.code, crate::cli::common::ERR_ARGS, "{line}: {}", outcome.stderr);
}

fn shell_command(text: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let word = words.last_mut().expect("a word");
        match c {
            '\'' => quoted = !quoted,
            ';' if !quoted => break,
            '.' if !quoted && !word.is_empty() && chars.peek().is_none_or(|next| *next == ' ') => break,
            ' ' if !quoted => words.push(String::new()),
            c => word.push(c),
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

#[test]
fn contract_every_shell_command_in_a_search_recipe_is_accepted() {
    let recipes = include_str!("../../../engine/src/ax/recipes.tsv");
    let found: Vec<Vec<String>> = recipes.lines().flat_map(|row| row.match_indices("falcon ").map(move |(at, _)| shell_command(&row[at..]))).collect();
    for name in ["sch sim", "sim netlist", "fab check"] {
        assert!(found.iter().any(|argv| argv[1..3].join(" ") == name), "no recipe shows falcon {name}: {found:?}");
    }
    for argv in found {
        assert_parses(&argv, &argv.join(" "));
    }
}

#[test]
fn contract_the_report_keys_named_in_the_check_examples_are_in_the_reports() {
    let dir = std::env::temp_dir().join(format!("falcon-doc-args-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("board.kicad_pcb"),
        "(kicad_pcb (version 20241229) (generator \"pcbnew\") (generator_version \"9.0\") (general (thickness 1.6)) (paper \"A4\") \
         (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user)))\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("top.kicad_sch"),
        "(kicad_sch (version 20250114) (generator \"eeschema\") (uuid \"11111111-1111-4111-8111-111111111111\") (paper \"A4\") (lib_symbols))\n",
    )
    .unwrap();
    let report = |command: &str, output: &str| -> Value {
        let found = examples(&shell_docs()).into_iter().find(|example| example.starts_with(command)).expect("an example");
        let argv: Vec<String> = words(&found)
            .into_iter()
            .map(|word| match word.as_str() {
                "falcon" => "kicad-cli".to_string(),
                "board.kicad_pcb" | "top.kicad_sch" | "drc.json" | "erc.json" => dir.join(&word).to_string_lossy().into_owned(),
                _ => word,
            })
            .collect();
        let outcome = execute(&argv);
        assert!(outcome.code == 0 || outcome.code == crate::cli::common::ERR_RC_VIOLATIONS, "{found}: {} {}", outcome.code, outcome.stderr);
        serde_json::from_str(&std::fs::read_to_string(dir.join(output)).unwrap()).unwrap()
    };
    let drc = report("falcon pcb drc", "drc.json");
    for key in ["violations", "unconnected_items", "schematic_parity"] {
        assert!(drc[key].is_array(), "{key}: {drc}");
    }
    let erc = report("falcon sch erc", "erc.json");
    assert!(erc["sheets"][0]["violations"].is_array(), "{erc}");
    std::fs::remove_dir_all(dir).unwrap();
}
