//! #2238. The open page shares the folded lines and their camera targets.
//! Gate map: covers ui::egui_app::op_page and issues_card::checks_cache.
//! Provenance: CamCraft's frame cost rule and the generated Contour fixture.

use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::planner_choice::{planner_choice, set_planner_choice};
use camcraft_app::schema::Toolpath;
use camcraft_app::verify::Warning;
use camcraft_app::{model, session_files, testkit};

use super::{State, details_of, status_text};

const OP: &str = "Contour1";

fn document() -> State {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state
}

/// The page and the Details button can ask twice in the same frame.
fn builds(state: &State, target: &str) -> u32 {
    let (_, costs) = crate::frame_cost::record(|| {
        let _ = status_text(state, target);
        let _ = status_text(state, target);
    });
    costs.iter().filter(|c| c.name == "op/details.build").map(|c| c.count).sum()
}

fn changed(mut state: State, edit: impl FnOnce(&mut State)) {
    assert_eq!(builds(&state, OP), 1);
    assert_eq!(builds(&state, OP), 0);
    edit(&mut state);
    assert_eq!(builds(&state, OP), 1);
    assert_eq!(builds(&state, OP), 0);
}

#[test]
fn the_operation_name_selects_its_own_lines() {
    let state = document();
    let w = &state.world;
    let e = model::find_by_name(w, OP).expect("operation");
    let path = model::toolpath_of(w, &e).expect("generated").path;
    e.entity_view(w).set(Toolpath::new(path, vec![Warning::Gouge { at: 1 }]));
    assert_eq!(builds(&state, OP), 1);
    assert!(!details_of(&state, OP).lines.is_empty());
    assert_eq!(builds(&state, "Other"), 1);
    assert!(details_of(&state, "Other").lines.is_empty());
}

#[test]
fn a_new_warning_at_the_same_move_count_replaces_both_text_and_focus() {
    let state = document();
    let w = &state.world;
    let e = model::find_by_name(w, OP).expect("operation");
    let path = model::toolpath_of(w, &e).expect("generated").path;
    e.entity_view(w).set(Toolpath::new(path.clone(), vec![Warning::Gouge { at: 1 }]));
    assert_eq!(builds(&state, OP), 1);
    let old = details_of(&state, OP);
    assert_eq!(old.links, [true]);

    // Same path signature, history, UI revision and warning count.
    let next = Toolpath::new(path, vec![Warning::RapidInStock { at: 0 }]);
    let expected = crate::path_lines::warning_focus(&next);
    e.entity_view(w).set(next);
    assert_eq!(builds(&state, OP), 1);
    let new = details_of(&state, OP);
    assert_ne!(old.lines, new.lines);
    assert_ne!(old.focus, new.focus);
    assert_eq!(new.focus, expected);
    assert_eq!(new.links, [true]);
    assert_eq!(builds(&state, OP), 0);
}

#[test]
fn a_document_edit_expires_details() {
    changed(document(), |s| s.doc_version += 1);
}

#[test]
fn a_history_reset_expires_details() {
    changed(document(), |s| s.history.clear());
}

// The geometry and name counters are thread local. Use another world to
// move just one counter without also firing the display observers on ours.
#[test]
fn a_geometry_landing_expires_details() {
    let other = State::new();
    let e = testkit::model(&other.world, "Block");
    let facets = cube(Point3::ZERO, Point3::new(1.0, 1.0, 1.0)).facets;
    changed(document(), |_| testkit::land_facets(&other.world, &e, facets.to_vec().into()));
}

#[test]
fn a_new_name_expires_details() {
    let other = State::new();
    changed(document(), |_| {
        let _ = testkit::model(&other.world, "New model");
    });
}

#[test]
fn the_planner_switch_expires_details() {
    changed(document(), |s| set_planner_choice(&s.world, !planner_choice(&s.world)));
}

#[test]
fn a_session_post_expires_details() {
    changed(document(), |_| session_files::add_post("details.cps", "// empty").expect("post"));
}

#[test]
fn a_session_machine_expires_details() {
    changed(document(), |_| {
        let text = camcraft_app::posting::builtin_machine_text("Lathe").expect("machine");
        session_files::add_machine("details.mch", text, |t| camcraft_app::machine::parse_mch(t).map_err(|e| e.to_string())).expect("load");
    });
}

#[test]
fn an_external_post_edit_expires_details_without_a_document_edit() {
    use camcraft_app::commands::SelectPost;
    use camcraft_app::schema::PostRef;
    use std::io::Write;

    struct Scratch(String);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    let mut state = document();
    let path = format!("camcraft-details-{}.cps", std::process::id());
    let mut file = std::fs::File::create_new(&path).expect("new test post");
    let script = Scratch(path);
    file.write_all(b"// empty").expect("write script");
    drop(file);
    let select = SelectPost::new(&state.world, PostRef::File(script.0.clone())).expect("select post");
    state.history.execute(&state.world, select);
    changed(state, |_| std::fs::write(&script.0, "// different length").expect("edit script"));
}

#[test]
fn a_fixture_warning_can_move_while_the_path_and_move_count_stay_the_same() {
    use camcraft_app::verify::FixturePart;

    let state = document();
    let w = &state.world;
    let e = model::find_by_name(w, OP).expect("operation");
    let path = model::toolpath_of(w, &e).expect("generated").path;
    assert!(path.moves.len() > 2);
    for at in [1, 2] {
        let warning = Warning::FixtureHit { at, fixture_part: FixturePart::Holder };
        e.entity_view(w).set(Toolpath::new(path.clone(), vec![warning]));
        let struck = state.struck_by(OP).expect("fixture warning");
        assert_eq!(struck.warned, [at]);
        assert_eq!(struck.unresolved, [at]);
        let line = format!("Fixture not resolved for move {at}:");
        assert!(details_of(&state, OP).lines.iter().any(|text| text.starts_with(&line)));
    }
    e.entity_view(w).set(Toolpath::new(path, vec![]));
    assert!(state.struck_by(OP).is_none());
    assert!(state.struck_lines(OP).is_empty());
}

#[test]
fn the_estimate_follows_a_new_dwell_even_with_identical_moves() {
    use crate::operation_state::{Word, cached_estimate};
    use camcraft_app::cl::{Cycle, CycleKind, Move, MoveKind};
    use camcraft_app::geo2d::Point2;

    let state = document();
    let w = &state.world;
    let e = model::find_by_name(w, OP).expect("operation");
    let put = |dwell| {
        let moves = vec![Move::new(MoveKind::Plunge, Point3::new(5.0, 5.0, 2.0), Point3::new(5.0, 5.0, -4.0), Some(120.0))];
        let cycles = vec![Cycle {
            deep: None,
            kind: CycleKind::Spot,
            xy: Point2::new(5.0, 5.0),
            r_z: 2.0,
            bottom_z: -4.0,
            entry_z: 0.0,
            peck: 0.0,
            dwell,
            first_move: 0,
        }];
        let path = camcraft_app::cl::Toolpath { moves, cycles, ..Default::default() };
        e.entity_view(w).set(Toolpath::new(path, vec![]));
    };
    let check = |expected: &str| {
        let (_, costs) = crate::frame_cost::record(|| {
            for word in [Word::UpToDate, Word::Review, Word::CheckAgain, Word::PostRefused] {
                assert_eq!(cached_estimate(&state, &e, word).as_deref(), Some(expected));
            }
            assert_eq!(cached_estimate(&state, &e, Word::Stale), None);
        });
        let count: u32 = costs.iter().filter(|c| c.name == "op/estimate.build").map(|c| c.count).sum();
        assert_eq!(count, 1);
    };
    put(1.0);
    check("est 0:04");
    put(61.0);
    check("est 1:04");
}

#[test]
fn estimates_are_specific_to_the_entity_and_expire_with_the_document() {
    use crate::operation_state::{Word, cached_estimate};
    let mut state = document();
    let first = model::find_by_name(&state.world, OP).expect("operation");
    let other = testkit::model(&state.world, "Empty");
    let (_, costs) = crate::frame_cost::record(|| {
        assert!(cached_estimate(&state, &first, Word::Review).is_some());
        assert_eq!(cached_estimate(&state, &other, Word::Review), None);
        assert!(cached_estimate(&state, &first, Word::Review).is_some());
        assert_eq!(cached_estimate(&state, &other, Word::Review), None);
        state.history.clear();
        assert!(cached_estimate(&state, &first, Word::Review).is_some());
    });
    let count: u32 = costs.iter().filter(|c| c.name == "op/estimate.build").map(|c| c.count).sum();
    assert_eq!(count, 3);
}

#[test]
fn a_new_warning_at_the_same_move_count_expires_stale_lines() {
    use crate::egui_app::issues_card::stale_lines::lines_of;
    use std::sync::Arc;

    let state = document();
    let w = &state.world;
    let e = model::find_by_name(w, OP).expect("operation");
    let path = model::toolpath_of(w, &e).expect("generated").path;
    let put = |warning| {
        e.entity_view(w).set(Toolpath::new(path.clone(), vec![warning]));
    };
    let read = || lines_of(&state, OP, None, 1, path.moves.len());
    let builds = || state.checks_cache.stale_lines.built();

    put(Warning::Gouge { at: 1 });
    let old = read();
    assert!(Arc::ptr_eq(&old, &read()));
    let n = builds();
    // Only the warning changed. No document edit, new path or new stamp.
    put(Warning::RapidInStock { at: 0 });
    let new = read();
    assert_ne!(old, new);
    assert_eq!(*new, status_text(&state, OP).2);
    assert!(Arc::ptr_eq(&new, &read()));
    assert_eq!(builds(), n + 1);
}

#[test]
fn the_display_hold_matches_a_fresh_check_after_same_length_warning_edits() {
    use camcraft_app::operation::{PostHold, post_hold};

    let state = document();
    let w = &state.world;
    let e = model::find_by_name(w, OP).expect("operation");
    let path = model::toolpath_of(w, &e).expect("generated").path;
    let check = || {
        let displayed = PostHold::for_display(w, &e);
        assert_eq!(displayed, post_hold(w, &e));
        assert_eq!(displayed, PostHold::for_display(w, &e));
        displayed
    };
    let put = |warnings| {
        e.entity_view(w).set(Toolpath::new(path.clone(), warnings));
    };
    let _ = check();
    put(vec![]);
    let plain = check();
    put(vec![Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm: 22.0 }]);
    let note = check();
    assert_eq!(note.flute_notes, plain.flute_notes + 1);
    assert_eq!(note.blocking, plain.blocking);

    // Same path, warning count and history. Only the kind changed.
    put(vec![Warning::Gouge { at: 1 }]);
    let blocked = check();
    assert_eq!(blocked.warnings, note.warnings);
    assert_eq!(blocked.blocking, note.blocking + 1);
    assert!(blocked.holds());
    let mut op = model::operation_of(w, &e).expect("operation");
    op.suppressed = true;
    e.entity_view(w).set(op.clone());
    let hidden = check();
    assert!(hidden.suppressed && !hidden.holds());
    op.suppressed = false;
    e.entity_view(w).set(op);
    assert_eq!(check(), blocked);
    put(vec![]);
    assert_eq!(check(), plain);
}

/// The fixture can move without regenerating the path. Only the live
/// finding locates move zero, while the path retains a gouge on move one.
#[test]
fn live_warning_links_and_marks_follow_the_same_clamp_as_the_text() {
    use camcraft_app::commands::{MoveFixture, TagFixture};
    use camcraft_app::geometry::IDENTITY_Q;
    use camcraft_app::schema::Location;
    let mut state = document();
    let w = &state.world;
    let e = model::find_by_name(w, OP).unwrap();
    let path = model::toolpath_of(w, &e).unwrap().path;
    e.entity_view(w).set(Toolpath::new(path.clone(), vec![Warning::Gouge { at: 1 }]));

    let block = cube(Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, 100.0));
    let clamp = testkit::model_with(w, "Clamp1", block.facets.to_vec().into());
    testkit::pin_rev(w, &clamp, 1);
    state.history.execute(w, TagFixture::new(w, "Clamp1", None).unwrap());
    let check = |state: &State, count: usize| {
        let warnings = camcraft_app::operation::first_traverse_entity_warnings(&state.world, &e);
        let lines = crate::operations::fold_warnings(&warnings);
        assert_eq!(lines.len(), count, "{lines:?}");
        let expected = crate::path_lines::warning_focus(&Toolpath::new(path.clone(), warnings));
        let details = details_of(state, OP);
        assert!(details.lines.starts_with(&lines));
        let marks = crate::path_overlay::toolpath_overlay(state).marks.len();
        assert_eq!((&details.focus, details.links.as_slice(), marks), (&expected, vec![true; count].as_slice(), 6 * count));
    };
    check(&state, 2);
    let low = Location { pos: Point3::new(0.0, 0.0, -90.0), rot: IDENTITY_Q };
    state.history.execute(w, MoveFixture::new(w, "Clamp1", low).unwrap());
    check(&state, 1);
}
