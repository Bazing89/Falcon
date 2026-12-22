use rune::TextEdit;

use super::keymap::Action;
use super::palette::{self, Target};
use super::{State, View};

const QUERIES: [(View, &str, Option<Action>); 30] = [
    (View::Schematic, "assign footprints", Some(Action::AssignFootprints)),
    (View::Schematic, "annotate", Some(Action::Annotate)),
    (View::Schematic, "erc", Some(Action::RunErc)),
    (View::Schematic, "electrical rules", Some(Action::RunErc)),
    (View::Schematic, "place symbol", Some(Action::PlaceSymbol)),
    (View::Schematic, "add symbol", Some(Action::PlaceSymbol)),
    (View::Schematic, "wire", Some(Action::DrawWires)),
    (View::Schematic, "rotate", Some(Action::Rotate)),
    (View::Schematic, "netlist", Some(Action::ExportNetlist)),
    (View::Schematic, "bill of materials", None),
    (View::Schematic, "properties", None),
    (View::Board, "update pcb", None),
    (View::Board, "route", None),
    (View::Board, "drc", Some(Action::RunDrc)),
    (View::Board, "design rules", None),
    (View::Board, "plot", Some(Action::Plot)),
    (View::Board, "gerber", None),
    (View::Board, "drill", Some(Action::GenerateDrill)),
    (View::Board, "fill zones", None),
    (View::Board, "move", Some(Action::Move)),
    (View::Board, "board setup", Some(Action::BoardSetup)),
    (View::Board, "3d", None),
    (View::Board, "step", Some(Action::ExportStep)),
    (View::Board, "find", Some(Action::Find)),
    (View::Board, "delete", Some(Action::Delete)),
    (View::Board, "undo", Some(Action::Undo)),
    (View::Board, "save", Some(Action::Save)),
    (View::Board, "zoom fit", None),
    (View::Board, "open project", Some(Action::OpenProject)),
    (View::Board, "new project", Some(Action::NewProject)),
];

fn first(s: &mut State, view: View, query: &str) -> palette::Hit {
    s.set_view(view);
    s.ui.palette_open = true;
    s.ui.query = TextEdit::new(query);
    palette::hits(s).into_iter().next().unwrap_or_else(|| panic!("{query:?} finds nothing"))
}

#[test]
fn the_thirty_common_queries_rank_the_tool_a_person_wants_first_and_never_an_engine_form() {
    let mut s = State::blank();
    let mut wrong = Vec::new();
    for (view, query, wanted) in QUERIES {
        let hit = first(&mut s, view, query);
        let fine = match (wanted, &hit.target) {
            (Some(action), Target::Command(got)) => *got == action,
            (None, Target::Command(_)) => true,
            _ => false,
        };
        if !fine {
            wrong.push(format!("{view:?} {query:?}: {:?} {:?} ({})", hit.target, hit.label, hit.meta));
        }
    }
    assert!(wrong.is_empty(), "first rows that a person does not want:\n{}", wrong.join("\n"));
}

#[test]
fn an_engine_command_stays_reachable_after_the_human_commands_and_names_no_engine_identifier() {
    let mut s = State::blank();
    s.set_view(View::Schematic);
    s.ui.palette_open = true;
    s.ui.query = TextEdit::new(">assign footprints");
    let hits = palette::hits(&s);
    let engine = hits.iter().position(|hit| matches!(hit.target, Target::Engine(_))).expect("the engine command is still listed under >");
    let human = hits.iter().rposition(|hit| matches!(hit.target, Target::Command(_))).expect("a human command matches");
    assert!(human < engine, "{:?}", hits.iter().map(|hit| &hit.label).collect::<Vec<_>>());
    assert!(hits.iter().all(|hit| !hit.meta.contains("symbol.") && !hit.meta.contains("eeschema.")), "{:?}", hits.iter().map(|hit| &hit.meta).collect::<Vec<_>>());
}

#[test]
fn kicad_words_reach_the_command_a_kicad_user_means() {
    let mut s = State::blank();
    let cases: [(View, &str, Target); 10] = [
        (View::Board, "Design Rules Checker", Target::Command(Action::RunDrc)),
        (View::Board, "Fill All Zones", Target::Command(Action::Command("pcbnew.ZoneFiller.zoneFillAll"))),
        (View::Board, "Update PCB from Schematic", Target::Command(Action::UpdatePcbFromSchematic)),
        (View::Schematic, "Pcbnew", Target::Command(Action::ViewBoard)),
        (View::Board, "Footprint Position File", Target::Command(Action::GeneratePosition)),
        (View::Board, "Gerber Viewer", Target::Command(Action::ViewGerber)),
        (View::Schematic, "CvPcb", Target::Command(Action::AssignFootprints)),
        (View::Schematic, "Electrical Rules Checker", Target::Command(Action::RunErc)),
        (View::Board, "3D Viewer", Target::Command(Action::View3d)),
        (View::Board, "Eeschema", Target::Command(Action::ViewSchematic)),
    ];
    for (view, query, wanted) in cases {
        let hit = first(&mut s, view, query);
        assert_eq!(hit.target, wanted, "{query:?} reached {:?} ({})", hit.target, hit.label);
    }
}

#[test]
fn a_typed_key_finds_the_command_bound_to_it_in_either_keymap() {
    let mut s = State::blank();
    s.keymap = super::keymap::Keymap::with_hotkeys(super::keymap::Preset::Falcon, None);
    let hit = first(&mut s, View::Board, "mod+shift+f");
    assert_eq!(hit.target, Target::Command(Action::ImportGraphics), "{:?}", hit.label);
    assert!(hit.meta.starts_with("Key "), "{}", hit.meta);
    let hit = first(&mut s, View::Board, "cmd+b");
    assert_eq!(hit.target, Target::Command(Action::Command("pcbnew.ZoneFiller.zoneUnfillAll")), "{:?}", hit.label);
    let bare = first(&mut s, View::Board, "x");
    assert!(!bare.meta.starts_with("Key "), "bare x forced a key hit first: {} {:?}", bare.meta, bare.label);
    let mac = rune::KeyPlatform::current() == rune::KeyPlatform::Mac;
    let redo = first(&mut s, View::Board, if mac { "⌘⇧Z" } else { "ctrl+y" });
    assert_eq!(redo.target, Target::Command(Action::Redo), "{:?} {}", redo.label, redo.meta);
    assert_eq!(redo.disabled, Some("Open a project first."));
    assert_eq!(redo.meta, "Open a project first.");
    let hierarchy = first(&mut s, View::Schematic, "mod+h");
    assert_eq!(hierarchy.target, Target::Command(Action::ToggleHierarchy));
    assert!(hierarchy.meta.starts_with("KiCad key "), "{}", hierarchy.meta);
    let dir = crate::test_ref::scratch("palette-key-user");
    std::fs::create_dir_all(&dir).unwrap();
    let stored = if mac { "Cmd+Option+9" } else { "Ctrl+Alt+9" };
    std::fs::write(dir.join("user.hotkeys"), format!("pcbnew.InteractiveDrawing.placeImportedGraphics\t{stored}\t\n")).unwrap();
    s.keymap = super::keymap::Keymap::in_settings_dir(super::keymap::Preset::Falcon, Some(&dir));
    let yours = first(&mut s, View::Board, "mod+alt+9");
    assert_eq!(yours.target, Target::Command(Action::ImportGraphics), "{:?}", yours.label);
    assert!(yours.meta.starts_with("Your key "), "{}", yours.meta);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hotkey_differences_list_is_the_difference_of_the_two_tables() {
    let keymap = super::keymap::Keymap::in_settings_dir(super::keymap::Preset::Falcon, None);
    let rows = super::keymap::differing(&keymap);
    let listed: std::collections::HashSet<&str> = rows.iter().map(|row| row.id).collect();
    let mac = rune::KeyPlatform::current() == rune::KeyPlatform::Mac;
    assert!(listed.contains(&"eeschema.EditorTool.showHierarchy"));
    assert_eq!(listed.contains(&"common.Control.zoomFitScreen"), !mac);
    for row in &rows {
        let documented = super::keymap::differs::DIFFERENCES.iter().find(|(id, _)| mac && *id == row.id);
        assert_eq!(row.reason, documented.map_or("", |(_, reason)| *reason), "{}", row.id);
    }
    assert!(!listed.contains(&"common.Interactive.find"));
    assert!(!listed.contains(&"common.Control.save"));
}

