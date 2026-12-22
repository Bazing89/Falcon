use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use falcon_engine::core::{Call, Engine};
use serde_json::{Value, json};

pub(crate) fn apply(engine: &mut Engine, command: &str, args: Value) -> Result<Value, String> {
    let applied = engine.apply_batch(&[Call { command: command.into(), args }]).map_err(|e| format!("{command}: {}", e.error))?;
    Ok(applied.output.into_iter().next().unwrap_or(Value::Null))
}

pub(crate) fn strip_copper(engine: &mut Engine, nets: Option<&BTreeSet<i32>>) -> Result<(), String> {
    let ids: Vec<String> = engine
        .design()
        .pcb()
        .tracks
        .iter()
        .filter(|track| nets.is_none_or(|nets| nets.contains(&crate::route_bench::track_net(track))))
        .map(|track| track.uuid().to_string())
        .collect();
    if !ids.is_empty() {
        apply(engine, "item.delete", json!({ "ids": ids }))?;
    }
    Ok(())
}

pub(super) fn nudge(engine: &mut Engine, reference: &str, dx_nm: i64, rotate: bool) -> Result<(), String> {
    let board = engine.design().pcb();
    let found = board.footprints.iter().find(|footprint| footprint.reference() == reference).ok_or_else(|| format!("the board has no footprint {reference}"))?;
    let id = found.uuid.to_string();
    if dx_nm != 0 {
        apply(engine, "item.move", json!({ "ids": [id], "dx": dx_nm }))?;
    }
    if rotate {
        apply(engine, "board_item.rotate", json!({ "ids": [id], "angle": 90 }))?;
    }
    Ok(())
}

#[derive(Default)]
pub(crate) struct Counts {
    pub errors: BTreeMap<String, u64>,
    pub warnings: BTreeMap<String, u64>,
    pub unconnected: u64,
}

impl Counts {
    pub(crate) fn total(map: &BTreeMap<String, u64>) -> u64 {
        map.values().sum()
    }

    pub(crate) fn all(&self) -> BTreeMap<String, u64> {
        let mut all = self.errors.clone();
        for (kind, n) in &self.warnings {
            *all.entry(kind.clone()).or_default() += n;
        }
        all
    }
}

pub(crate) fn counts(report: &Value) -> Counts {
    let mut counts = Counts { unconnected: report["unconnected_items"].as_array().map_or(0, Vec::len) as u64, ..Counts::default() };
    for violation in report["violations"].as_array().into_iter().flatten() {
        let list = match violation["severity"].as_str() {
            Some("error") => &mut counts.errors,
            Some("warning") => &mut counts.warnings,
            _ => continue,
        };
        *list.entry(violation["type"].as_str().unwrap_or("unknown").to_string()).or_default() += 1;
    }
    counts
}

pub(crate) fn added(before: &BTreeMap<String, u64>, after: &BTreeMap<String, u64>) -> BTreeMap<String, u64> {
    after.iter().filter_map(|(kind, n)| n.checked_sub(before.get(kind).copied().unwrap_or(0)).filter(|more| *more > 0).map(|more| (kind.clone(), more))).collect()
}

pub(crate) fn drc(board: &Path, report: &Path, limit: std::time::Duration) -> Result<Value, String> {
    crate::route_bench::kicad_drc_report(board, report, limit)
}

pub(super) fn designer_drc(source: &Path, cache: &Path, scratch: &Path, limit: std::time::Duration) -> Result<Value, String> {
    if let Ok(text) = std::fs::read_to_string(cache)
        && let Ok(report) = serde_json::from_str(&text)
    {
        return Ok(report);
    }
    let board = crate::router::copy_project(source, scratch);
    drc(&board, cache, limit)
}

pub(crate) fn snapshot(board: &Path, dir: &Path) -> PathBuf {
    crate::router::copy_project(board, dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOARD: &str = r#"(kicad_pcb (version 20240108) (generator "pcbnew")
  (general (thickness 1.6))
  (paper "A4")
  (layers (0 "F.Cu" signal) (31 "B.Cu" signal) (44 "Edge.Cuts" user))
  (net 0 "") (net 1 "A") (net 2 "B")
  (segment (start 1 1) (end 5 1) (width 0.2) (layer "F.Cu") (net 1) (uuid "00000000-0000-0000-0000-000000000001"))
  (segment (start 1 3) (end 5 3) (width 0.2) (layer "F.Cu") (net 2) (uuid "00000000-0000-0000-0000-000000000002"))
  (via (at 5 3) (size 0.6) (drill 0.3) (layers "F.Cu" "B.Cu") (net 2) (uuid "00000000-0000-0000-0000-000000000003"))
  (zone (net 2) (net_name "B") (layer "B.Cu") (uuid "00000000-0000-0000-0000-000000000004") (hatch edge 0.5)
    (connect_pads (clearance 0.2)) (min_thickness 0.2) (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.3))
    (polygon (pts (xy 0 0) (xy 10 0) (xy 10 10) (xy 0 10))))
)
"#;

    #[test]
    fn stripping_named_nets_removes_their_tracks_and_vias_zoned_or_not_and_keeps_the_rest() {
        let dir = std::env::temp_dir().join(format!("router-bench-strip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let path = dir.join("strip.kicad_pcb");
        std::fs::write(&path, BOARD).expect("write the scratch board");
        let mut engine = Engine::open(&path).expect("the scratch board opens");
        let zoned = engine.design().pcb().find_net_by_name("B").expect("net B");
        strip_copper(&mut engine, Some(&BTreeSet::from([zoned]))).expect("strip net B");
        let board = engine.design().pcb();
        let left: Vec<&str> = board.tracks.iter().map(|track| board.nets[track.net() as usize].as_str()).collect();
        assert_eq!(left, ["A"]);
        drop(engine);
        std::fs::remove_dir_all(&dir).expect("remove the scratch folder");
    }
}
