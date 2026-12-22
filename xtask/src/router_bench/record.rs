use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::reasons::Bucket;

pub(super) const SCHEMA: u32 = 1;

#[derive(Serialize, Default)]
pub(super) struct Record {
    pub identity: Identity,
    pub input: Option<Input>,
    pub falcon: Value,
    pub failures_by_reason: Vec<Bucket>,
    pub elapsed_ms: Option<f64>,
    pub phases: Value,
    pub kicad: Option<Kicad>,
    pub completion: Option<f64>,
    pub completion_falcon: Option<f64>,
    pub overclaim: Option<u64>,
    pub underclaim: Option<u64>,
    pub vias: Option<Vias>,
    pub length: Option<Length>,
    pub worst_net_ratio: Option<NetRatio>,
    pub time: Option<Time>,
    pub first_copper_s: Option<f64>,
    pub stage_s: Value,
    pub repeat: Repeat,
    pub stop: Option<Stop>,
    pub existing: Option<Existing>,
    pub nudge: Option<Nudge>,
    pub quality: Option<Value>,
    pub timeout: bool,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub(super) struct Identity {
    pub schema: u32,
    pub row: String,
    pub board: String,
    pub set: String,
    pub commit: String,
    pub dirty: bool,
    pub build: String,
    pub machine: Machine,
    pub quiet: bool,
    pub load_average_1m: f64,
    pub slots_in_use: u32,
    pub kicad_cli_version: String,
    pub args: Value,
    pub repeat: u32,
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub(super) struct Machine {
    pub os: String,
    pub arch: String,
    pub cpus: usize,
    pub ram_gb: Option<u64>,
}

#[derive(Serialize)]
pub(super) struct Input {
    pub project_sha256: String,
    pub board_sha256: String,
    pub nets: usize,
    pub pads: usize,
    pub layers: usize,
    pub footprints: usize,
    pub zones: usize,
    pub designer: Designer,
    pub open_before: Option<u64>,
    pub connections: Option<u64>,
}

#[derive(Serialize)]
pub(super) struct Designer {
    pub tracks: usize,
    pub vias: usize,
    pub length_nm: f64,
    pub kicad_drc_errors: Option<u64>,
    pub kicad_drc_warnings: Option<u64>,
    pub kicad_unconnected: Option<u64>,
}

#[derive(Serialize)]
pub(super) struct Kicad {
    pub open_after: u64,
    pub errors: BTreeMap<String, u64>,
    pub warnings: BTreeMap<String, u64>,
    pub added_vs_designer: BTreeMap<String, u64>,
    pub errors_added: u64,
    pub drc_new: u64,
}

#[derive(Serialize)]
pub(super) struct Vias {
    pub placed: u64,
    pub designer: usize,
    pub ratio: Option<f64>,
}

#[derive(Serialize)]
pub(super) struct Length {
    pub total_nm: f64,
    pub designer_nm: f64,
    pub ratio: Option<f64>,
    pub floor_nm: Option<f64>,
    pub ratio_to_floor: Option<f64>,
}

#[derive(Serialize)]
pub(super) struct NetRatio {
    pub ratio: f64,
    pub net: String,
}

#[derive(Serialize)]
pub(super) struct Time {
    pub seconds: f64,
    pub seconds_search: Option<f64>,
    pub seconds_check: Option<f64>,
    pub per_connection: Option<Spread>,
    pub peak_live_bytes: u64,
    pub alloc_bytes: u64,
    pub lay_ms_per_conn: Option<f64>,
}

#[derive(Serialize)]
pub(super) struct Spread {
    pub median: f64,
    pub p95: f64,
    pub max: f64,
}

#[derive(Serialize, Default)]
pub(super) struct Repeat {
    pub result_hash: Option<String>,
    pub file_sha256: Option<String>,
    pub deterministic: Option<bool>,
    pub threads_equal: Option<bool>,
}

#[derive(Serialize, Default)]
pub(super) struct Stop {
    pub cancel_latency_ms: Option<f64>,
    pub stopped: bool,
    pub board_kept: bool,
    pub kept_drc_new: Option<u64>,
    pub discard_latency_ms: Option<f64>,
}

#[derive(Serialize)]
pub(super) struct Existing {
    pub existing_changed: usize,
}

#[derive(Serialize)]
pub(super) struct Nudge {
    pub repair_s: f64,
    pub unrelated_changed_pct: f64,
}

pub(super) struct Claim {
    pub completion: f64,
    pub overclaim: u64,
    pub underclaim: u64,
}

pub(super) fn measure(open_before: u64, open_after: u64, falcon_routed: u64) -> Claim {
    let closed = open_before as i64 - open_after as i64;
    let claimed = falcon_routed as i64 - closed;
    let completion = if open_before == 0 { 1.0 } else { 1.0 - open_after as f64 / open_before as f64 };
    Claim { completion, overclaim: claimed.max(0) as u64, underclaim: (-claimed).max(0) as u64 }
}

pub(super) fn ratio(part: f64, whole: f64) -> Option<f64> {
    (whole > 0.0).then(|| part / whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_is_kicads_count_and_a_larger_claim_is_an_overclaim() {
        let claim = measure(3, 2, 3);
        assert!((claim.completion - 1.0 / 3.0).abs() < 1e-9, "{}", claim.completion);
        assert_eq!((claim.overclaim, claim.underclaim), (2, 0));
        assert_eq!((measure(5, 0, 4).overclaim, measure(5, 0, 4).underclaim), (0, 1));
        assert!((measure(0, 0, 0).completion - 1.0).abs() < 1e-9);
    }
}
