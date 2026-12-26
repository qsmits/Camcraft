//! What an operation page says is what the program does: the feed on the
//! header of a hole kind, the cycle that Auto picks, the levels of a Face, the
//! tolerance of a finish; an edit, a pick and a searched row do not go out of
//! sight without a word; and each value that moves the path has its row.
//! Provenance: our own page law; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::drilling::CycleChoice;
use camcraft_app::operation::{Height, OpParams, OpType};
use camcraft_app::tools::ToolKind;

use super::super::super::op_page::table::{page_of, summary_of};
use super::super::super::op_tabs::{SEC_ACCURACY, SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES};
use super::*;

/// The page of a new operation of `kind` with the first catalog tool of
/// `tool`, after `edit`, with the group `sec` open.
fn of(kind: OpType, tool: ToolKind, sec: usize, edit: impl FnOnce(&mut OpParams)) -> H {
    let mut h = shell_harness();
    h.set_size(TALL);
    h.run_steps(2);
    let s = &mut h.state_mut().state;
    let (name, t) = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == tool).expect("a tool");
    // The feed per tooth needs a stated number of flutes.
    let t = camcraft_app::tools::Tool { flutes: t.flutes.or(Some(2)), ..t };
    if model::find_by_name(&s.world, name).is_none() {
        s.history.execute(&s.world, camcraft_app::commands::AddTool::new(&s.world, name, t).expect("tool"));
    }
    crate::actions::add_operation_with(s, kind.ordinal(), name);
    s.drain_actions();
    h.run_steps(2);
    let s = &mut h.state_mut().state;
    assert_eq!(s.op_ui.params.kind(), kind, "{}", s.status);
    edit(&mut s.op_ui.params);
    show(&mut h, sec);
    h
}

fn show(h: &mut H, sec: usize) {
    let s = &mut h.state_mut().state;
    s.op_groups.show_only(s.op_ui.params.kind(), sec);
    s.op_tab = sec;
    h.run_steps(3);
}

fn says(h: &H, sec: usize) -> String {
    summary_of(&h.state().state, sec)
}

fn hole(entry: f64, floor: f64) -> camcraft_app::drilling::Hole {
    camcraft_app::drilling::Hole { xy: camcraft_app::geo2d::Point2::new(20.0, 20.0), radius: 3.0, entry_z: entry, floor_z: floor, through: false, stepped: false }
}

fn drill(p: &mut OpParams, edit: impl FnOnce(&mut CycleChoice, &mut Vec<camcraft_app::drilling::Hole>, &mut Option<Height>, &mut f64, &mut f64)) {
    let OpParams::Drill { cycle, holes, bottom_z, feed, plunge_feed, .. } = p else { panic!("a drill") };
    edit(cycle, holes, bottom_z, feed, plunge_feed);
}

fn drill_feeds(h: &H) -> (f64, f64) {
    let OpParams::Drill { feed, plunge_feed, .. } = &h.state().state.op_ui.params else { panic!("a drill") };
    (*feed, *plunge_feed)
}

#[test]
fn the_header_of_a_drill_names_the_feed_that_posts() {
    let h = of(OpType::Drill, ToolKind::Drill, SEC_FEEDS, |p| drill(p, |_, _, _, feed, plunge| (*feed, *plunge) = (500.0, 120.0)));
    let s = says(&h, SEC_FEEDS);
    assert!(s.contains("F 120") && !s.contains("500"), "{s}");
}

#[test]
fn the_same_number_typed_again_is_the_feed_of_both() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_FEEDS, |p| drill(p, |_, _, _, feed, plunge| (*feed, *plunge) = (500.0, 120.0)));
    let f = h.get_by_role_and_label(Role::SpinButton, "Feed");
    f.focus();
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(drill_feeds(&h), (500.0, 120.0), "a look into the field writes nothing");
    let f = h.get_by_role_and_label(Role::SpinButton, "Feed");
    f.focus();
    f.type_text("120");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(drill_feeds(&h), (120.0, 120.0));
}

#[test]
fn the_feed_per_tooth_of_a_drill_writes_both_feeds() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_FEEDS, |_| {});
    let was = drill_feeds(&h).1;
    let row = h.get_by_role_and_label(Role::SpinButton, "Plunge fz");
    row.focus();
    row.type_text("0.05");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let (feed, plunge) = drill_feeds(&h);
    assert!(plunge > 0.0 && plunge != was && feed == plunge, "feed {feed}, plunge feed {plunge}");
}

#[test]
fn a_tap_shows_the_feed_of_its_pitch_and_no_field_that_posts_nothing() {
    for cycle in [CycleChoice::Tap, CycleChoice::FloatingTap, CycleChoice::ChipBreakTap, CycleChoice::Auto] {
        let h = of(OpType::Drill, ToolKind::Tap, SEC_FEEDS, |p| drill(p, |c, _, _, feed, plunge| (*c, *feed, *plunge) = (cycle, 777.0, 777.0)));
        let s = &h.state().state;
        let t = model::find_by_name(&s.world, &s.op_ui.tool).and_then(|e| model::tool_of(&s.world, &e)).expect("the tap");
        let derived = camcraft_app::units::feed(t.pitch * t.rpm, s.units());
        let head = says(&h, SEC_FEEDS);
        assert!(head.contains(&derived) && !head.contains("777"), "{cycle:?}: {head}, not {derived}");
        assert!(h.query_by_role_and_label(Role::SpinButton, "Feed").is_none(), "{cycle:?}: a field that posts nothing");
        assert!(h.query_by_label_contains(&derived).is_some() && h.query_by_label_contains("pitch").is_some(), "{cycle:?}: the page names {derived} and its source");
    }
}

#[test]
fn the_cycle_that_auto_names_counts_to_the_stated_bottom() {
    // A mouth and a floor 3 mm apart, and a Bottom 12 mm down: a drill of
    // 4 mm pecks there (Generate counts to the Bottom).
    let mut d = 0.0;
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_PASSES, |_| {});
    let s = &mut h.state_mut().state;
    if let Some(t) = model::find_by_name(&s.world, &s.op_ui.tool).and_then(|e| model::tool_of(&s.world, &e)) {
        d = t.diameter;
    }
    let top = camcraft_app::setup_stock::effective_stock_aabb(&s.world, None).expect("stock").max.z;
    drill(&mut s.op_ui.params, |c, holes, bottom, _, _| {
        *c = CycleChoice::Auto;
        *holes = vec![hole(top, top - 0.75 * d)];
        *bottom = None;
    });
    h.run_steps(2);
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("Auto: Drill"), "{s}");
    drill(&mut h.state_mut().state.op_ui.params, |_, _, bottom, _, _| *bottom = Some(Height::fixed(top - 3.0 * d)));
    h.run_steps(2);
    let s = says(&h, SEC_PASSES);
    assert!(s.to_lowercase().contains("peck") || s.contains("Chip"), "{s}");
    assert!(h.query_by_label_contains("Auto -> Drill for this tool").is_none(), "the note names the same cycle");
    // Holes that get different cycles are not one word.
    drill(&mut h.state_mut().state.op_ui.params, |_, holes, bottom, _, _| {
        *holes = vec![hole(top, top - 0.75 * d), hole(top, top - 3.0 * d)];
        *bottom = None;
    });
    h.run_steps(2);
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("each hole"), "{s}");
    // Uncut stock over a mouth counts as depth too.
    drill(&mut h.state_mut().state.op_ui.params, |_, holes, _, _, _| *holes = vec![hole(top - 2.0 * d, top - 2.75 * d)]);
    h.run_steps(2);
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("each hole"), "{s}");
}

#[test]
fn a_chip_break_tap_asks_for_its_peck() {
    let h = of(OpType::Drill, ToolKind::Tap, SEC_PASSES, |p| {
        let OpParams::Drill { cycle, peck, .. } = p else { panic!("a drill") };
        (*cycle, *peck) = (CycleChoice::ChipBreakTap, 0.0);
    });
    assert!(h.query_by_role_and_label(Role::CheckBox, "Auto").is_none(), "Generate refuses an automatic peck of this cycle");
    assert!(h.query_by_label_contains("by the cycle").is_none());
    assert!(h.query_by_role_and_label(Role::SpinButton, "Peck depth").is_some(), "the field to type it in");
}

#[test]
fn the_header_of_a_face_counts_its_steps_without_a_top() {
    let h = of(OpType::Face, ToolKind::EndMill, SEC_HEIGHTS, |p| {
        let OpParams::Face { top_z, stepdown, .. } = p else { panic!("a face") };
        (*top_z, *stepdown) = (None, Some(2.0));
    });
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("levels of 2") && !s.contains("one level"), "{s}");
}

#[test]
fn the_page_of_a_face_names_its_automatic_corners() {
    let h = of(OpType::Face, ToolKind::EndMill, SEC_GEO, |_| {});
    assert!(h.query_all_by_label_contains("corner").count() >= 2, "the start and the exit name their corner in sight");
}

#[test]
fn a_finish_without_a_tolerance_names_none() {
    let mut h = of(OpType::Finish3D, ToolKind::BallNose, SEC_ACCURACY, |p| {
        let OpParams::Finish3D { chord_tolerance, .. } = p else { panic!("a finish") };
        *chord_tolerance = Some(0.02);
    });
    assert!(says(&h, SEC_ACCURACY).contains("0.02"));
    if let OpParams::Finish3D { pattern, .. } = &mut h.state_mut().state.op_ui.params {
        *pattern = camcraft_app::finishing3d::FinishPattern::Pencil;
    }
    h.run_steps(2);
    let s = says(&h, SEC_ACCURACY);
    assert!(!s.contains("0.02"), "{s}");
}

#[test]
fn a_searched_row_opens_its_group_again_after_a_fold() {
    let mut h = page(TALL, &[SEC_HEIGHTS]);
    let field = super::super::super::panes::op_field_search::FieldRef { label: "Stepdown", section: SEC_HEIGHTS };
    super::super::super::panes::op_field_search::open_section(&mut h.state_mut().state, field);
    h.run_steps(2);
    h.state_mut().state.op_groups.set_open(OpType::Contour, SEC_HEIGHTS, false);
    h.run_steps(2);
    assert_eq!(open(&h), [0_usize; 0]);
    super::super::super::panes::op_field_search::open_section(&mut h.state_mut().state, field);
    h.run_steps(2);
    assert_eq!(open(&h), [SEC_HEIGHTS]);
}

/// The header of the group `sec` of the open page.
fn header<'a>(h: &'a H, sec: usize) -> egui_kittest::Node<'a> {
    let kind = h.state().state.op_ui.params.kind();
    let name = page_of(kind).and_then(|p| p.group(sec)).expect("the group").id.name();
    h.get_by_role_and_label(Role::Button, name)
}

#[test]
fn a_folded_group_says_that_it_holds_an_edit() {
    let mut h = page(TALL, &[SEC_FEEDS]);
    let s = &mut h.state_mut().state;
    if let OpParams::Contour { feed, .. } = &mut s.op_ui.params {
        *feed += 1.0;
    }
    h.run_steps(2);
    header(&h, SEC_FEEDS).click();
    h.run_steps(3);
    assert_eq!(open(&h), [0_usize; 0], "the click folds it");
    let said = |h: &H, sec: usize| header(h, sec).accesskit_node().description().unwrap_or_default();
    assert!(said(&h, SEC_FEEDS).contains("1 not applied"), "{}", said(&h, SEC_FEEDS));
    assert!(!said(&h, SEC_PASSES).contains("not applied"), "{}", said(&h, SEC_PASSES));
}

#[test]
fn a_fold_that_ends_a_pick_says_so() {
    use crate::start_exit_pick::{StartExitRole, arm};
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_GEO, |_| {});
    crate::hole_pick::arm(&mut h.state_mut().state);
    h.run_steps(2);
    assert!(h.state().state.op_ui.picks.holes);
    header(&h, SEC_GEO).click();
    h.run_steps(3);
    let s = &h.state().state;
    assert!(!s.op_ui.picks.holes);
    assert!(s.status.contains("The pick of holes ended"), "{}", s.status);

    let mut h = page(TALL, &[SEC_LEADS]);
    arm(&mut h.state_mut().state, StartExitRole::Start);
    h.run_steps(2);
    header(&h, SEC_LEADS).click();
    h.run_steps(3);
    let s = &h.state().state;
    assert!(s.op_ui.start_exit_pick.is_none());
    assert!(s.status.contains("ended"), "{}", s.status);
}

#[test]
fn a_typed_point_ends_the_pick_of_its_row() {
    use crate::start_exit_pick::{StartExitRole, arm};
    let mut h = page(TALL, &[SEC_LEADS]);
    arm(&mut h.state_mut().state, StartExitRole::Start);
    h.run_steps(2);
    h.get_all_by_label("Type X Y").next().expect("the start's").click();
    h.run_steps(3);
    assert!(h.state().state.op_ui.start_exit_pick.is_none(), "a click in the view would move the typed point");
}

#[test]
fn the_way_back_to_automatic_does_not_lie_over_the_number() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_PASSES, |p| {
        let OpParams::Drill { peck, .. } = p else { panic!("a drill") };
        *peck = 2.5;
    });
    h.run_steps(2);
    let (field, auto) = (h.get_by_role_and_label(Role::SpinButton, "Peck depth").rect(), h.get_by_role_and_label(Role::CheckBox, "Auto").rect());
    let both = field.intersect(auto);
    assert!(both.width() <= 0.0 || both.height() <= 0.0, "the field {field:?} and Auto {auto:?}");
}

/// Each value that moves the path has its row, with the words of the table.
#[test]
fn the_values_that_had_no_row_have_one() {
    let field = |h: &H, l: &str| h.query_by_role_and_label(Role::SpinButton, l).is_some();
    let mut h = of(OpType::Finish3D, ToolKind::BallNose, SEC_PASSES, |_| {});
    assert!(field(&h, "Stock to leave"), "3D Finish");
    show(&mut h, SEC_GEO);
    let starts = |h: &H| h.query_all_by_label("Type X Y").count();
    assert_eq!(starts(&h), 2, "3D Finish");
    let h = of(OpType::Pocket3D, ToolKind::EndMill, SEC_LEADS, |_| {});
    assert_eq!(starts(&h), 2, "3D Pocket");
    let kind = OpType::Deburr;
    let sec = if super::super::super::op_tabs::has_section(kind, SEC_LEADS) { SEC_LEADS } else { SEC_GEO };
    let h = of(kind, ToolKind::Taper, sec, |_| {});
    assert_eq!(starts(&h), 2, "Deburr");
    let h = of(OpType::Slot, ToolKind::EndMill, SEC_HEIGHTS, |_| {});
    assert!(h.query_by_label_contains("Hop below clearance").is_some(), "Slot");
}

/// Every painted text of the last frame with its rect.
fn texts(h: &H) -> Vec<(String, egui::Rect)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()))),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|s| walk(&s.shape, &mut out));
    out
}

/// The number, or the automatic value, stands half way up its field, and a
/// number starts at the left of it. Gives what does not.
fn uneven(h: &H, what: &str) -> (usize, Vec<String>) {
    let (mut seen, mut bad) = (0, Vec::new());
    let texts = texts(h);
    let page = h.get_by_role_and_label(Role::Pane, "Properties").rect();
    for (role, left) in [(Role::SpinButton, true), (Role::CheckBox, false)] {
        for n in h.query_all_by_role(role) {
            let field = n.rect();
            let Some((text, at)) = texts.iter().find(|(t, r)| !t.is_empty() && page.contains(r.center()) && field.contains(r.center())) else { continue };
            seen += 1;
            let up = at.center().y - field.center().y;
            if up.abs() > 1.0 {
                bad.push(format!("{what}: '{text}' is {up:.1} px off the middle of {field:?}"));
            }
            if left && at.left() - field.left() > 12.0 {
                bad.push(format!("{what}: '{text}' starts {:.1} px from the left", at.left() - field.left()));
            }
        }
    }
    (seen, bad)
}

#[test]
fn a_number_stands_half_way_up_its_field_and_at_the_left() {
    let pages = [
        ("Contour, Tool", of(OpType::Contour, ToolKind::EndMill, SEC_FEEDS, |_| {})),
        ("Contour, Heights", of(OpType::Contour, ToolKind::EndMill, SEC_HEIGHTS, |_| {})),
        ("Drill, Passes", of(OpType::Drill, ToolKind::Drill, SEC_PASSES, |_| {})),
        ("3D Finish, Passes", of(OpType::Finish3D, ToolKind::BallNose, SEC_PASSES, |_| {})),
    ];
    let mut bad = Vec::new();
    for (what, h) in &pages {
        let (seen, faults) = uneven(h, what);
        assert!(seen >= 2, "{what}: {seen} fields read");
        bad.extend(faults);
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn the_fields_of_the_cutting_data_end_with_the_others() {
    let h = of(OpType::Contour, ToolKind::EndMill, SEC_FEEDS, |_| {});
    let right = |label: &str| h.get_by_role_and_label(Role::SpinButton, label).rect().right();
    let feed = right("Feed");
    for label in ["Feed per tooth (fz)", "Plunge fz"] {
        assert!((right(label) - feed).abs() < 2.0, "{label} ends at {}, Feed at {feed}", right(label));
    }
    let switch = h.get_by_role_and_label(Role::Button, "rpm").rect();
    assert!(right("Spindle speed") <= switch.left() && (switch.right() - feed).abs() < 5.0, "the speed ends at {}, its switch is {switch:?}, Feed ends at {feed}", right("Spindle speed"));
}

#[test]
fn a_typed_x_of_a_picked_point_drops_its_z() {
    use camcraft_app::geo2d::Point2;
    use camcraft_app::path_picks::PathPick;
    for (kind, tool, sec) in [(OpType::Finish3D, ToolKind::BallNose, SEC_GEO), (OpType::Deburr, ToolKind::Taper, SEC_GEO)] {
        let mut h = of(kind, tool, sec, |p| {
            let picks = p.path_picks_mut().expect("picks");
            picks.start = vec![PathPick { xy: Point2::new(6.0, 0.0), z: Some(4.0) }];
        });
        let start = |h: &H| h.state().state.op_ui.params.path_picks().start.first().copied().expect("the start");
        if h.query_by_role_and_label(Role::SpinButton, "Start X").is_none() {
            show(&mut h, SEC_LEADS);
        }
        assert!(h.query_by_label_contains("picked at Z 4").is_some(), "{kind:?}: the Z that chooses the corner is in sight");
        assert_eq!(start(&h).z, Some(4.0), "{kind:?}: a look keeps it");
        let f = h.get_by_role_and_label(Role::SpinButton, "Start X");
        f.focus();
        f.type_text("2");
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!((start(&h).xy, start(&h).z), (Point2::new(2.0, 0.0), None), "{kind:?}");
        assert!(h.query_by_label_contains("picked at Z").is_none(), "{kind:?}");
    }
}

#[test]
fn a_feed_that_a_tap_does_not_read_never_stops_apply() {
    let mut h = of(OpType::Drill, ToolKind::Tap, SEC_PASSES, |_| {});
    let was = drill_feeds(&h);
    drill(&mut h.state_mut().state.op_ui.params, |c, _, _, feed, plunge| (*c, *feed, *plunge) = (CycleChoice::Drill, 0.0, 0.0));
    h.run_steps(2);
    assert_eq!(drill_feeds(&h), (0.0, 0.0), "a drill cycle shows the field, and it keeps what was typed");
    drill(&mut h.state_mut().state.op_ui.params, |c, _, _, _, _| *c = CycleChoice::Tap);
    h.run_steps(2);
    assert_eq!(drill_feeds(&h), was);
}

#[test]
fn a_fold_ends_a_pick_with_its_line_when_another_group_is_open() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_GEO, |_| {});
    h.state_mut().state.op_groups.set_open(OpType::Drill, SEC_PASSES, true);
    crate::hole_pick::arm(&mut h.state_mut().state);
    h.run_steps(3);
    assert!(h.state().state.op_ui.picks.holes);
    header(&h, SEC_GEO).click();
    h.run_steps(3);
    let s = &h.state().state;
    assert!(!s.op_ui.picks.holes && s.op_groups.is_open(OpType::Drill, SEC_PASSES));
    assert!(s.status.contains("The pick of holes ended"), "{}", s.status);

    // The fold of the boundary rows, inside the group.
    let mut h = page(TALL, &[SEC_GEO]);
    h.state_mut().state.op_ui.area.offset = 1.0;
    h.run_steps(3);
    crate::pick_collectors::arm_boundary(&mut h.state_mut().state, crate::state::BoundaryPick::Include);
    h.run_steps(3);
    assert!(h.state().state.boundary_pick.is_some(), "{}", h.state().state.status);
    h.get_by_label("Boundary").click();
    h.run_steps(3);
    let s = &h.state().state;
    assert!(s.boundary_pick.is_none());
    assert!(s.status.contains("The pick of a boundary ended"), "{}", s.status);
}

#[test]
fn the_header_of_a_waterline_names_its_stated_stepdown() {
    let mut h = of(OpType::Finish3D, ToolKind::BallNose, SEC_PASSES, |p| {
        let OpParams::Finish3D { pattern, stepdown, .. } = p else { panic!("a finish") };
        (*pattern, *stepdown) = (camcraft_app::finishing3d::FinishPattern::Waterline, Some(2.0));
    });
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("levels of 2") && !s.contains("levels from the cusp"), "{s}");
    if let OpParams::Finish3D { stepdown, .. } = &mut h.state_mut().state.op_ui.params {
        *stepdown = None;
    }
    assert!(says(&h, SEC_PASSES).contains("levels from the cusp"));
}

#[test]
fn a_refusal_folds_no_group_that_holds_an_edit() {
    let mut h = page(TALL, &[SEC_FEEDS, SEC_LEADS, SEC_PASSES]);
    let s = &mut h.state_mut().state;
    if let OpParams::Contour { feed, .. } = &mut s.op_ui.params {
        *feed += 1.0;
    }
    h.run_steps(2);
    h.state_mut().state.show_refused(SEC_HEIGHTS);
    h.run_steps(2);
    let mut now = open(&h);
    now.sort_unstable();
    let mut want = [SEC_HEIGHTS, SEC_FEEDS];
    want.sort_unstable();
    assert_eq!(now, want, "the refused one opens, the edited one stays, the others fold");
}

#[test]
fn the_same_feed_per_tooth_typed_again_writes_both_feeds() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_FEEDS, |p| drill(p, |_, _, _, feed, plunge| (*feed, *plunge) = (300.0, 100.0)));
    let s = &h.state().state;
    let t = model::find_by_name(&s.world, &s.op_ui.tool).and_then(|e| model::tool_of(&s.world, &e)).expect("the drill");
    // A feed whose feed per tooth reads whole.
    let plunge = 0.05 * t.rpm * f64::from(t.flutes.expect("flutes"));
    drill(&mut h.state_mut().state.op_ui.params, |_, _, _, _, p| *p = plunge);
    h.run_steps(2);
    let f = h.get_by_role_and_label(Role::SpinButton, "Plunge fz");
    f.focus();
    f.type_text("0.050");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(drill_feeds(&h), (plunge, plunge));
}

#[test]
fn auto_with_a_spot_names_no_depth() {
    let h = of(OpType::Drill, ToolKind::Taper, SEC_PASSES, |p| drill(p, |c, holes, _, _, _| (*c, *holes) = (CycleChoice::Auto, vec![hole(10.0, 0.0)])));
    assert!(h.query_by_label_contains("Auto -> Spot for this tool").is_some(), "{}", says(&h, SEC_PASSES));
    assert!(h.query_by_label_contains("a depth of").is_none(), "a spot does not go to the end of the hole");
}
