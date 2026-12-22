use super::{corpus, identity, parse, rows, sample_load, strip};
use falcon_engine::core::Engine;
use serde_json::Value;
use std::{env, fs, process::Command};

pub(super) fn run() -> Result<bool, String> {
    let root = env::temp_dir().join(format!("router-contract-{}", std::process::id()));
    let demos = corpus()?;
    let base = identity(&parse(&["--no-kicad-drc"])?)?;
    fs::create_dir(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    for slug in ["pic", "vme.byte0", "onair"] {
        let row = rows::named(slug).ok_or_else(|| format!("missing {slug}"))?;
        let file = strip::snapshot(&demos.join(row.board), &root.join(slug));
        let mut engine = Engine::open(&file).map_err(|e| e.to_string())?;
        let codes = match row.scope {
            rows::Scope::Partial(names) => Some(names.iter().filter_map(|net| engine.design().pcb().find_net_by_name(net)).collect()),
            _ => None,
        };
        strip::strip_copper(&mut engine, codes.as_ref())?;
        engine.save().map_err(|e| e.to_string())?;
        drop(engine);
        let mut id = base.clone();
        id.row = "contract".into();
        id.board = slug.into();
        let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        command.args(["test", "-p", "falcon-cli", "--bin", "falcon"]);
        if !cfg!(debug_assertions) {
            command.args(["--profile", "perf"]);
        }
        sample_load(&mut id);
        let report = root.join(format!("{slug}.json"));
        let out = command
            .args(["--", "--ignored", "the_mcp_autoroute_contract_on_scratch_boards"])
            .env("FALCON_CONTRACT_BOARD", &file)
            .env("FALCON_CONTRACT_ROW", slug)
            .env("FALCON_CONTRACT_REPORT", &report)
            .output()
            .map_err(|e| e.to_string())?;
        sample_load(&mut id);
        if !out.status.success() {
            return Err(format!("{slug}: {}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)));
        }
        let bytes = fs::read(&report).map_err(|e| format!("{}: {e}", report.display()))?;
        let mut row: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if row["identity"]["board"] != slug || row["identity"]["row"] != "contract" {
            return Err(format!("{slug}: wrong contract result: {row}"));
        }
        row["identity"] = serde_json::to_value(id).map_err(|e| e.to_string())?;
        println!("{row}");
    }
    fs::remove_dir_all(root).map_err(|e| e.to_string())?;
    Ok(true)
}
