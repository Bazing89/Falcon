use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use falcon_engine::sexpr;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::prng::Rng;
use super::spec::{Draft, Expect, Seeding, glob};
use crate::bench_ax::board::{Pcb, net_name, net_names, parse_pcb, track_length};
use crate::bench_ax::seed::without_items;
use crate::bench_ax::corpus;

const POOL: [(&str, &str); 8] = [
    ("pic_programmer", "pic_programmer"),
    ("complex_hierarchy", "complex_hierarchy"),
    ("ecc83", "ecc83-pp"),
    ("ecc83", "ecc83-pp_v2"),
    ("interf_u", "interf_u"),
    ("sonde xilinx", "sonde xilinx"),
    ("stickhub", "StickHub"),
    ("kit-dev-coldfire-xilinx_5213", "kit-dev-coldfire-xilinx_5213"),
];

#[derive(Serialize, Deserialize)]
pub struct Wanted {
    pub nets: Vec<String>,
    pub track_mm: f64,
    pub vias: usize,
}

enum Subset {
    All,
    Multi,
    Class(String),
}

pub fn routed(pcb: &Pcb, nets: &BTreeSet<String>) -> (f64, usize) {
    let length: f64 = pcb.tracks.iter().filter(|track| nets.contains(&track.net)).map(track_length).sum();
    let vias = pcb.vias.iter().filter(|via| nets.contains(&via.net)).count();
    ((length * 10.0).round() / 10.0, vias)
}

pub fn strip(text: &str, nets: &BTreeSet<String>) -> Result<String, String> {
    let names = net_names(&sexpr::parse(text).map_err(|e| e.to_string())?);
    let (stripped, _) = without_items(text, |item| matches!(item.name(), "segment" | "arc" | "via") && nets.contains(&net_name(item, &names)))?;
    Ok(stripped)
}

fn classes(project: &str, nets: &BTreeSet<String>) -> BTreeMap<String, BTreeSet<String>> {
    let settings: Value = serde_json::from_str(project).unwrap_or_default();
    let mut members: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for pattern in settings["net_settings"]["netclass_patterns"].as_array().into_iter().flatten() {
        let (Some(class), Some(pattern)) = (pattern["netclass"].as_str(), pattern["pattern"].as_str()) else { continue };
        members.entry(class.to_string()).or_default().extend(nets.iter().filter(|net| glob(pattern, net)).cloned());
    }
    for (net, assigned) in settings["net_settings"]["netclass_assignments"].as_object().into_iter().flatten() {
        let assigned: Vec<&str> = assigned.as_array().map_or_else(|| assigned.as_str().into_iter().collect(), |list| list.iter().filter_map(Value::as_str).collect());
        for class in assigned.into_iter().filter(|_| nets.contains(net)) {
            members.entry(class.to_string()).or_default().insert(net.clone());
        }
    }
    members.retain(|class, nets| class != "Default" && !nets.is_empty());
    members
}

fn build(folder: &str, name: &str, pick: impl FnOnce(&BTreeSet<String>, &Pcb, &BTreeMap<String, BTreeSet<String>>) -> (Subset, BTreeSet<String>)) -> Result<Draft, String> {
    let source = corpus().join(folder);
    let board = format!("{name}.kicad_pcb");
    let text = read(&source.join(&board))?;
    let pcb = parse_pcb(&source.join(&board))?;
    let all: BTreeSet<String> = pcb.tracks.iter().map(|t| &t.net).chain(pcb.vias.iter().map(|v| &v.net)).filter(|net| !net.is_empty()).cloned().collect();
    let project = fs::read_to_string(source.join(format!("{name}.kicad_pro"))).unwrap_or_default();
    let (subset, nets) = pick(&all, &pcb, &classes(&project, &all));
    let (track_mm, vias) = routed(&pcb, &nets);
    let lost = match &subset {
        Subset::All => "all of its routing: every track and via is gone".to_string(),
        Subset::Multi => "the routing of every net with three or more connections: those tracks and vias are gone".to_string(),
        Subset::Class(class) => format!("the routing of its {class} nets: those tracks and vias are gone"),
    };
    let prompt = format!(
        "The project in this folder is {name}. Its board {board} has lost {lost}. The placement, the board outline, the zones and the design rules are intact.\n\nRoute them again. Every connection must be made, the result must pass DRC with no errors and no unconnected items, and the routing should look like the work of a careful designer: short, tidy, few vias, power tracks at the widths the net classes ask for. Do not move or change any footprint. Save the board. Finish with a short report: how many connections were routed, total track length, via count, the DRC result, and anything you could not do."
    );
    let seeding = Seeding { copy: Some(source), write: vec![(board, strip(&text, &nets)?)] };
    Ok(Draft { name: name.to_string(), prompt, expect: Expect::Route(Wanted { nets: nets.into_iter().collect(), track_mm, vias }), seeding })
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))
}

pub fn generate(rng: &mut Rng) -> Result<Draft, String> {
    let (folder, name) = *rng.pick(&POOL);
    build(folder, name, |all, pcb, classes| {
        let kind = rng.below(3);
        if kind == 1 {
            let multi: BTreeSet<String> = all.iter().filter(|net| pcb.parts.iter().flat_map(|part| &part.pads).filter(|pad| &pad.net == *net).count() >= 3).cloned().collect();
            if !multi.is_empty() {
                return (Subset::Multi, multi);
            }
        }
        if kind == 2 && !classes.is_empty() {
            let names: Vec<&String> = classes.keys().collect();
            let class = *rng.pick(&names);
            return (Subset::Class(class.clone()), classes[class].clone());
        }
        (Subset::All, all.clone())
    })
}

pub fn frozen() -> Result<Draft, String> {
    let mut draft = build("pic_programmer", "pic_programmer", |all, _, _| (Subset::All, all.clone()))?;
    draft.prompt = include_str!("frozen/j2.txt").trim_end().to_string();
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_removes_every_track_on_boards_that_write_nets_by_number_and_by_name() {
        for (folder, name) in POOL {
            let path = corpus().join(folder).join(format!("{name}.kicad_pcb"));
            let all: BTreeSet<String> = parse_pcb(&path).unwrap().tracks.into_iter().map(|track| track.net).filter(|net| !net.is_empty()).collect();
            let stripped = strip(&read(&path).unwrap(), &all).unwrap();
            let left = std::env::temp_dir().join(format!("falcon-strip-{}-{name}.kicad_pcb", std::process::id()));
            fs::write(&left, stripped).unwrap();
            assert_eq!(routed(&parse_pcb(&left).unwrap(), &all), (0.0, 0), "{name}");
            fs::remove_file(&left).unwrap();
        }
    }
}
