use falcon_engine::project::platform::LocalTime;
use rune::{FileDialogOptions, Tx};

use crate::ledger::{self, Ledger};
use crate::receipt::format_ms;
use crate::shell::State;
use crate::shell::explain::{ErrorKind, Explained, explain};
use crate::shell::feedback::Kind;
use crate::shell::palette::form_export;

fn report(ledger: &Ledger) -> String {
    let today = LocalTime::now();
    let version = env!("CARGO_PKG_VERSION");
    let os = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        os => os,
    };
    let mut lines = vec![
        "Falcon setup report".to_owned(),
        format!("Falcon {version}, {os}, {:04}-{:02}-{:02}", today.year, today.month, today.day),
    ];
    let versions = ledger.found.iter().flat_map(|found| &found.versions).filter_map(|v| {
        let (major, minor) = v.split_once('.')?;
        Some(format!("{}.{}", major.parse::<u16>().ok()?, minor.parse::<u16>().ok()?))
    }).collect::<Vec<_>>();
    lines.push(format!("KiCad found: {}", if versions.is_empty() { "none".to_owned() } else { versions.join(", ") }));
    let imported = ledger.imported.as_ref();
    let parts = imported.map_or_else(|| "none".to_owned(), |rec| {
        let names: Vec<_> = ["Settings", "Keys", "Colors", "Libraries"].into_iter().filter(|name| rec.names.iter().any(|part| part == *name)).collect();
        if names.is_empty() { format!("{} parts", rec.parts) } else { names.join(", ") }
    });
    lines.push(format!("Brought over: {parts}"));
    lines.push(format!("Failed: {}", imported.map_or(0, |rec| rec.failed)));
    if let Some(keys) = &ledger.keymap {
        let preset = if keys.preset == "kicad" { "KiCad" } else { "Falcon" };
        lines.push(format!("Keys: {preset} keys, {} custom", keys.custom_keys));
    } else {
        lines.push("Keys: not chosen".into());
    }
    let board = ledger.first_board.as_ref().map_or_else(|| "none".into(), |board| {
        let kind = if board.own { "your own" } else { "demo" };
        format!("{kind}, opened in {}, {} footprints, {} layers", format_ms(board.open_ms), board.footprints, board.layers)
    });
    lines.push(format!("First board: {board}"));
    let check = ledger.first_check.as_ref().map_or_else(|| "none".into(), |check| format!("{}, {} violations", format_ms(check.ms), check.violations));
    lines.push(format!("First check: {check}"));
    let stages: Vec<_> = [("found", "found"), ("offered", "offered"), ("first_message", "first message"), ("first_accepted", "accepted proposal")]
        .into_iter().filter_map(|(key, label)| ledger.agents.contains_key(key).then_some(label)).collect();
    lines.push(format!("Agent: {}", if stages.is_empty() { "none".to_owned() } else { stages.join(", ") }));
    let hints = ledger.hints.values().fold(0u64, |total, hint| total.saturating_add(hint.shown));
    lines.push(format!("Hints shown: {hints}"));
    lines.push(format!("Sessions: {} on {} days", ledger.sessions, ledger.days));
    lines.push(format!("Left the first run: {}", if ledger.started_fresh_at.is_some() { "started fresh" } else { "not applicable" }));
    lines.join("\n") + "\n"
}

pub fn save(tx: &mut Tx) {
    let options = FileDialogOptions { title: "Save my setup report".into(), file_name: Some("falcon-setup-report.txt".into()), ..Default::default() }.filter("Text files", &["txt"]);
    tx.save_file(options, |s: &mut State, result, _| {
        let path = match result {
            Ok(None) => return,
            Ok(Some(path)) => path,
            Err(error) => return s.say_error(Explained {
                title: "Setup report was not saved".into(),
                cause: "The save dialog could not open. Try saving the report again from Preferences.".into(),
                next: None,
                details: error.to_string(),
            }),
        };
        let target = path.clone();
        let work = move || falcon_engine::atomic_file::write_text(&target, &report(&ledger::read()))
            .map_err(|error| explain(ErrorKind::CannotWrite, &error.to_string(), Some(&target)))
            .map(|()| target);
        let finish = |s: &mut State, written: Result<std::path::PathBuf, Explained>| match written {
            Ok(file) => s.say(Kind::Info, "Setup report saved", file.display().to_string()),
            Err(issue) => s.say_error(issue),
        };
        if let Err(error) = form_export::off_the_frame(s, "Save setup report", path, work, finish) {
            s.say(Kind::SaveFailed, "Setup report was not saved", error);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_no_path_and_no_project_name() {
        let dir = crate::test_ref::scratch("secret-project");
        let name = dir.join("secret-project.kicad_pro").display().to_string();
        let held = serde_json::json!({"onboarding": {
            "found": {"versions": ["10.0", name], "parts": 3, "at": 0},
            "first_board": {"own": true, "open_ms": 380, "footprints": 63, "layers": 2, "at": 1},
            "old_format_told": [name], "agents": {(name.clone()): 5}, "reopened": {(name.clone()): 1}
        }});
        std::fs::write(dir.join("kelvin.json"), held.to_string()).unwrap();
        let text = report(&ledger::read_in(&dir));
        assert!(text.lines().any(|line| line == "KiCad found: 10.0"));
        assert!(text.lines().any(|line| line == "First board: your own, opened in 0.38 s, 63 footprints, 2 layers"));
        assert!(!text.contains("secret-project") && !text.contains(['/', '\\']), "{text}");
    }
}
