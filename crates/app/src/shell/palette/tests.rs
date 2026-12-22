use rune::TextEdit;

use super::super::keymap::Action;
use super::super::{State, View};
use super::{COMMANDS, Dialog, Target, fuzzy, hits};

fn finds(s: &mut State, label: &str, target: &Target) -> bool {
    s.ui.query = TextEdit::new(&format!(">{label}"));
    hits(s).iter().any(|h| h.target == *target)
}

#[test]
fn every_command_and_handled_action_is_reachable() {
    let mut s = State::blank();
    let rows: Vec<(String, Target)> = s.keymap.binds.iter().map(|b| (b.name.clone(), Target::Command(b.action))).collect();
    assert!(!finds(&mut s, "board.inject_marker", &Target::Engine("board.inject_marker")));
    let commands = COMMANDS
        .iter()
        .filter(|def| def.name != "board.inject_marker" && Dialog::of_command(def.name).is_none())
        .flat_map(|def| [(def.title.to_owned(), Target::Engine(def.name)), (def.name.to_owned(), Target::Engine(def.name))]);
    for dialog in crate::dialogs::pcb::DIALOGS {
        let by_properties = COMMANDS.iter().any(|def| def.name == dialog.command && def.kicad_actions.contains(&"pcbnew.InteractiveEdit.properties"));
        let by_query = falcon_engine::core::find_query(dialog.command).is_some() && s.keymap.binds.iter().any(|b| b.id == "pcbnew.InteractiveSelection.FilterSelection");
        let by_action = COMMANDS.iter().any(|def| def.name == dialog.command && def.kicad_actions.iter().any(|id| s.keymap.binds.iter().any(|b| b.id == *id)));
        assert!(by_properties || by_query || by_action || s.keymap.binds.iter().any(|b| b.command == Some(dialog.command)), "{} has no action row", dialog.title);
    }
    let sheet = crate::test_ref::scratch("palette-sheet").join("palette-sheet.kicad_wks");
    std::fs::write(&sheet, falcon_engine::project::drawing_sheet::DEFAULT_DRAWING_SHEET).expect("the drawing sheet is written");
    let mut editing_sheet = State::blank();
    crate::shell::drawing_sheet_editor::open(&mut editing_sheet, &sheet).expect("the drawing sheet opens");
    let _ = std::fs::remove_file(&sheet);
    let views = [(View::Board, false), (View::Schematic, false), (View::Symbol, false), (View::Gerber, false), (View::Board3d, false), (View::Board, true)];
    for (label, target) in rows.into_iter().chain(commands) {
        s.ui.ai = target != Target::Command(Action::TurnAiOn);
        let label = crate::shell::chrome::ellipsis(&label);
        let reached = views.into_iter().any(|(view, manager)| {
            s.ui.view = view;
            s.manager.shown = manager;
            finds(&mut s, &label, &target)
        });
        assert!(reached || finds(&mut editing_sheet, &label, &target), "{label} is not reachable from the palette");
    }
}

#[test]
fn a_row_of_the_area_replaces_a_row_of_every_area_with_the_same_name() {
    let mut s = State::blank();
    s.ui.query = TextEdit::new("calculator tools");
    let calculators = |s: &State| hits(s).into_iter().filter(|h| h.label.rsplit(super::menubar::STEP).next() == Some("Calculator Tools")).map(|h| h.target).collect::<Vec<_>>();
    s.manager.shown = true;
    assert_eq!(calculators(&s), [Target::Command(Action::ManagerCalculator)]);
    s.manager.shown = false;
    assert_eq!(calculators(&s), [Target::Command(Action::ShowCalculator)]);
}

#[test]
#[ignore = "release: a wall-clock bound for an idle machine: run it alone"]
fn every_typed_letter_on_the_largest_bench_board_finds_its_rows_well_inside_a_frame() {
    let source = crate::test_ref::reference("kicad/demos/jetson-agx-thor-baseboard");
    let dir = crate::test_ref::scratch("palette-speed");
    for entry in std::fs::read_dir(source).unwrap().flatten().filter(|entry| entry.path().is_file() && !entry.file_name().to_string_lossy().starts_with('~')) {
        std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(&dir.join("jetson-agx-thor-baseboard.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.ui.palette_open = true;
    let mut slow = Vec::new();
    for query in ["a", "r", "g", "as", "rule area", "repeat layout", "@u", "#g"] {
        s.ui.query = TextEdit::new(query);
        assert!(!hits(&s).is_empty(), "{query:?} finds nothing");
        let fastest = (0..5).map(|_| {
            let started = std::time::Instant::now();
            std::hint::black_box(hits(&s));
            started.elapsed().as_secs_f64() * 1000.0
        });
        let fastest = fastest.fold(f64::MAX, f64::min);
        if fastest > 4.0 {
            slow.push(format!("{query:?} {fastest:.1} ms"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(slow.is_empty(), "queries that take most of a frame: {slow:?}");
}

#[test]
fn the_ascii_path_of_the_search_scores_and_marks_exactly_as_the_general_path_does() {
    let s = State::blank();
    let mut candidates: Vec<String> = s.keymap.binds.iter().map(|b| b.name.clone()).collect();
    candidates.extend(COMMANDS.iter().flat_map(|def| [def.title.to_owned(), def.name.to_owned()]));
    candidates.extend(["R12 100nF", "GND", "/CSI0/CLK_P", "Rotate \u{b0}", "\u{c9}diter"].map(str::to_owned));
    for query in ["a", "r", "ro", "rot", "pl sy", "gnd", "ERC", "nxcl", "necl", "lay", "x", "\u{e9}d", "12 1"] {
        let fast = super::prepared(query);
        let general = super::Query { chars: fast.chars.clone(), ascii: None };
        for candidate in &candidates {
            let (mut a, mut b) = (Vec::new(), Vec::new());
            let one = super::fuzzy_with(&fast, candidate, Some(&mut a));
            let two = super::fuzzy_with(&general, candidate, Some(&mut b));
            assert_eq!((one, one.map(|_| a)), (two, two.map(|_| b)), "{query:?} against {candidate:?}");
        }
    }
}

#[test]
fn subsequence_takes_word_starts_and_runs_only() {
    assert!(fuzzy("lay", "Switch between Falcon and KiCad keys").is_none());
    assert!(fuzzy("necl", "Next copper layer").is_some());
    assert!(fuzzy("nxcl", "Next copper layer").is_none());
    assert_eq!(fuzzy("lay", "Next copper layer").map(|h| h.1), Some(vec![12, 13, 14]));
}
