use super::*;
use crate::shell::palette::form;

#[test]
fn the_line_mode_actions_set_free_45_and_90_and_a_line_in_progress_follows_the_new_mode() {
    let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let mode = |s: &State| s.ui.pcbnew.editing_pcb_angle_snap_mode;
    s.run(Action::BoardLineMode90);
    assert_eq!(mode(&s), 2);
    start(&mut s, Kind::Line);
    draw(&mut s).unwrap().points = vec![V2::new(0, 0)];
    let at = V2::new(1000, 300);
    assert_eq!(constrained(draw(&mut s).unwrap(), at, Mods::default()), V2::new(1000, 0), "90 keeps the longer axis");
    assert_eq!(constrained(draw(&mut s).unwrap(), V2::new(300, 1000), Mods::default()), V2::new(0, 1000));
    s.run(Action::BoardLineMode45);
    assert_eq!(mode(&s), 1);
    assert_eq!(constrained(draw(&mut s).unwrap(), V2::new(1000, 900), Mods::default()), V2::new(1000, 1000), "45 allows the diagonal while the line is drawn");
    s.run(Action::BoardLineModeFree);
    assert_eq!(constrained(draw(&mut s).unwrap(), at, Mods::default()), at);
    assert_eq!([Action::BoardLineModeFree, Action::BoardLineMode45, Action::BoardLineMode90].map(|a| s.board_display_checked(a)), [Some(true), Some(false), Some(false)]);
    let next: Vec<i32> = (0..4).map(|_| {
        s.run(Action::BoardLineModeNext);
        mode(&s)
    }).collect();
    assert_eq!(next, [1, 2, 0, 1], "next goes free, 45, 90 and round");
    s.ui.view = View::Footprint;
    assert_eq!(s.ui.footprint_editor.editing_fp_angle_snap_mode, 1, "the footprint editor has its own setting");
    s.run(Action::BoardLineMode90);
    assert_eq!((mode(&s), s.ui.footprint_editor.editing_fp_angle_snap_mode), (1, 2));
}

fn board_state() -> State {
    let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    s.doc.active_layer = s.doc.layers.iter().find(|row| row.name == "F.Silkscreen").unwrap().id;
    s
}

fn drawings(s: &State) -> usize {
    s.engine.as_ref().unwrap().design().pcb().drawings.len()
}

fn click_at(s: &mut State, x: i32, y: i32) {
    draw(s).unwrap().end = V2::new(x * 1_000_000, y * 1_000_000);
    click(s, false);
}

#[test]
fn the_width_keys_change_the_width_of_the_shapes_by_a_step_and_stop_above_the_step() {
    let mut s = board_state();
    start(&mut s, Kind::Line);
    let width = |s: &mut State| {
        let d = match s.tools.active.take() {
            Some(Active::Draw(d)) => d,
            _ => unreachable!("the line tool is active"),
        };
        let width = layer(s, &d).unwrap().1;
        s.tools.active = Some(Active::Draw(d));
        width
    };
    let base = width(&mut s);
    s.run(Action::DrawWidthUp);
    assert_eq!(width(&mut s), base + WIDTH_STEP);
    s.run(Action::DrawWidthDown);
    s.run(Action::DrawWidthDown);
    assert_eq!(width(&mut s), (base - WIDTH_STEP).max(base.min(WIDTH_STEP)));
    for _ in 0..20 {
        s.run(Action::DrawWidthDown);
    }
    assert!(width(&mut s) > 0 && width(&mut s) <= WIDTH_STEP, "the width never goes to zero or below");
}

#[test]
fn a_line_in_progress_ends_on_the_layer_that_became_active_after_its_first_point() {
    let mut s = board_state();
    let layer_of = |s: &State, name: &str| s.doc.layers.iter().find(|row| row.name == name).unwrap().id;
    let (first, second) = (layer_of(&s, "F.Silkscreen"), layer_of(&s, "F.Fab"));
    let before = drawings(&s);
    start(&mut s, Kind::Line);
    click_at(&mut s, 100, 80);
    s.doc.active_layer = second;
    s.layer_changed();
    click_at(&mut s, 110, 80);
    assert_eq!(drawings(&s), before + 1, "the second point commits one segment");
    let found: Vec<PcbLayerId> = s.engine.as_ref().unwrap().design().pcb().drawings.iter().rev().filter_map(|item| if let Drawing::Shape(shape) = item { Some(shape.layer) } else { None }).take(1).collect();
    assert_eq!(found, vec![PcbLayerId(i32::from(second.0))], "the segment is on the layer chosen after the first point");
    assert_ne!(first, second);
}

#[test]
fn delete_last_point_takes_a_line_back_one_segment_and_undoes_its_commit() {
    let mut s = board_state();
    let before = drawings(&s);
    start(&mut s, Kind::Line);
    click_at(&mut s, 100, 80);
    click_at(&mut s, 110, 80);
    click_at(&mut s, 110, 90);
    assert_eq!(drawings(&s), before + 2);
    s.run(Action::DrawDeleteLastPoint);
    assert_eq!(drawings(&s), before + 1);
    assert_eq!(draw(&mut s).unwrap().points, vec![V2::new(110_000_000, 80_000_000)], "the chain continues from the start of the removed segment");
    s.run(Action::DrawDeleteLastPoint);
    assert_eq!(drawings(&s), before);
}

#[test]
fn a_zone_asks_for_its_properties_at_the_first_corner_and_commits_them_with_the_outline_in_one_step() {
    let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    s.doc.active_layer = s.doc.layers.iter().find(|row| row.name == "top_layer").unwrap().id;
    let zones = |s: &State| s.engine.as_ref().unwrap().design().pcb().zones.len();
    let before = zones(&s);
    start(&mut s, Kind::Zone);
    let corner = |s: &mut State, x: i32, y: i32| {
        draw(s).unwrap().end = V2::new(x * 1_000_000, y * 1_000_000);
        click(s, false);
    };
    corner(&mut s, 100, 80);
    let form = s.palette.form.as_mut().expect("the first corner opens the zone dialog");
    assert_eq!((form.dialog.map(|d| d.title), form.creating.is_some()), (Some("Copper Zone Properties"), true));
    form.fill("name", "Shield");
    form.choose("fill_mode", "hatched");
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "OK closes the dialog");
    assert_eq!(zones(&s), before, "nothing is drawn before the outline closes");
    corner(&mut s, 120, 80);
    corner(&mut s, 120, 100);
    corner(&mut s, 100, 100);
    click(&mut s, true);
    assert_eq!(zones(&s), before + 1);
    let zone = s.engine.as_ref().unwrap().design().pcb().zones.last().unwrap().clone();
    assert_eq!((zone.name.as_str(), zone.fill_mode), ("Shield", falcon_engine::pcb::zone::ZoneFillMode::HatchPattern));
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(zones(&s), before, "the zone and its settings are one undo step");
}

#[test]
fn the_footprint_editor_draws_a_rule_area_into_the_open_footprint_without_asking_for_properties() {
    let mut s = board_state();
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    s.canvases[crate::shell::FOOTPRINT].set_viewport([1200.0, 800.0]);
    let document = s.footprint_editor.open.clone().expect("a footprint is open");
    let zones = |s: &State| {
        let engine = s.engine.as_ref().unwrap();
        let doc = engine.design().document(&document).unwrap();
        engine.design().footprint(doc).zones.iter().filter(|zone| zone.is_rule_area).count()
    };
    let before = zones(&s);
    s.run(Action::DrawRuleArea);
    assert!(matches!(s.tools.active, Some(Active::Draw(_))), "the tool starts in the footprint editor");
    for (x, y) in [(-4, -4), (4, -4), (4, 4)] {
        draw(&mut s).unwrap().end = V2::new(x * 1_000_000, y * 1_000_000);
        click(&mut s, false);
    }
    assert!(s.palette.form.is_none(), "no properties dialog opens in the footprint editor");
    draw(&mut s).unwrap().end = V2::new(4_000_000, 4_000_000);
    click(&mut s, true);
    assert_eq!(zones(&s), before + 1, "the rule area is in the footprint");
}

#[test]
fn an_arc_keeps_its_posture_until_it_is_ninety_degrees_wide() {
    let mut d = Draw::new(Kind::Arc);
    d.points = vec![V2::new(0, 0), V2::new(1000, 0)];
    d.end = V2::new(0, -1000);
    follow_arc(&mut d);
    assert!(!d.clockwise && d.locked, "ninety degrees or more locks the posture that is set");
    d.locked = false;
    d.end = V2::new(1000, -300);
    follow_arc(&mut d);
    assert!(!d.locked);
}

#[test]
fn a_bezier_takes_the_start_the_first_control_point_the_end_and_the_mirrored_second_control_point() {
    let points = [V2::new(0, 0), V2::new(100, 200), V2::new(1000, 0)];
    assert_eq!(bezier_geometry(&points[..1], V2::new(50, 50)), Some((points[0], V2::new(50, 50), V2::new(50, 50), V2::new(50, 50))));
    assert_eq!(bezier_geometry(&points[..2], V2::new(900, 10)), Some((points[0], points[1], V2::new(900, 10), V2::new(900, 10))));
    assert_eq!(bezier_geometry(&points, V2::new(1200, 100)), Some((points[0], points[1], points[2], V2::new(800, -100))));
    let curve = bezier_polyline(points[0], points[1], V2::new(800, -100), points[2]);
    assert_eq!((curve.first(), curve.last()), (Some(&points[0]), Some(&points[2])));
}

#[test]
fn constrained_draw_cases() {
    let label = "the_angle_snap_setting_limits_a_line_and_an_arc_and_ctrl_lifts_it";
    let mut line = Draw::new(Kind::Line);
    line.points = vec![V2::new(0, 0)];
    let at = V2::new(1000, 300);
    assert_eq!(constrained(&line, at, Mods::default()), at, "{label}: direct by default");
    line.angle_snap = true;
    assert_eq!(constrained(&line, at, Mods::default()), V2::new(1000, 0), "{label}");
    assert_eq!(constrained(&line, at, Mods { cmd: true, ..Mods::default() }), at, "{label}");
    let mut arc = Draw::new(Kind::Arc);
    arc.angle_snap = true;
    arc.points = vec![V2::new(0, 0)];
    let snapped = constrained(&arc, V2::new(1000, 900), Mods::default());
    assert!((snapped.x - snapped.y).abs() <= 1, "{label}: {snapped:?} is on the 45 degree ray");
    let label = "a_rectangle_keeps_to_the_diagonal_with_ctrl";
    let mut d = Draw::new(Kind::Rectangle);
    d.points = vec![V2::new(0, 0)];
    let mods = Mods { cmd: true, ..Mods::default() };
    assert_eq!(constrained(&d, V2::new(1000, 400), mods), V2::new(1000, 1000), "{label}");
    assert_eq!(constrained(&d, V2::new(1000, 400), Mods::default()), V2::new(1000, 400), "{label}");
}

#[test]
fn the_via_tool_places_a_via_per_click_stays_active_and_one_undo_takes_the_via_back() {
    let mut s = board_state();
    let vias = |s: &State| s.engine.as_ref().unwrap().design().pcb().tracks.iter().filter(|track| matches!(track, falcon_engine::pcb::track::BoardTrack::Via(_))).count();
    let before = vias(&s);
    start(&mut s, Kind::Via);
    click_at(&mut s, 100, 80);
    assert_eq!(vias(&s), before + 1, "a click places a via");
    assert!(matches!(s.tools.active, Some(Active::Draw(_))), "the tool stays for the next via");
    click_at(&mut s, 105, 80);
    assert_eq!(vias(&s), before + 2);
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(vias(&s), before + 1, "one undo step per via");
}

#[test]
fn the_via_tool_takes_allow_drc_violations_from_the_router_settings() {
    let mut s = board_state();
    assert_eq!(via_args(&mut s, V2::ZERO)["allow_drc_violations"], json!(false), "the router starts without it");
    s.engine.as_mut().unwrap().route_step("route.set_settings", &json!({ "mode": "mark_obstacles", "allow_drc_violations": true })).expect("the settings are set");
    assert_eq!(via_args(&mut s, V2::ZERO)["allow_drc_violations"], json!(true));
    s.engine.as_mut().unwrap().route_step("route.set_settings", &json!({ "mode": "shove" })).expect("the mode changes");
    assert_eq!(via_args(&mut s, V2::ZERO)["allow_drc_violations"], json!(false), "the switch counts in mark obstacles mode only");
}

#[test]
fn a_via_on_a_filled_copper_polygon_snaps_to_its_position_only_when_the_polygon_is_small_against_the_via() {
    let mut s = board_state();
    let mm = |value: i32| value * 1_000_000;
    let small = json!({ "layer": "F.Cu", "points": [[mm(60), mm(60)], [mm(61), mm(60)], [mm(60), mm(61)]], "width": 0 });
    let large = json!({ "layer": "F.Cu", "points": [[mm(80), mm(60)], [mm(90), mm(60)], [mm(85), mm(70)]], "width": 0 });
    for polygon in [small, large] {
        s.engine_apply(Call { command: "board.add_polygon".into(), args: polygon }).expect("the polygon is added");
    }
    s.ui.pcbnew.editing_magnetic_graphics = true;
    assert!(grid::via_snap(&s, V2::new(mm(60) + 200_000, mm(60) + 200_000), Mods::default()).is_some(), "a polygon smaller than four vias takes the via");
    assert_eq!(grid::via_snap(&s, V2::new(mm(85), mm(63)), Mods::default()), None, "a large filled polygon does not");
    assert_eq!(grid::via_snap(&s, V2::new(mm(60) + 200_000, mm(60) + 200_000), Mods { shift: true, ..Mods::default() }), None, "Shift lifts the snap");
}

#[test]
fn a_via_beside_the_outline_of_an_unfilled_copper_polygon_snaps_onto_its_nearest_side_and_not_from_inside() {
    let mut s = board_state();
    let mm = |value: i32| value * 1_000_000;
    s.engine_apply(Call { command: "board.add_polygon".into(), args: json!({ "layer": "F.Cu", "points": [[mm(60), mm(60)], [mm(70), mm(60)], [mm(65), mm(70)]], "width": 0 }) }).expect("the polygon is added");
    let id = s.last_added.first().copied().expect("the polygon has an id");
    s.engine_apply(Call { command: "item.set".into(), args: json!({ "id": id.to_string(), "property": "Fill", "value": 0 }) }).expect("the fill is switched off");
    s.ui.pcbnew.editing_magnetic_graphics = true;
    let near = grid::via_snap(&s, V2::new(mm(65), mm(60) + 150_000), Mods::default()).expect("a pointer beside a side snaps onto it");
    assert_eq!(near.y, mm(60), "the via lands on the bottom side of the outline: {near:?}");
    assert_eq!(grid::via_snap(&s, V2::new(mm(65), mm(64)), Mods::default()), None, "inside an unfilled polygon, away from its sides, nothing snaps");
    assert_eq!(grid::via_snap(&s, V2::new(mm(65), mm(60) + 150_000), Mods { shift: true, ..Mods::default() }), None, "Shift lifts the snap");
}

#[test]
fn a_via_clicked_beside_a_track_snaps_onto_it_takes_its_net_and_splits_it() {
    use falcon_engine::geom::seg::Seg;
    use falcon_engine::pcb::track::BoardTrack;
    let mut s = board_state();
    let count = |s: &State| {
        let tracks = &s.engine.as_ref().unwrap().design().pcb().tracks;
        (tracks.iter().filter(|track| matches!(track, BoardTrack::Via(_))).count(), tracks.iter().filter(|track| matches!(track, BoardTrack::Track(_))).count())
    };
    let candidates: Vec<(V2, V2, i32, i32)> = s
        .engine
        .as_ref()
        .unwrap()
        .design()
        .pcb()
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(track) if track.mid.is_none() && (track.end - track.start).euclidean_norm() > 6_000_000 => Some((track.start, track.end, track.width, track.net)),
            _ => None,
        })
        .take(40)
        .collect();
    start(&mut s, Kind::Via);
    let before = count(&s);
    let mut placed = None;
    for (start_at, end_at, width, net) in candidates {
        let middle = V2::new((start_at.x + end_at.x) / 2, (start_at.y + end_at.y) / 2);
        let along = (end_at - start_at).euclidean_norm().max(1) as f64;
        let normal = V2::new((-(end_at.y - start_at.y) as f64 / along * f64::from(width) / 4.0) as i32, ((end_at.x - start_at.x) as f64 / along * f64::from(width) / 4.0) as i32);
        let mouse = middle + normal;
        let point = crate::shell::tools::screen(&s, mouse);
        moved(&mut s, point, Mods::default());
        let at = draw(&mut s).unwrap().end;
        assert!(Seg::new(start_at, end_at).distance(at) <= 1, "the via follows the track: {at:?} beside {start_at:?} {end_at:?}");
        click(&mut s, false);
        if count(&s).0 > before.0 {
            placed = Some((at, net));
            break;
        }
    }
    let (at, net) = placed.expect("a via fits on one of the tracks");
    let after = count(&s);
    assert_eq!(after.1, before.1 + 1, "the track is split at the via");
    let via = s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|track| match track {
        BoardTrack::Via(via) if via.pos == at => Some(via.net),
        _ => None,
    });
    assert_eq!(via, Some(net), "the via takes the net of the track");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(count(&s), before, "one undo step takes the via and the split back");
}

#[test]
fn the_predicates_and_the_handler_agree() {
    let mut s = board_state();
    let kinds = [
        Kind::Line,
        Kind::Rectangle,
        Kind::Circle,
        Kind::Arc,
        Kind::Bezier,
        Kind::Polygon,
        Kind::Zone,
        Kind::RuleArea,
        Kind::ZoneCutout,
        Kind::ZoneSimilar,
        Kind::Text,
        Kind::Barcode,
        Kind::ReferenceImage,
        Kind::TextBox,
        Kind::DimAligned,
        Kind::DimOrthogonal,
        Kind::DimCenter,
        Kind::DimRadial,
        Kind::DimLeader,
        Kind::Via,
        Kind::Point,
        Kind::Table,
        Kind::Characteristics,
        Kind::StackupTable,
        Kind::ImportGraphics,
    ];
    let actions = [Action::DrawArcPosture, Action::DrawWidthUp, Action::DrawWidthDown, Action::DrawCloseOutline, Action::DrawDimensionArrows];
    for kind in kinds {
        start(&mut s, kind);
        let Some(d) = draw(&mut s) else { continue };
        let before = (d.points.clone(), d.inward, d.clockwise, d.locked, d.width);
        for a in actions {
            if crate::shell::palette::disabled(&s, &crate::shell::palette::Target::Command(a)).is_some() {
                s.run(a);
                let d = draw(&mut s).expect("the tool still runs");
                assert_eq!((d.points.clone(), d.inward, d.clockwise, d.locked, d.width), before, "{a:?} must not change a tool that refuses it");
            }
        }
    }
}
