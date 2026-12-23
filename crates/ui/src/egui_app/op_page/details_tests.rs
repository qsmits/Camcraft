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
