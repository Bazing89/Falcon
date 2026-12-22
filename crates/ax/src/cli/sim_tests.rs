use falcon_engine::sim::simulator::ngspice::{Plot, SimResults};
use falcon_engine::sim::simulator::raw::{Data, RawPlot, Vector};
use serde_json::json;

use super::*;

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn refused(words: &[&str]) -> String {
    parse(&argv(words)).unwrap_err()
}

fn transient(log: &str, out: &[f64]) -> Simulation {
    let vector = |name: &str, values: &[f64]| Vector { name: name.to_string(), kind: String::new(), data: Data::Real(values.to_vec()) };
    let raw = RawPlot { title: String::new(), plot_name: String::new(), vectors: vec![vector("time", &[0.0, 1e-3, 2e-3]), vector("/out", out)] };
    Simulation {
        command: ".tran 1u 2m".to_string(),
        sim_type: SimType::Tran,
        options: OPTION_DEFAULT_FLAGS,
        netlist: String::new(),
        signals: argv(&["V(/out)", "V(/in)", "I(R1)"]),
        results: SimResults { log: log.to_string(), plots: vec![Plot { name: "tran1".to_string(), raw }], current_plot: "tran1".to_string() },
        integrated_noise: Vec::new(),
        measurements: Vec::new(),
        tuner_messages: Vec::new(),
    }
}

fn schematic(directives: &[&str]) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("falcon-sim-embedded-{}-{number}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let texts: String = directives
        .iter()
        .enumerate()
        .map(|(index, text)| {
            format!("(text \"{text}\" (exclude_from_sim no) (at {} 10 0) (effects (font (size 1.27 1.27))) (uuid \"2222222{index}-2222-4222-8222-222222222222\"))\n", 10 + 20 * index)
        })
        .collect();
    let path = dir.join("top.kicad_sch");
    let header = "(kicad_sch (version 20250114) (generator \"eeschema\") (uuid \"11111111-1111-4111-8111-111111111111\") (paper \"A4\") (lib_symbols)";
    std::fs::write(&path, format!("{header}\n{texts})\n")).unwrap();
    path
}

fn resolved(directives: &[&str], words: &[&str]) -> Result<Resolved, String> {
    let path = schematic(directives);
    let mut words = argv(words);
    words.push(path.to_string_lossy().into_owned());
    let args = parse(&words)?.expect("arguments");
    let result = with_netlist(&path, |netlist| resolve(netlist, &args));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
    result
}

fn brief(signal: &str) -> Readout {
    readout(".tran 1u 2m", &argv(&[signal]), &[], &[], true).unwrap()
}

#[test]
fn a_tuned_value_that_is_no_number_no_longer_tunes_to_zero() {
    for words in [["--tune", "R1=abc"], ["--tune", "R1=4k7"], ["--multi-run", "R1=1k:x:3"]] {
        let error = refused(&[words[0], words[1], "a.kicad_sch"]);
        assert!(error.starts_with(words[0]) && error.contains("not a SPICE number"), "{words:?}: {error}");
    }
    let args = parse(&argv(&["--tune", "R1=4.7k", "a.kicad_sch"])).unwrap().unwrap();
    assert_eq!(args.tuners, [("R1".to_string(), 4700.0)]);
}

#[test]
fn contract_a_summary_the_run_cannot_answer_is_refused_before_it_starts() {
    for (words, expected) in [
        (&["--brief", "--command", ".tran 1u 1m"][..], "need --signal"),
        (&["--brief"], "need --signal"),
        (&["--at", "1k"], "need --signal"),
        (&["--brief", "--command", ".noise v(out) V1 dec 10 1 1k", "--signal", "onoise_spectrum"], "Run other analyses without them"),
        (&["--brief", "--command", ".ac dec 10 1 1k", "--signal", "V(/out) (phase)"], "read magnitudes"),
        (&["--brief", "--command", ".ac dec 10 1 1k", "--signal", "P(R1)"], "no AC summary"),
        (&["--command", ".op", "--signal", "V(/out)", "--at", "1m"], "--at needs a sweep"),
        (&["--command", ".tran 1u 1m", "--signal", "V(/out)", "--cross", "1Hz"], "needs a number in V"),
    ] {
        let mut words = words.to_vec();
        words.push("a.kicad_sch");
        let error = refused(&words);
        assert!(error.contains(expected), "{words:?}: {error}");
    }
    let many: Vec<String> = (0..9).map(|i| format!("V(/n{i})")).collect();
    assert!(readout(".tran 1u 1m", &many, &[], &[], true).unwrap_err().contains("at most 8"));
}

#[test]
fn logic_a_transient_summary_reads_extremes_readings_and_crossings_from_the_run() {
    let simulation = transient("", &[0.0, 3.0, 1.0]);
    assert_eq!(
        measured(&simulation, &brief("V(/out)")).unwrap(),
        "Transient Analysis: 3 points from 0 to 0.002 s\nV(/out): min 0 V at 0 s; max 3 V at 0.001 s; end 1 V at 0.002 s\n"
    );
    let asked = readout(".tran 1u 2m", &argv(&["V(/out)"]), &argv(&["500u"]), &argv(&["1.5V"]), false).unwrap();
    let text = measured(&simulation, &asked).unwrap();
    assert!(text.contains("V(/out) at threshold 1.5 V: rising 0.0005 s, falling 0.00175 s\n"), "{text}");
    assert!(text.contains("V(/out) at 0.0005 s: 1.5 V (interpolated from 0 to 0.001 s)\n"), "{text}");
}

#[test]
fn contract_a_failed_or_short_run_is_never_summarized() {
    let singular = transient("Warning: singular matrix:  check node out\n", &[0.0, 3.0, 1.0]);
    assert!(measured(&singular, &brief("V(/out)")).unwrap_err().contains("singular matrix"));
    let mut short = transient("", &[0.0, 3.0, 1.0]);
    short.command = ".tran 1u 5m".to_string();
    assert!(measured(&short, &brief("V(/out)")).unwrap_err().contains("before tstop 0.005 s"));
}

#[test]
fn logic_a_signal_without_data_names_the_nearest_ones() {
    let error = measured(&transient("", &[0.0, 3.0, 1.0]), &brief("V(/outt)")).unwrap_err();
    assert!(error.starts_with("'V(/outt)' has no data in this run. Try V(/out), "), "{error}");
}

#[test]
fn contract_a_fourier_request_no_run_can_answer_is_refused_before_it_starts() {
    for (words, expected) in [
        (&["--command", ".ac dec 10 1 1k", "--fourier", "V(/out)", "1k"][..], "needs a .tran --command"),
        (&["--command", ".tran 1u 2m", "--fourier", "V(/out)", "abc"], "not a positive frequency"),
        (&["--fourier", "V(/out)", "0"], "not a positive frequency"),
    ] {
        let mut words = words.to_vec();
        words.push("a.kicad_sch");
        let error = refused(&words);
        assert!(error.contains(expected), "{words:?}: {error}");
    }
}

#[test]
fn contract_a_missing_fourier_table_or_a_failed_run_is_an_error_without_brief() {
    let table = "Fourier analysis for v(/out):\n  No. Harmonics: 2, THD: 5 %, Gridsize: 200\n0 0 0.5 0 0 0\n1 1000 2.0 -45 1 0\n";
    let asked = |signal: &str| [(signal.to_string(), "1k".to_string())];
    let ran = transient(table, &[0.0, 3.0, 1.0]);
    assert_eq!(solved(&ran, &asked("V(/out)")), Ok(()));
    let absent = solved(&ran, &asked("V(/outt)")).unwrap_err();
    assert!(absent.starts_with("no Fourier result for V(/outt) at 1k: ngspice returned no table for it. Try V(/out), "), "{absent}");
    let failed = transient("Warning: singular matrix:  check node out\n", &[0.0, 3.0, 1.0]);
    assert!(solved(&failed, &[]).unwrap_err().contains("singular matrix"));
}

#[test]
fn contract_a_signal_needs_no_command_and_its_readout_waits_for_the_schematic_analysis() {
    let args = parse(&argv(&["--signal", "V(/lowpass)", "--brief", "--at", "1k", "a.kicad_sch"])).unwrap().unwrap();
    assert!(args.command.is_empty() && args.readout.is_none(), "{args:?}");
    let wanted = args.wanted.expect("the readout options wait for the analysis");
    assert!(wanted.brief && wanted.at == ["1k"], "{wanted:?}");
    let explicit = parse(&argv(&["--command", ".ac dec 10 1 1Meg", "--signal", "V(/lowpass)", "--brief", "a.kicad_sch"])).unwrap().unwrap();
    assert_eq!(explicit.readout.expect("an explicit command builds the readout at once").sim_type, SimType::Ac);
}

#[test]
fn contract_a_workbook_or_an_empty_command_is_never_silently_ignored() {
    for words in [
        &["--workbook", "w.wbk", "--signal", "V(/out)"][..],
        &["--workbook", "w.wbk", "--command", ".op"],
        &["--workbook", "w.wbk", "--signal", "V(/out)", "--brief"],
    ] {
        let mut words = words.to_vec();
        words.push("a.kicad_sch");
        assert!(refused(&words).contains("cannot be combined with --command, --signal"), "{words:?}");
    }
    assert!(parse(&argv(&["--workbook", "w.wbk", "--tune", "R1=4.7k", "a.kicad_sch"])).unwrap().is_some());
    for command in ["", "   "] {
        let error = refused(&["--command", command, "--signal", "V(/out)", "a.kicad_sch"]);
        assert!(error.starts_with("--command:") && error.contains("it is empty"), "{command:?}: {error}");
    }
}

#[test]
fn contract_the_one_embedded_analysis_is_found_and_the_explicit_command_wins() {
    let embedded = resolved(&[".ac dec 10 1 1Meg"], &["--signal", "V(/lowpass)", "--brief"]).unwrap();
    assert_eq!(embedded.command, ".ac dec 10 1 1Meg");
    assert_eq!(embedded.note.as_deref(), Some("Simulation command from the schematic: .ac dec 10 1 1Meg"));
    assert_eq!(embedded.readout.expect("a summary waits for the analysis").sim_type, SimType::Ac);
    let beside = resolved(&[".model D1N4148 D(Is=2.52n)", ".tran 1u 1m\\n.meas tran peak max v(out)"], &["--signal", "V(/out)"]).unwrap();
    assert!(beside.command.starts_with(".tran 1u 1m") && beside.readout.is_none(), "{beside:?}");
    let chosen = resolved(&[".ac dec 10 1 1Meg", ".tran 1u 1m"], &["--command", ".op", "--signal", "V(/out)", "--brief"]).unwrap();
    assert_eq!((chosen.command.as_str(), chosen.note), (".op", None));
}

#[test]
fn contract_no_embedded_analysis_or_several_ask_for_an_explicit_command_with_its_syntax() {
    let absent = resolved(&[".model D1N4148 D(Is=2.52n)"], &["--signal", "V(/out)"]).unwrap_err();
    assert!(absent.contains("no simulation directive") && absent.contains("--command '.tran 1u 10m'"), "{absent}");
    let several = resolved(&[".ac dec 10 1 1Meg", ".tran 1u 1m"], &["--signal", "V(/out)", "--brief"]).unwrap_err();
    assert!(several.contains("2 simulation directives") && several.contains("'.ac dec 10 1 1Meg'") && several.contains("'.tran 1u 1m'"), "{several}");
    assert!(several.contains("Choose one, such as --command '."), "{several}");
}

#[test]
fn contract_a_measurement_option_is_checked_against_the_analysis_that_will_run() {
    let cross = resolved(&[".op"], &["--signal", "V(/out)", "--cross", "1V"]).unwrap_err();
    assert!(cross.contains("--cross needs a sweep") && cross.contains("the schematic's '.op'"), "{cross}");
    let fourier = resolved(&[".ac dec 10 1 1Meg"], &["--signal", "V(/out)", "--fourier", "V(/out)", "1k"]).unwrap_err();
    assert!(fourier.contains("--fourier needs a .tran analysis") && fourier.contains("the schematic's '.ac dec 10 1 1Meg'"), "{fourier}");
    let at = resolved(&[".ac dec 10 1 1Meg"], &["--signal", "V(/out)", "--at", "1k"]).unwrap();
    assert_eq!(at.readout.expect("readout").at, [1000.0]);
}

#[test]
fn contract_json_needs_a_signal_and_refuses_what_it_cannot_carry() {
    for (words, expected) in [
        (&["--json"][..], "need --signal"),
        (&["--json", "--workbook", "w.wbk", "--signal", "V(/out)"], "cannot be combined"),
        (&["--json", "--signal", "V(/out)", "--fourier", "V(/out)", "1k"], "--json cannot be combined with --fourier"),
        (&["--json", "--command", ".noise v(out) V1 dec 10 1 1k", "--signal", "onoise_spectrum"], "Run other analyses without them"),
    ] {
        let mut words = words.to_vec();
        words.push("a.kicad_sch");
        let error = refused(&words);
        assert!(error.contains(expected), "{words:?}: {error}");
    }
    let args = parse(&argv(&["--json", "--signal", "V(/out)", "a.kicad_sch"])).unwrap().unwrap();
    assert!(args.json && args.wanted.as_ref().is_some_and(|wanted| !wanted.brief), "{args:?}");
}

#[test]
fn contract_json_errors_are_json_and_text_errors_stay_text() {
    let refused = run(&argv(&["--json", "a.kicad_sch"]));
    let reply: serde_json::Value = serde_json::from_str(&refused.stdout).unwrap();
    assert_eq!((refused.code, refused.stderr.as_str(), &reply["ok"], &reply["exit_code"], &reply["signals"]), (ERR_ARGS, "", &json!(false), &json!(1), &json!([])));
    assert!(reply["problems"][0].as_str().unwrap().contains("need --signal"), "{reply}");
    let text = run(&argv(&["--brief", "a.kicad_sch"]));
    assert!(text.code == ERR_ARGS && text.stdout.is_empty() && text.stderr.contains("need --signal") && text.stderr.contains("Usage: falcon sch sim"), "{text:?}");
}

#[test]
fn logic_json_reads_extremes_readings_and_crossings_of_a_run_and_one_missing_signal_fails_alone() {
    let simulation = transient("", &[0.0, 3.0, 1.0]);
    let asked = readout(".tran 1u 2m", &argv(&["V(/out)", "V(/outt)"]), &argv(&["0.5m", "3m"]), &argv(&["1.5V"]), false).unwrap();
    let entries = measured_json(&simulation, &asked).unwrap();
    let [found, missing] = &entries[..] else { panic!("{entries:?}") };
    assert_eq!((&found["signal"], &found["status"], &missing["status"]), (&json!("V(/out)"), &json!("partial"), &json!("failed")));
    assert_eq!(found["max"], json!({ "value": 3.0, "at": 0.001, "supported": true, "edge": null }));
    assert_eq!(found["min"]["edge"], "first");
    assert_eq!(found["at"][0], json!({ "x": 0.0005, "status": "ok", "value": 1.5, "source": "interpolated", "from": 0.0, "to": 0.001 }));
    assert_eq!(found["at"][1]["status"], "outside_sampled_range");
    assert_eq!(found["crossings"][0]["rising"], json!([0.0005]));
    assert!(missing["problems"][0].as_str().unwrap().starts_with("'V(/outt)' has no data in this run. Try V(/out), "), "{missing}");
}

#[test]
fn contract_a_failed_or_short_run_has_no_json_numbers() {
    let singular = transient("Warning: singular matrix:  check node out\n", &[0.0, 3.0, 1.0]);
    assert!(measured_json(&singular, &brief("V(/out)")).unwrap_err().contains("singular matrix"));
    let mut short = transient("", &[0.0, 3.0, 1.0]);
    short.command = ".tran 1u 5m".to_string();
    assert!(measured_json(&short, &brief("V(/out)")).unwrap_err().contains("before tstop 0.005 s"));
}

#[test]
fn contract_json_multi_run_labels_each_signal_with_its_run_and_keeps_the_schematic_note() {
    let multi = MultiRun {
        steps: vec![vec![("R1".to_string(), 1000.0)], vec![("R1".to_string(), 2000.0)]],
        runs: vec![transient("", &[0.0, 3.0, 1.0]), transient("", &[0.0, 1.0, 2.0])],
    };
    let note = "Simulation command from the schematic: .tran 1u 2m".to_string();
    let (text, ok) = summary_json(&multi, &brief("V(/out)"), ".tran 1u 2m", vec![note.clone()]).unwrap();
    let reply: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(ok && reply["ok"] == true && reply["exit_code"] == 0, "{reply}");
    assert_eq!(reply["analysis"], json!({ "type": "tran", "command": ".tran 1u 2m", "x_unit": "s" }));
    assert_eq!(reply["notes"], json!([note]));
    assert_eq!((&reply["signals"][0]["run"], &reply["signals"][1]["run"]), (&json!({ "R1": 1000.0 }), &json!({ "R1": 2000.0 })));
    assert_eq!(reply["signals"][1]["max"], json!({ "value": 2.0, "at": 0.002, "supported": false, "edge": "last" }));
    assert_eq!(reply["signals"].as_array().unwrap().len(), 2);
}
