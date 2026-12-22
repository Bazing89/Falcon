use std::path::PathBuf;
use std::process::{Command, Output};

const RLC: &str = "series RLC\nVin in 0 AC 1\nL1 in a 10m\nC1 a out 1u\nR1 out 0 10\n.ac dec 200 100 10k\n.print ac v(out)\n.end\n";

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("falcon-sim-netlist-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("rlc.cir"), RLC).unwrap();
    folder
}

fn sim(folder: &PathBuf, library: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_falcon"));
    command.args(["sim", "netlist", "rlc.cir", "--signal", "V(out)"]).current_dir(folder).env_remove("FALCON_LEVEL");
    if let Some(library) = library {
        command.env("KELVIN_NGSPICE", library);
    }
    command.output().expect("falcon starts")
}

#[test]
#[ignore = "release: needs the ngspice shared library"]
fn a_divider_retains_measured_json_readings_and_refuses_extrapolation() {
    let folder = folder("divider");
    let data = "DC divider\nV1 in 0 DC 0\nR1 in out 1k\nR2 out 0 1k\n.dc V1 0 5 1\n.end\n";
    std::fs::write(folder.join("divider.cir"), data).unwrap();
    for (extra, code) in [(vec![], 0), (vec!["--at", "7V"], 2)] {
        let output = Command::new(env!("CARGO_BIN_EXE_falcon"))
            .current_dir(&folder)
            .env_remove("FALCON_LEVEL")
            .args(["sim", "netlist", "divider.cir", "--json", "--signal", "V(out)", "--at", "2.5V", "--cross", "1V"])
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        let reply: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(reply["ok"], code == 0);
        assert_eq!(reply["exit_code"], code);
        let signal = &reply["signals"][0];
        assert_eq!(signal["at"][0]["source"], "interpolated");
        assert!((signal["at"][0]["value"].as_f64().unwrap() - 1.25).abs() < 1e-9);
        assert!((signal["crossings"][0]["rising"][0].as_f64().unwrap() - 2.0).abs() < 1e-9);
        if code != 0 {
            assert_eq!(signal["at"][1]["status"], "outside_sampled_range");
            assert!(signal["at"][1].get("value").is_none());
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn contract_a_missing_simulator_is_an_error_and_gives_no_number() {
    let folder = folder("missing");
    let output = sim(&folder, Some("no-such-ngspice.dll"));
    std::fs::remove_dir_all(&folder).unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(error.contains("Simulator unavailable") && error.contains("nothing was estimated"), "{error}");
}

#[test]
#[ignore = "release: needs the ngspice shared library"]
fn contract_a_spiceinit_beside_the_netlist_is_refused_and_a_clean_folder_gives_the_resonance() {
    let folder = folder("real");
    let clean = sim(&folder, None);
    std::fs::write(folder.join(".spiceinit"), "echo falcon_marker\n").unwrap();
    let planted = sim(&folder, None);
    std::fs::remove_dir_all(&folder).unwrap();
    let (text, error) = (String::from_utf8_lossy(&clean.stdout), String::from_utf8_lossy(&clean.stderr));
    assert!(clean.status.success(), "{error}");
    let peak: f64 = text.split("dBV) at ").nth(1).and_then(|rest| rest.split(' ').next()).and_then(|word| word.parse().ok()).unwrap_or_else(|| panic!("{text}"));
    let resonance = 1.0 / (2.0 * std::f64::consts::PI * (10e-3_f64 * 1e-6).sqrt());
    assert!((peak - resonance).abs() < 0.01 * resonance, "{text}");
    let printed = format!("{}{}", String::from_utf8_lossy(&planted.stdout), String::from_utf8_lossy(&planted.stderr));
    assert!(!planted.status.success() && planted.stdout.is_empty(), "{printed}");
    assert!(printed.contains("would run '.spiceinit'") && !printed.contains("falcon_marker"), "{printed}");
}

#[test]
#[ignore = "release: needs the ngspice shared library"]
fn differential_probes_subtract_complex_samples_before_measuring_magnitude() {
    let dir = folder("differential");
    std::fs::write(dir.join("pair.cir"), "pair\nV1 a 0 DC 4 AC 1 90\nV2 b 0 DC 1 AC 1 0\nR1 a b 1k\n.ac dec 10 1 10\n.end\n").unwrap();
    let measure = |extra: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_falcon"))
            .args(["sim", "netlist", "pair.cir", "--signal", "V(A, b)", "--signal", "V(b,a)"])
            .args(extra)
            .current_dir(&dir)
            .env_remove("FALCON_LEVEL")
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap()
    };
    let ac = measure(&[]);
    let dc = measure(&["--analysis", ".op"]);
    std::fs::remove_dir_all(dir).unwrap();
    assert!(ac.contains("V(a,b): peak 1.41421 V") && ac.contains("phase 135 deg") && ac.contains("phase -45 deg"), "{ac}");
    assert_eq!(dc.lines().collect::<Vec<_>>(), ["DC operating point", "V(a,b): 3 V", "V(b,a): -3 V"]);
}

#[test]
#[ignore = "release: needs the ngspice shared library"]
fn ac_gain_uses_complex_input_and_refuses_zero_reference_without_partial_output() {
    let dir = folder("gain");
    std::fs::write(dir.join("gain.cir"), "gain\nV1 a 0 AC 2 90\nV2 b 0 AC 1\nR1 a b 1k\n.ac dec 10 10 1k\n.end\n").unwrap();
    let run = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_falcon"))
        .args(["sim", "netlist", "gain.cir", "--signal", "V(b) / V(A)"])
        .args(args).current_dir(&dir).env_remove("FALCON_LEVEL").output().unwrap();
    let full = run(&["--signal", "V(a,b)/V(a)"]);
    let brief = run(&["--brief"]);
    let zero = run(&["--signal", "V(a)/V(b,b)"]);
    let dc = run(&["--analysis", ".op"]);
    std::fs::remove_dir_all(dir).unwrap();
    for measured in [&full, &brief] {
        let text = String::from_utf8_lossy(&measured.stdout);
        assert!(measured.status.success(), "{}", String::from_utf8_lossy(&measured.stderr));
        assert!(text.contains("V(b)/V(a): peak 0.5 V/V (-6.0206 dB)") && text.contains("phase -90 deg"), "{text}");
    }
    let both = String::from_utf8_lossy(&full.stdout);
    assert!(both.contains("V(a,b)/V(a): peak 1.11803 V/V") && both.contains("phase 26.5651 deg"), "{both}");
    assert!(!zero.status.success() && zero.stdout.is_empty() && String::from_utf8_lossy(&zero.stderr).contains("V(b,b) is zero at 10 Hz"));
    assert_eq!(dc.status.code(), Some(3));
    assert!(dc.stdout.is_empty() && String::from_utf8_lossy(&dc.stderr).contains("needs an AC sweep"));
}

#[test]
#[ignore = "release: needs the ngspice shared library"]
fn requested_ac_samples_report_gain_and_phase_and_label_complex_interpolation() {
    let dir = folder("at-ac");
    std::fs::write(dir.join("low.cir"), "low pass\nVin in 0 AC 2\nR1 in out 1k\nC1 out 0 159.154943n\n.ac lin 3 1k 3k\n.end\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_falcon"))
        .args(["sim", "netlist", "low.cir", "--signal", "V(out)/V(in)", "--at", "1kHz", "--at", "1500", "--signal", "V(out,out)"])
        .current_dir(&dir).env_remove("FALCON_LEVEL").output().unwrap();
    let both = Command::new(env!("CARGO_BIN_EXE_falcon"))
        .args(["sim", "netlist", "low.cir", "--signal", "V(out)/V(in)", "--signal", "V(out,out)", "--brief", "--at", "1kHz", "--cross", "0.70710678"])
        .current_dir(&dir).env_remove("FALCON_LEVEL").output().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.lines().skip(1).collect::<Vec<_>>(), [
        "V(out)/V(in) at 1000 Hz: 0.707107 V/V (-3.0103 dB), phase -45 deg (sample)",
        "V(out)/V(in) at 1500 Hz: 0.570088 V/V (-4.88117 dB), phase -52.125 deg (interpolated from 1000 to 2000 Hz)",
        "V(out,out) at 1000 Hz: 0 V (sample)",
        "V(out,out) at 1500 Hz: 0 V (interpolated from 1000 to 2000 Hz)",
    ]);
    let combined = String::from_utf8(both.stdout).unwrap();
    assert!(both.status.success() && combined.contains("peak 0.707107 V/V") && combined.contains("0 V at every frequency"), "{combined}");
    assert!(combined.contains("0.707107 V/V: rising none, falling 1000 Hz"), "{combined}");
    assert!(combined.contains("0.707107 V: rising none, falling none"), "{combined}");
    assert_eq!(combined.lines().filter(|s| s.contains("(sample)")).collect::<Vec<_>>(), text.lines().filter(|s| s.contains("(sample)")).collect::<Vec<_>>());
}

#[test]
#[ignore = "release: needs the ngspice shared library"]
fn readings_follow_a_descending_sweep_and_refuse_wrong_units_or_extrapolation() {
    let dir = folder("at-dc");
    std::fs::write(dir.join("divider.cir"), "divider\nV1 in 0 DC 4\nR1 in out 1k\nR2 out 0 1k\n.dc V1 4 -2 -1\n.end\n").unwrap();
    let run = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_falcon"))
        .args(["sim", "netlist", "divider.cir", "--signal", "V(out)"])
        .args(args).current_dir(&dir).env_remove("FALCON_LEVEL").output().unwrap();
    let crossing = run(&["--cross", "0.75V", "--cross", "3V"]);
    let dc = run(&["--at", "1.5V", "--at", "-1"]);
    let combined = run(&["--at", "1.5V", "--brief"]);
    let tran = run(&["--analysis", ".tran 10u 1m", "--at", "500us"]);
    let units = run(&["--at", "1ms"]);
    let outside = run(&["--at", "0", "--at", "-3"]);
    std::fs::remove_dir_all(dir).unwrap();
    let levels = String::from_utf8(crossing.stdout).unwrap();
    assert!(crossing.status.success(), "{}", String::from_utf8_lossy(&crossing.stderr));
    assert!(levels.contains("0.75 V: rising none, falling 1.5 V"), "{levels}");
    assert!(levels.contains("3 V: rising none, falling none"), "{levels}");
    assert!(dc.status.success(), "{}", String::from_utf8_lossy(&dc.stderr));
    let brief = String::from_utf8(combined.stdout).unwrap();
    assert!(combined.status.success() && brief.contains("min -1 V") && brief.contains("at 1.5 V: 0.75 V"), "{brief}");
    assert_eq!(String::from_utf8(dc.stdout).unwrap().lines().skip(1).collect::<Vec<_>>(), [
        "V(out) at 1.5 V: 0.75 V (interpolated from 2 to 1 V)",
        "V(out) at -1 V: -0.5 V (sample)",
    ]);
    let text = String::from_utf8_lossy(&tran.stdout);
    assert!(tran.status.success() && text.contains("V(out) at 0.0005 s: 2 V"), "{text} {}", String::from_utf8_lossy(&tran.stderr));
    assert!(!units.status.success() && units.stdout.is_empty() && String::from_utf8_lossy(&units.stderr).contains("needs a number in V"));
    assert!(!outside.status.success() && outside.stdout.is_empty() && String::from_utf8_lossy(&outside.stderr).contains("outside the sampled range"));
}
