use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::Instant;

use falcon_engine::core::Engine;
use falcon_engine::pcb::net_settings::NetSettings;
use falcon_engine::project::backup::sha256_hex;
use falcon_engine::project::project_file::ProjectFile;
use serde::Deserialize;
use serde_json::json;

use super::{child, corpus, rows};

const DEV: &[&str] = &["ecc83", "pic", "stickhub", "onair", "cm5", "vme"];
const HOLDOUT: &[&str] = &["sonde", "mixer", "royalblue", "interf", "kit_dev", "thor"];
const ROLES: &[&str] =
    &["ground", "power", "diff_pair", "clock", "high_speed_bus", "reset_strap", "signal", "analog_sensitive", "switch_node", "high_voltage", "rf_protected"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Label {
    net: String,
    role: String,
    source: String,
    reviewed_by: String,
    pair_mate: Option<String>,
    bus_group: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    board: String,
    split: String,
    net_count: usize,
    reviewed_by: String,
    sampled_nets: Option<Vec<String>>,
    explicit_nets: Option<Vec<String>>,
    labels: Vec<Label>,
}

type Names = BTreeSet<String>;

fn draw(classes: &BTreeMap<String, String>, explicit: &Names, count: usize, seed: u64) -> Vec<String> {
    let mut groups = BTreeMap::new();
    for (net, class) in classes {
        if explicit.contains(net) {
            continue;
        }
        let path = net.trim_start_matches('/').split_once('/').map_or("", |(path, _)| path);
        groups.entry((class, path)).or_insert_with(Vec::new).push((sha256_hex(format!("{seed}:{net}").as_bytes()), net));
    }
    let mut rounds = Vec::new();
    for (group, mut nets) in groups {
        nets.sort_unstable();
        rounds.extend(nets.into_iter().enumerate().map(|(round, (_, net))| (round, group, net)));
    }
    rounds.sort_unstable();
    let mut picked: Vec<_> = rounds.into_iter().take(count).map(|(_, _, net)| net.clone()).collect();
    picked.sort_unstable();
    picked
}

fn checked_set(values: &[String], classes: &BTreeMap<String, String>) -> Result<Names, String> {
    let mut names = Names::new();
    for net in values {
        if !classes.contains_key(net) || !names.insert(net.clone()) {
            return Err(format!("absent or repeated net {net:?}"));
        }
    }
    Ok(names)
}

impl Fixture {
    fn mates(&self) -> BTreeMap<&str, &str> {
        self.labels.iter().filter_map(|label| label.pair_mate.as_deref().map(|mate| (label.net.as_str(), mate))).collect()
    }

    fn coverage(&self, slug: &str, split: &str, classes: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
        if self.board != slug || self.split != split || self.net_count != classes.len() || self.reviewed_by.trim().is_empty() {
            return Err(format!(
                "{slug} expected {split} and {} eligible nets, got {} {} {} or missing reviewer",
                classes.len(),
                self.board,
                self.split,
                self.net_count
            ));
        }
        let mut covered = match (&self.explicit_nets, &self.sampled_nets, slug) {
            (Some(explicit), Some(sampled), "thor" | "vme") => {
                let mut names = checked_set(explicit, classes)?;
                let required = if slug == "thor" { 293 } else { 330 };
                if names.len() != required || classes.iter().any(|(net, class)| class != "Default" && !names.contains(net)) {
                    return Err(format!("{slug} incomplete explicit coverage, expected {required}, found {}", names.len()));
                }
                if checked_set(sampled, classes)? != draw(classes, &names, 150, 1).into_iter().collect() {
                    return Err(format!("{slug} sample differs from seed 1"));
                }
                names.extend(sampled.iter().cloned());
                names
            }
            (_, _, "thor" | "vme") => return Err(format!("missing explicit or sampled nets for {slug}")),
            (None, None, _) => classes.keys().cloned().collect(),
            _ => return Err(format!("unexpected partial coverage of {slug}")),
        };
        if self.labels.is_empty() && split == "holdout" {
            return Err(format!("empty holdout fixture {slug}"));
        }
        let mut roles = BTreeMap::new();
        for label in &self.labels {
            if !classes.contains_key(&label.net)
                || !ROLES.contains(&label.role.as_str())
                || !matches!(label.source.as_str(), "dru" | "netclass" | "schematic" | "hand")
                || label.reviewed_by.trim().is_empty()
                || label.pair_mate.as_ref().is_some_and(|mate| mate == &label.net || !classes.contains_key(mate))
                || label.bus_group.as_ref().is_some_and(|group| group.trim().is_empty())
                || roles.insert(label.net.clone(), label.role.clone()).is_some()
            {
                return Err(format!("{slug} invalid or duplicate label for {:?}", label.net));
            }
            covered.insert(label.net.clone());
        }
        let mates = self.mates();
        for (&net, &mate) in &mates {
            if roles[net] != "diff_pair" || mates.get(mate).copied() != Some(net) {
                return Err(format!("{slug} pair assignment is not reciprocal for {net} and {mate}"));
            }
        }
        for net in covered {
            roles.entry(net).or_insert_with(|| "signal".into());
        }
        Ok(roles)
    }
}

#[derive(Default)]
struct Counts {
    actual: usize,
    predicted: usize,
    right: usize,
}

fn report(board: &str, source: Option<&str>, counts: &BTreeMap<String, Counts>, gate: bool) -> bool {
    let mut ok = true;
    for (role, c) in counts {
        let mut row = json!({"board":board,"role":role,"labelled":c.actual,"predicted":c.predicted,"correct":c.right});
        if let Some(source) = source {
            row["source"] = json!(source);
        }
        if c.actual >= 20 {
            let precision = c.right as f64 / c.predicted.max(1) as f64;
            let recall = c.right as f64 / c.actual as f64;
            row["precision"] = json!(precision);
            row["recall"] = json!(recall);
            ok &= !gate || precision >= 0.95 && recall >= 0.95;
        }
        println!("{row}");
    }
    ok
}

fn score(engine: &Engine, fixture: &Fixture, truth: BTreeMap<String, String>, totals: &mut BTreeMap<String, Counts>) -> Result<bool, String> {
    let slug = fixture.board.as_str();
    let expected_mates = fixture.mates();
    let mut predictions = BTreeMap::new();
    let mut args = json!({"only_non_signal":false,"full":true});
    let mut latency = 0.0;
    let mut rev = None;
    loop {
        let start = Instant::now();
        let page = engine.query("board.autoroute_intent", &args).map_err(|e| e.to_string())?;
        if rev.is_none() {
            latency = start.elapsed().as_secs_f64() * 1000.0;
        }
        let current = page["intent_rev"].as_str().ok_or("missing revision")?.to_string();
        if rev.replace(current.clone()).is_some_and(|old| old != current) {
            return Err(format!("{slug} revision changed between pages"));
        }
        let nets = page["nets"].as_array().ok_or("missing intent nets")?;
        for entry in nets {
            let net = entry["net"].as_str().ok_or("missing net name")?.to_string();
            let role = entry["role"].as_str().ok_or("missing role")?.to_string();
            let hard = entry["hard"].as_bool().ok_or("missing hard flag")?;
            let mate = entry["pair_mate"].as_str().map(str::to_owned);
            if !ROLES.contains(&role.as_str()) || predictions.insert(net, (role, hard, mate)).is_some() {
                return Err(format!("{slug} invalid role or duplicate prediction"));
            }
        }
        if page["next_cursor"].is_null() {
            break;
        }
        if nets.is_empty() && page["decoupling"].as_array().is_none_or(Vec::is_empty) || args["cursor"] == page["next_cursor"] {
            return Err(format!("{slug} pagination stalled"));
        }
        args["cursor"] = page["next_cursor"].clone();
    }
    let names: Names = engine.design().pcb().nets.iter().filter(|name| !name.is_empty()).cloned().collect();
    if predictions.keys().ne(names.iter()) {
        return Err(format!("{slug} prediction inventory differs from the board ({} vs {} names)", predictions.len(), names.len()));
    }
    let mut counts = BTreeMap::new();
    let mut false_hard = 0;
    let mut missing = 0;
    let mut mismatched = 0;
    let mut spurious = 0;
    let mut asymmetric = 0;
    let mut wrong_hard = 0;
    let mut one_pad = 0;
    let mut no_connect = 0;
    let mut pads = BTreeMap::new();
    let board = engine.design().pcb();
    for pad in board.footprints.iter().flat_map(|fp| &fp.pads).filter(|p| p.net > 0) {
        let (count, nc) = pads.entry(board.net_name(pad.net)).or_insert((0usize, false));
        *count += 1;
        *nc |= pad.pin_type.ends_with("no_connect");
    }
    let sources: BTreeMap<_, _> = fixture.labels.iter().map(|l| (l.net.as_str(), l.source.as_str())).collect();
    let mut by_source = BTreeMap::new();
    for (net, role) in &truth {
        let (predicted, hard, mate) = predictions.get(net).ok_or_else(|| format!("{slug} no prediction for {net}"))?;
        let source = sources.get(net.as_str()).copied().unwrap_or("implicit_signal");
        let (count, nc) = pads.get(net.as_str()).copied().unwrap_or_default();
        one_pad += usize::from(count == 1);
        no_connect += usize::from(nc);
        for group in [&mut counts, &mut *totals, by_source.entry(source).or_insert_with(BTreeMap::new)] {
            let c = group.entry(role.clone()).or_default();
            c.actual += 1;
            c.right += usize::from(predicted == role);
            group.entry(predicted.clone()).or_default().predicted += 1;
        }
        let wrong_lock = *hard && role == "signal";
        false_hard += usize::from(wrong_lock);
        let expected = expected_mates.get(net.as_str()).copied();
        let wrong_mate = expected.is_some() && expected != mate.as_deref();
        missing += usize::from(wrong_mate && mate.is_none());
        mismatched += usize::from(wrong_mate && mate.is_some());
        spurious += usize::from(expected.is_none() && mate.is_some());
        let nonreciprocal = mate.as_ref().is_some_and(|other| predictions.get(other).and_then(|v| v.2.as_ref()) != Some(net));
        asymmetric += usize::from(nonreciprocal);
        wrong_hard += usize::from(*hard && predicted != role);
        if predicted != role || expected != mate.as_deref() || nonreciprocal {
            println!("{}", json!({"board":slug,"net":net,"source":source,"label":role,"prediction":predicted,"hard":hard,"expected_mate":expected,"predicted_mate":mate,"nonreciprocal":nonreciprocal}));
        }
    }
    report(slug, None, &counts, false);
    for (source, values) in by_source {
        report(slug, Some(source), &values, false);
    }
    println!(
        "{}",
        json!({"board":slug,"covered":truth.len(),"latency_ms":latency,"false_hard":false_hard,"labelled_pair_ends":expected_mates.len(),"wrong_pair_ends":missing+mismatched,
        "missing_pair_ends":missing,"mismatched_pair_ends":mismatched,"false_pair_ends":spurious,"nonreciprocal_pair_ends":asymmetric,
        "wrong_hard_role":wrong_hard,"one_pad_nets":one_pad,"nets_with_no_connect":no_connect})
    );
    Ok(false_hard == 0
        && match slug {
            "vme" => latency < 250.0,
            "onair" => latency < 100.0,
            _ => true,
        })
}

fn split_and_slug(row: &rows::Row) -> Option<(&'static str, &'static str)> {
    if DEV.contains(&row.name) {
        Some(("dev", row.name))
    } else if HOLDOUT.contains(&row.name) {
        Some(("holdout", row.name))
    } else if matches!(row.scope, rows::Scope::Synthetic) {
        Some(("synthetic", row.board.strip_suffix(".kicad_pcb")?))
    } else {
        None
    }
}

pub(super) fn run(args: &[&str]) -> Result<bool, String> {
    let mut board = None;
    let mut split = None;
    let mut sample = None;
    let mut seed = 1;
    let mut options = args.chunks_exact(2);
    for option in options.by_ref() {
        match option[0] {
            "--board" => board = Some(option[1]),
            "--split" => split = Some(option[1]),
            "--sample-labels" => sample = Some(option[1].parse().map_err(|_| "invalid sample count")?),
            "--seed" => seed = option[1].parse().map_err(|_| "invalid seed")?,
            other => return Err(format!("unexpected option {other}")),
        }
    }
    if !options.remainder().is_empty() || board.is_some() == split.is_some() || sample.is_some() && board.is_none() || sample == Some(0) {
        return Err("specify one board or split, and sample only a single board".into());
    }
    let mut seen = BTreeSet::new();
    let mut ok = true;
    let mut totals = BTreeMap::new();
    for row in rows::ROWS {
        let Some((group, slug)) = split_and_slug(row) else { continue };
        if board.is_some_and(|wanted| slug != wanted) || split.is_some_and(|wanted| wanted != group) {
            continue;
        }
        let source = child::source_of(row, &corpus()?);
        let engine = Engine::open(&source).map_err(|e| format!("{slug}: {e}"))?;
        let pcb = engine.design().pcb();
        let pro = source.with_extension("kicad_pro");
        let project = fs::read_to_string(&pro).map_err(|e| format!("{}: {e}", pro.display()))?;
        let file = ProjectFile::load(&project).map_err(|e| format!("{slug}: {e:?}"))?;
        let settings = NetSettings::load(Some(&file), &pcb.legacy);
        let names: Names = pcb.nets.iter().filter(|name| !name.is_empty()).cloned().collect();
        let classes: BTreeMap<_, _> =
            names.iter().filter(|net| !net.starts_with("unconnected-")).map(|net| (net.clone(), settings.effective_net_class(net).name())).collect();
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/router/intent_labels").join(format!("{slug}.toml"));
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let fixture: Fixture = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(count) = sample {
            let excluded = checked_set(fixture.explicit_nets.as_deref().unwrap_or_default(), &classes)?;
            let selected = draw(&classes, &excluded, count, seed);
            println!("{}", serde_json::to_string_pretty(&selected).map_err(|e| e.to_string())?);
            return Ok(selected.len() == count);
        }
        let truth = fixture.coverage(slug, group, &classes)?;
        let unmatched: Vec<_> = settings.label_assignments.keys().filter(|net| !names.contains(*net)).collect();
        println!(
            "{}",
            json!({"board":slug,"split":group,"nonempty":names.len(),"eligible":classes.len(),"covered":truth.len(),"unmatched_assignments":unmatched,"reviewed_by":fixture.reviewed_by})
        );
        if !seen.insert(slug) {
            return Err(format!("duplicate board {slug} in the intent split"));
        }
        ok &= score(&engine, &fixture, truth, &mut totals)?;
    }
    if seen.len() != if split.is_some() { 6 } else { 1 } || totals.is_empty() {
        return Err(format!("incomplete intent evidence, read {seen:?}"));
    }
    if let Some(group) = split {
        ok &= report(group, None, &totals, group == "holdout");
    }
    Ok(ok)
}
