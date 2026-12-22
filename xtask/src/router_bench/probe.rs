use std::time::Instant;

use falcon_engine::ax::CheckArgs;
use falcon_engine::core::Engine;
use falcon_engine::pcb::board_bbox::{board_edges_bbox, zone_bbox};
use falcon_engine::pcb::item_bbox::footprint_bbox;
use falcon_engine::pcb::zone_fill::fill_board_zones_subset;
use falcon_engine::project::backup::sha256_hex;
use serde_json::json;

use super::{child, corpus, rows};

pub(super) fn run(kind: &str, slug: &str) -> Result<bool, String> {
    let row = rows::named(slug).ok_or_else(|| format!("unknown board {slug}"))?;
    let file = child::source_of(row, &corpus()?);
    if kind == "protect" {
        return super::protect::run(slug, &file);
    }
    let engine = Engine::open(&file).map_err(|e| e.to_string())?;
    let board = engine.design().pcb();
    if kind == "margin" {
        return super::score::compare_margins(&engine, &file, slug);
    }
    if kind == "area" {
        let middle = board_edges_bbox(board).centre();
        let (x, y) = (f64::from(middle.x) / 1e6, f64::from(middle.y) / 1e6);
        let args = CheckArgs { area: Some([x - 5., y - 5., x + 5., y + 5.]), ..CheckArgs::default() };
        for phase in ["cold", "cached"] {
            let start = Instant::now();
            let check = engine.ax().check(&args).map_err(|e| format!("{e:?}"))?;
            let setup = start.elapsed().as_secs_f64() * 1000.0;
            let result = check.run();
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            std::hint::black_box(result);
            println!("{}", json!({"board":slug,"phase":phase,"setup_ms":setup,"run_ms":elapsed-setup,"total_ms":elapsed}));
        }
        return Ok(true);
    }
    if kind != "refill" {
        return Err("expected refill, area, protect or margin".into());
    }
    let mut zones: Vec<_> = board.zones.iter().enumerate().filter(|(_, z)| !z.is_rule_area).map(|(i, _)| i as u32).collect();
    if zones.is_empty() {
        return Err(format!("{slug} has no zones to refill"));
    }
    zones.sort_by_cached_key(|&i| sha256_hex(format!("1:{}", board.zones[i as usize].uuid).as_bytes()));
    let measure = |set: &[u32]| -> Result<f64, String> {
        let mut copy = board.clone();
        let start = Instant::now();
        let report = fill_board_zones_subset(&mut copy, &file, set);
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        if !report.refill_converged || !report.refused.is_empty() {
            return Err(format!("{slug} refill failed for {set:?}, refused {:?}", report.refused));
        }
        Ok(ms)
    };
    let mut times = zones.iter().take(20).map(|&i| measure(&[i])).collect::<Result<Vec<_>, _>>()?;
    times.sort_by(f64::total_cmp);
    let quantile = |percent: usize| times[(times.len() * percent).div_ceil(100) - 1];
    println!(
        "{}",
        json!({"board":slug,"seed":1,"zone_count":zones.len(),"samples":times.len(),"median_ms":quantile(50),"p95_ms":quantile(95),"max_ms":quantile(100)})
    );
    let mut parts: Vec<_> = board.footprints.iter().filter(|f| !f.pads.is_empty()).collect();
    parts.sort_by_key(|f| (f.pads.len(), f.reference()));
    if parts.is_empty() {
        return Err(format!("{slug} has no footprint with pads"));
    }
    for part in [parts[parts.len() / 2], parts[parts.len() - 1]] {
        let rect = footprint_bbox(board, part, false).ok_or("no footprint bounds")?.inflated_by(5_000_000);
        let near: Vec<_> = zones.iter().copied().filter(|&i| rect.intersects(&zone_bbox(&board.zones[i as usize]))).collect();
        let ms = if near.is_empty() { None } else { Some(measure(&near)?) };
        println!("{}", json!({"board":slug,"part":part.reference(),"pads":part.pads.len(),"zones":near.len(),"ms":ms}));
    }
    Ok(true)
}
