use falcon_engine::sim::simulator::ngspice::Plot;
use falcon_engine::sim::simulator::raw::{Data, RawPlot, Vector};
use serde_json::{Value, json};

use super::*;

fn prepared(text: &str, signals: &[&str], analysis: Option<&str>) -> Result<String, String> {
    let args = SimArgs { cross: Vec::new(), at: Vec::new(), file: String::new(), signals: signals.iter().map(|s| s.to_string()).collect(), analysis: analysis.map(str::to_string), timeout: 10, brief: false, json: false };
    prepare(text, &args).map(|(circuit, analysis, _)| render(&circuit, &analysis))
}

#[test]
fn contract_nothing_that_runs_programs_or_reads_files_reaches_ngspice() {
    for line in [
        ".control\nshell id\n.endc",
        ".include /etc/passwd",
        ".inc x.cir",
        ".lib x.lib tt",
        ".model d d_process(1)",
        ".param r=1",
        ".options savecurrents",
        "A1 [in] out d",
        "X1 in out sub",
        "B1 out 0 v=1",
        "E1 out 0 in 0 1",
        "D1 out 0 1",
        "K1 a b 1",
        "R2 out 0 {1+1}",
        "R2 out 0 '1+1'",
        "R2 out 0 1k temp=1",
        "V2 b 0 PWL file=x",
        "V2 b 0 SIN(0 1 1k) x",
    ] {
        let text = format!("title\nV1 in 0 AC 1\nR1 in out 1k\n{line}\n.ac dec 10 1 1k\n");
        let error = prepared(&text, &["V(out)"], None).unwrap_err();
        assert!(error.starts_with("line 4:"), "{line}: {error}");
    }
    let after_end = prepared("title\nV1 in 0 AC 1\n.ac dec 10 1 1k\n.end\nR1 in 0 1\n", &["V(in)"], None).unwrap_err();
    assert!(after_end.starts_with("line 5:"), "{after_end}");
}

#[test]
fn contract_the_netlist_is_rewritten_from_typed_values_only() {
    let text = "*#shell echo title\n*#shell echo body\nV1 IN 0 DC 0\n+ AC 1 ; shell\nR1 in out 1k\nC1 out 0 100nF\n.print ac v(out)\n.ac dec 10 10 1Meg\n.end\n";
    assert_eq!(
        prepared(text, &["V(OUT)", "I(v1)"], None).unwrap(),
        "falcon netlist\nv1 in 0 dc 0e0 ac 1e0 0e0\nr1 in out 1e3\nc1 out 0 1.0000000000000001e-7\n.ac dec 10 1e1 1e6\n.end\n"
    );
}

#[test]
fn logic_spice_suffixes_keep_spice_meaning() {
    for (word, expected) in [("1M", 1e-3), ("1Meg", 1e6), ("1F", 1e-15), ("4.7kOhm", 4.7e3), ("2e3", 2e3), ("10uF", 1e-5), ("5V", 5.0), ("-3", -3.0)] {
        let read = number(word).unwrap_or_else(|| panic!("{word}"));
        assert!((read - expected).abs() <= expected.abs() * 1e-12, "{word}: {read}");
    }
    for word in ["", "k", "1kk", "1x", "1e", "inf", "nan", "1e400", "1+1"] {
        assert_eq!(number(word), None, "{word}");
    }
}

#[test]
fn contract_work_is_bounded_and_the_title_line_hides_no_element() {
    let circuit = "title\nV1 in 0 AC 1 PULSE(0 1 0 1n 1n 1u 2u)\nR1 in 0 1k\n";
    for (analysis, expected) in [(".ac dec 1000000 1 1G", "points"), (".tran 1p 1", "points"), (".tran 1u 1 0 1n", "points"), (".tran 1u 10m", "repeats"), (".dc V1 0 1 1p", "points"), (".dc V1 0 1 -0.1", "step")] {
        let error = prepared(circuit, &["V(in)"], Some(analysis)).unwrap_err();
        assert!(error.contains(expected), "{analysis}: {error}");
    }
    assert!(prepared("R1 in 0 1k\nV1 in 0 1\n.op\n", &["V(in)"], None).unwrap_err().starts_with("line 1:"));
    assert!(prepared("title\nV1 in 0 1\nR1 in 0 1k\n.ac dec 10 1 1k\n", &["V(in)"], None).unwrap_err().contains("AC value"));
}

fn low_pass(corner: f64) -> (Vec<f64>, Vec<(f64, f64)>) {
    let frequency: Vec<f64> = (0..=40).map(|i| 10f64.powf(1.0 + f64::from(i) / 10.0)).collect();
    let values = frequency.iter().map(|f| (1.0 / (1.0 + (f / corner).powi(2)), -(f / corner) / (1.0 + (f / corner).powi(2)))).collect();
    (frequency, values)
}

#[test]
fn logic_ac_peak_and_corner_come_from_the_sweep() {
    let (frequency, values) = low_pass(1500.0);
    let text = ac_summary("V(out)", "V", &frequency, &values, false);
    assert!(text.contains("at 10 Hz, first point of the sweep"), "{text}");
    let corner = text.split("interpolated: ").nth(1).and_then(|rest| rest.split(' ').next()).and_then(|word| word.parse::<f64>().ok()).unwrap_or_else(|| panic!("{text}"));
    assert!((corner - 1500.0).abs() < 15.0, "{text}");
    let flat_zero = ac_summary("V(out)", "V", &frequency, &vec![(0.0, 0.0); frequency.len()], false);
    assert_eq!(flat_zero, "V(out): 0 V at every frequency\n");
    let peaked = ac_summary("V(out)", "V", &[1.0, 2.0, 3.0], &[(0.1, 0.0), (0.0, 2.0), (0.1, 0.0)], false);
    assert!(peaked.starts_with("V(out): peak 2 V (6.0206 dBV) at 2 Hz, phase 90 deg\n"), "{peaked}");
}

#[test]
fn contract_a_solver_failure_is_never_reported_as_a_result() {
    let results = SimResults { log: "Warning: singular matrix:  check node out\n".to_string(), plots: Vec::new(), current_plot: "op1".to_string() };
    assert!(measure(&results, &Analysis::Op, &[], true, &[], &[]).unwrap_err().contains("singular matrix"));
    let empty = SimResults { log: String::new(), plots: Vec::new(), current_plot: "const".to_string() };
    assert!(measure(&empty, &Analysis::Op, &[], true, &[], &[]).unwrap_err().contains("no op result"));
}

#[test]
fn logic_brief_ac_band_edges_are_the_half_power_crossings_around_the_peak() {
    let frequency = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
    let values: Vec<(f64, f64)> = [0.1, 0.5, 1.0, 0.5, 0.1, 0.05].iter().map(|&m| (m, 0.0)).collect();
    assert_eq!(
        ac_summary("V(out)", "V", &frequency, &values, true),
        "V(out): peak 1 V at 4 Hz, half power rising 2.82843 Hz, falling 5.65685 Hz, width 2.82843 Hz\n"
    );
}

#[test]
fn logic_brief_ac_names_the_edge_the_sweep_does_not_resolve() {
    let (frequency, values) = low_pass(1500.0);
    let text = ac_summary("V(out)", "V", &frequency, &values, true);
    assert!(text.contains("V at 10 Hz, half power"), "{text}");
    assert!(text.contains("rising none, falling "), "{text}");
    assert!(text.contains("lower edge unresolved"), "{text}");
    for brief in [true, false] {
        let rising = ac_summary("V(out)", "V", &[10.0, 100.0, 1000.0], &[(0.01, 0.0), (0.1, 0.0), (0.5, 0.0)], brief);
        assert!(rising.contains("Peak at sweep edge") && rising.contains("measured peak only"), "{rising}");
    }
    let corner = text.split("falling ").nth(1).and_then(|rest| rest.split(' ').next()).and_then(|word| word.parse::<f64>().ok()).unwrap_or_else(|| panic!("{text}"));
    assert!((corner - 1500.0).abs() < 15.0, "{text}");

    let flat: Vec<(f64, f64)> = vec![(1.0, 0.0); 3];
    let text = ac_summary("V(out)", "V", &[1.0, 10.0, 100.0], &flat, true);
    assert!(text.contains("rising none, falling none"), "{text}");
    assert!(text.contains("both edges unresolved"), "{text}");
    assert_eq!(ac_summary("V(out)", "V", &[1.0, 2.0], &[(0.0, 0.0); 2], true), "V(out): 0 V at every frequency\n");
}

#[test]
fn logic_brief_ac_bounds_the_crossing_lists_and_counts_the_rest() {
    let frequency: Vec<f64> = (1..=12).map(f64::from).collect();
    let values: Vec<(f64, f64)> = (0..12).map(|i| (if i % 2 == 0 { 1.0 } else { 0.1 }, 0.0)).collect();
    let text = ac_summary("V(out)", "V", &frequency, &values, true);
    assert!(text.contains("rising ") && text.contains(" and 1 more, falling "), "{text}");
    assert!(text.contains(" and 2 more, lower edge unresolved"), "{text}");
}

#[test]
fn logic_brief_swept_reports_min_max_and_end_with_their_axis() {
    assert_eq!(swept_summary("V(out)", "V", &[0.0, 1.0, 2.0, 3.0], &[1.0, -2.0, 3.0, 0.5], "s", true), "V(out): min -2 V at 1 s; max 3 V at 2 s; end 0.5 V at 3 s\n");
}

#[test]
fn contract_brief_is_one_optional_flag() {
    let argv = |extra: &[&str]| -> Vec<String> { ["netlist", "f.cir", "--signal", "V(a)"].iter().chain(extra).map(|word| word.to_string()).collect() };
    assert!(!arguments(&argv(&[])).unwrap().unwrap().brief);
    assert!(arguments(&argv(&["--brief"])).unwrap().unwrap().brief);
    assert!(arguments(&argv(&["--brief", "--brief"])).unwrap_err().contains("--brief"));
}

#[test]
fn a_bad_sweep_and_two_misspelled_probes_report_all_corrections_before_running() {
    let mut text = String::from("divider\nVin in 0 AC 1\nRin in output 1k\nC1 output 0 100n\n.op\n.ac dec 50 1 100k\n");
    for i in 0..80 {
        text.push_str(&format!("R{i} in tap_node_{i:02} 1k\n"));
    }
    let error = prepared(&text, &["V(outpt)", "I(vi)"], None).unwrap_err();
    assert!(error.contains("--analysis") && error.contains(".ac dec 50 1 100k"), "{error}");
    assert!(error.contains("'V(outpt)'. Try V(output)") && error.contains("'I(vi)'. Try I(vin)"), "{error}");
    assert!(error.len() < 300 && !error.contains("I(rin)"), "{error}");
    assert!(prepared(&text, &["V(output)", "I(vin)"], Some(".op")).is_ok());
}

#[test]
fn contract_a_refused_device_or_model_names_the_schematic_run_and_a_refused_program_does_not() {
    for line in ["D1 out 0 D1N4148", "Q1 out in 0 npn", "X1 in out sub", ".model D1N4148 D(Is=2.52n)", ".subckt amp a b", ".param r=1"] {
        let text = format!("title\nV1 in 0 AC 1\nR1 in out 1k\n{line}\n.ac dec 10 1 1k\n");
        let error = prepared(&text, &["V(out)"], None).unwrap_err();
        assert!(error.starts_with("line 4:") && error.contains("falcon sch sim FILE.kicad_sch --signal"), "{line}: {error}");
    }
    for line in [".control", ".include /etc/hosts", ".inc x.cir", ".lib x.lib tt", ".csparam x=1"] {
        let text = format!("title\nV1 in 0 AC 1\nR1 in out 1k\n{line}\n.ac dec 10 1 1k\n");
        let error = prepared(&text, &["V(out)"], None).unwrap_err();
        assert!(error.starts_with("line 4:") && error.contains("run programs") && !error.contains("sch sim"), "{line}: {error}");
    }
    let options = prepared("title\nV1 in 0 AC 1\nR1 in out 1k\n.options savecurrents\n.ac dec 10 1 1k\n", &["V(out)"], None).unwrap_err();
    assert!(options.starts_with("line 4:") && options.contains("Remove it") && !options.contains("sch sim"), "{options}");
}

fn results(plot: &str, log: &str, vectors: Vec<(&str, Vec<f64>)>) -> SimResults {
    let vectors = vectors.into_iter().map(|(name, values)| Vector { name: name.to_string(), kind: String::new(), data: Data::Real(values) }).collect();
    SimResults { log: log.to_string(), plots: vec![Plot { name: format!("{plot}1"), raw: RawPlot { title: String::new(), plot_name: String::new(), vectors } }], current_plot: format!("{plot}1") }
}

fn transient(log: &str, out: &[f64]) -> SimResults {
    results("tran", log, vec![("time", vec![0.0, 1e-3, 2e-3]), ("v(out)", out.to_vec())])
}

fn probe(label: &str, vector: &str, unit: &'static str) -> Probe {
    Probe::Direct(Signal { label: label.to_string(), vector: vector.to_string(), reference: None, unit })
}

fn tran(stop: f64) -> Analysis {
    Analysis::Tran { step: 1e-6, stop, start: 0.0, max: None }
}

fn close(value: &Value, expected: f64) {
    let actual = value.as_f64().unwrap_or_else(|| panic!("not a number: {value}"));
    assert!((actual - expected).abs() <= 1e-9 * expected.abs(), "{actual} is not {expected}");
}

#[test]
fn logic_json_reads_sampled_extremes_readings_and_crossings_and_names_what_it_cannot_answer() {
    let entries = measure_json(&transient("", &[0.0, 3.0, 1.0]), &tran(2e-3), &[probe("V(out)", "v(out)", "V")], &[5e-4, 3e-3], &[1.5]).unwrap();
    let [entry] = &entries[..] else { panic!("{entries:?}") };
    assert_eq!((&entry["signal"], &entry["unit"], &entry["status"]), (&json!("V(out)"), &json!("V"), &json!("partial")));
    assert_eq!(entry["sweep"], json!({ "x_unit": "s", "points": 3, "first": 0.0, "last": 0.002 }));
    assert_eq!(entry["max"], json!({ "value": 3.0, "at": 0.001, "supported": true, "edge": null }));
    assert_eq!(entry["min"], json!({ "value": 0.0, "at": 0.0, "supported": false, "edge": "first" }));
    assert_eq!((&entry["first"], &entry["final"]), (&json!({ "value": 0.0, "at": 0.0 }), &json!({ "value": 1.0, "at": 0.002 })));
    assert_eq!(entry["at"][0], json!({ "x": 0.0005, "status": "ok", "value": 1.5, "source": "interpolated", "from": 0.0, "to": 0.001 }));
    assert_eq!(entry["at"][1], json!({ "x": 0.003, "status": "outside_sampled_range", "sampled_range": [0.0, 0.002] }));
    assert_eq!(entry["problems"], json!(["V(out): --at 0.003 s is outside the sampled range of 0 to 0.002 s. Extend the sweep or choose a point inside it."]));
    let crossing = &entry["crossings"][0];
    assert_eq!((&crossing["level"], &crossing["unit"], &crossing["omitted"]), (&json!(1.5), &json!("V"), &json!(0)));
    close(&crossing["rising"][0], 0.0005);
    close(&crossing["falling"][0], 0.00175);
}

#[test]
fn contract_json_marks_an_extreme_at_the_sweep_edge_as_unsupported_and_a_flat_trace_has_none() {
    let ramp = measure_json(&transient("", &[0.0, 3.0, 5.0]), &tran(2e-3), &[probe("V(out)", "v(out)", "V")], &[], &[]).unwrap();
    assert_eq!(ramp[0]["max"], json!({ "value": 5.0, "at": 0.002, "supported": false, "edge": "last" }));
    assert_eq!(ramp[0]["status"], "ok");
    let warnings = ramp[0]["warnings"].as_array().unwrap();
    assert!(warnings.len() == 2 && warnings[1].as_str().unwrap().starts_with("max is at the last sample of the sweep"), "{warnings:?}");
    let flat = measure_json(&transient("", &[2.0; 3]), &tran(2e-3), &[probe("V(out)", "v(out)", "V")], &[], &[]).unwrap();
    assert_eq!((&flat[0]["min"]["edge"], &flat[0]["max"]["supported"], &flat[0]["warnings"]), (&Value::Null, &json!(true), &json!([])));
}

#[test]
fn contract_a_failed_or_short_run_is_never_reported_as_json_numbers_and_one_bad_signal_fails_alone() {
    let singular = transient("Warning: singular matrix:  check node out\n", &[0.0, 3.0, 1.0]);
    assert!(measure_json(&singular, &tran(2e-3), &[probe("V(out)", "v(out)", "V")], &[], &[]).unwrap_err().contains("singular matrix"));
    let short = measure_json(&transient("", &[0.0, 3.0, 1.0]), &tran(5e-3), &[probe("V(out)", "v(out)", "V")], &[], &[]);
    assert!(short.unwrap_err().contains("before tstop 0.005 s"));
    let probes = [probe("V(out)", "v(out)", "V"), probe("V(gone)", "v(gone)", "V")];
    let entries = measure_json(&transient("", &[0.0, 3.0, 1.0]), &tran(2e-3), &probes, &[], &[]).unwrap();
    assert_eq!((&entries[0]["status"], &entries[1]["status"]), (&json!("ok"), &json!("failed")));
    let (text, ok) = json::reply("falcon sim netlist", json::analysis("tran", ".tran 1e-6 2e-3 0e0", "s"), entries, vec!["Ignored: .print".to_string()]);
    let reply: Value = serde_json::from_str(&text).unwrap();
    assert!(!ok);
    assert_eq!((&reply["ok"], &reply["exit_code"], &reply["notes"]), (&json!(false), &json!(2), &json!(["Ignored: .print"])));
    assert_eq!(reply["problems"], json!(["ngspice returned no usable data for v(gone)"]));
    assert_eq!(reply["analysis"], json!({ "type": "tran", "command": ".tran 1e-6 2e-3 0e0", "x_unit": "s" }));
}

#[test]
fn logic_json_operating_point_is_the_divider_value() {
    let op = results("op", "", vec![("v(out)", vec![2.5])]);
    let entries = measure_json(&op, &Analysis::Op, &[probe("V(out)", "v(out)", "V")], &[], &[]).unwrap();
    assert_eq!(entries[0], json!({ "signal": "V(out)", "unit": "V", "status": "ok", "value": 2.5, "warnings": [], "problems": [] }));
    let (text, ok) = json::reply("falcon sim netlist", json::analysis("op", ".op", ""), entries, Vec::new());
    assert!(ok && serde_json::from_str::<Value>(&text).unwrap()["exit_code"] == 0);
}

#[test]
fn logic_json_ac_peak_and_half_power_band_are_the_hand_values() {
    let frequency = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
    let values: Vec<(f64, f64)> = [0.1, 0.5, 1.0, 0.5, 0.1, 0.05].iter().map(|&m| (m, 0.0)).collect();
    let request = json::Request { axis: &frequency, axis_unit: "Hz", at: &[], levels: &[] };
    let entry = json::swept("V(out)", "V", &values, &request);
    assert_eq!(entry["peak"], json!({ "value": 1.0, "at": 4.0, "db": 0.0, "db_unit": "dBV", "phase_deg": 0.0, "supported": true, "edge": null }));
    let band = &entry["half_power"];
    close(&band["level"], std::f64::consts::FRAC_1_SQRT_2);
    close(&band["rising"][0], 2.0 * 2f64.sqrt());
    close(&band["falling"][0], 4.0 * 2f64.sqrt());
    close(&band["width"], 2.0 * 2f64.sqrt());
    assert_eq!((&band["lower_edge"], &band["upper_edge"], &band["omitted"], &entry["warnings"]), (&json!("resolved"), &json!("resolved"), &json!(0), &json!([])));
    let gain = json::swept("V(out)/V(in)", "V/V", &values, &request);
    assert_eq!(gain["peak"]["db_unit"], "dB");
}

#[test]
fn contract_json_ac_names_an_unresolved_band_a_peak_at_the_edge_and_never_extrapolates() {
    let frequency = [10.0, 100.0, 1000.0];
    let values: Vec<(f64, f64)> = [0.01, 0.1, 0.5].iter().map(|&m| (m, 0.0)).collect();
    let request = json::Request { axis: &frequency, axis_unit: "Hz", at: &[300.0, 5.0], levels: &[] };
    let entry = json::swept("V(out)", "V", &values, &request);
    assert_eq!((&entry["peak"]["edge"], &entry["peak"]["supported"]), (&json!("last"), &json!(false)));
    let band = &entry["half_power"];
    assert_eq!((&band["lower_edge"], &band["upper_edge"], &band["width"], &band["falling"]), (&json!("resolved"), &json!("unresolved"), &Value::Null, &json!([])));
    assert_eq!(entry["warnings"].as_array().unwrap().len(), 2);
    let expected = 0.1 + 0.4 * 200.0 / 900.0;
    close(&entry["at"][0]["value"], expected);
    close(&entry["at"][0]["db"], 20.0 * expected.log10());
    assert_eq!((&entry["at"][0]["source"], &entry["at"][0]["from"], &entry["at"][0]["to"]), (&json!("interpolated"), &json!(100.0), &json!(1000.0)));
    assert_eq!(entry["at"][1], json!({ "x": 5.0, "status": "outside_sampled_range", "sampled_range": [10.0, 1000.0] }));
    assert_eq!((&entry["status"], entry["at"][1].get("value")), (&json!("partial"), None));
    let silent = json::swept("V(out)", "V", &vec![(0.0, 0.0); 3], &request);
    assert!(silent["zero_at_every_frequency"] == true && silent.get("half_power").is_none(), "{silent}");
}

#[test]
fn contract_json_is_one_optional_flag_and_its_errors_are_json_while_text_errors_stay_text() {
    let argv = |extra: &[&str]| -> Vec<String> { ["netlist", "f.cir"].iter().chain(extra).map(|word| word.to_string()).collect() };
    assert!(!arguments(&argv(&["--signal", "V(a)"])).unwrap().unwrap().json);
    assert!(arguments(&argv(&["--signal", "V(a)", "--json"])).unwrap().unwrap().json);
    assert!(arguments(&argv(&["--json", "--json"])).unwrap_err().contains("--json"));
    let refused = run(&argv(&["--json"]));
    let reply: Value = serde_json::from_str(&refused.stdout).unwrap();
    assert_eq!((refused.code, refused.stderr.as_str(), &reply["ok"], &reply["exit_code"], &reply["signals"]), (ERR_ARGS, "", &json!(false), &json!(1), &json!([])));
    assert!(reply["problems"][0].as_str().unwrap().starts_with("give --signal 1 to 8 times"), "{reply}");
    let text = run(&argv(&[]));
    assert!(text.code == ERR_ARGS && text.stdout.is_empty() && text.stderr.contains("give --signal 1 to 8 times") && text.stderr.contains("Usage: falcon sim netlist"), "{text:?}");
}
