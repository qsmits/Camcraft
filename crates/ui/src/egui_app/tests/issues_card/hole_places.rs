//! A new Bore on the public plate takes two modeled M8 threads with the plain
//! holes. Its row names the holes of each finding, says that these two are
//! threads, and gives a way out that works; the post stays held.
//! Gate map: covers ui::egui_app::issues_card (places, causes, op_rows).
//! Provenance: our own case on the repository's public model.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, ImportModel};
use camcraft_app::operation::{HoleFilter, OpParams, OpType, detect_holes_filtered, seed_for_tool, seed_params};
use camcraft_app::stock::StockShape;

use super::*;
use crate::egui_app::issues_card::rows::{IssueRow, collect};

fn row(st: &State) -> Option<IssueRow> {
    collect(st).into_iter().find(|r| r.op.as_deref() == Some("Bore1"))
}

fn generate(st: &mut State) {
    st.run(CommandKind::GenerateOperation("Bore1".into()));
    st.settle();
}

/// The plate in its stock, and a new Bore with each hole that Detect holes
/// gives it.
fn bored() -> State {
    let mut st = State::new();
    let plate = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    let import = ImportModel::new(&plate).expect("the plate imports");
    let src = SrcRef::Entity(import.name().to_owned());
    st.history.execute(&st.world, import);
    st.run(CommandKind::SetStock { shape: StockShape::Box { dx: 48.0, dy: 183.0, dz: 19.0 }, pos: [22.0, 89.5, -2.0], yaw_deg: 0.0 });
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0300-2FL").expect("tool").1;
    let mut params = seed_params(OpType::Bore.ordinal());
    seed_for_tool(&st.world, &mut params, &tool);
    st.history.execute(&st.world, AddTool::new(&st.world, "EM-0300-2FL", tool).expect("tool"));
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Bore1", "EM-0300-2FL", src, params).expect("a bore"));
    let e = model::find_by_name(&st.world, "Bore1").expect("op");
    let op = model::operation_of(&st.world, &e).expect("op");
    let found = detect_holes_filtered(&st.world, "Bore1", &op.params, op.setup.as_deref(), &op.src, &HoleFilter::default()).expect("holes");
    st.history.execute(&st.world, EditOperationParams::new(&st.world, "Bore1", found.params).expect("the holes"));
    generate(&mut st);
    st
}

#[test]
fn a_bore_names_the_holes_of_each_finding_and_the_threads_in_them() {
    let mut st = bored();
    let told = row(&st).expect("a refused bore has a row");
    let title = told.title();
    assert!(title.starts_with("Bore1: the shank of EM-0300-2FL goes into the part in holes 1, 2, 5 and 6 (flutes 9 mm"), "{title}");
    let out = "they are modeled as M8x1.25: take them out of this Bore, or use Thread for them";
    for line in [
        format!("the tool cuts into the finished part in holes 3 and 4, on 24 moves \u{b7} {out}"),
        format!("the tool meets the part on a rapid move in holes 3 and 4, on 8 moves \u{b7} {out}"),
    ] {
        assert!(told.cause.contains(&line), "{line}\nin {}", told.cause);
    }
    assert!(camcraft_app::posting::post_setup_unwritten(&st.world).is_err(), "the post stays held");

    // With no scan of the part, nothing is said about threads: the holes stand.
    let part = camcraft_app::model::model_entities(&st.world).remove(0).1;
    let scan = camcraft_app::modeled_threads::raw(&st.world, &part);
    camcraft_app::modeled_threads::put_raw(&st.world, &part, None);
    let unread = row(&st).expect("still held").cause;
    assert!(unread.contains("the tool cuts into the finished part in holes 3 and 4, on 24 moves") && !unread.contains("M8"), "{unread}");
    camcraft_app::modeled_threads::put_raw(&st.world, &part, scan.as_ref());

    // The way out: without the two, only the shank's finding is left.
    let e = model::find_by_name(&st.world, "Bore1").expect("op");
    let mut params = model::operation_of(&st.world, &e).expect("op").params;
    let OpParams::Bore { holes, .. } = &mut params else { panic!("a bore") };
    holes.drain(2..4);
    st.history.execute(&st.world, EditOperationParams::new(&st.world, "Bore1", params).expect("four holes"));
    generate(&mut st);
    let left = row(&st).expect("the shank").cause;
    assert!(!left.contains("cuts into the finished part") && !left.contains("rapid move"), "{left}");
    assert!(left.contains("goes into the part in holes 1, 2, 3 and 4"), "{left}");
}

/// The two holes on the back row of the plate, without a path yet.
fn drill_plate() -> State {
    use camcraft_app::commands::CreateSetup;
    use camcraft_app::operation;

    let mut before = State::new();
    let w = &before.world;
    let plate = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    let import = ImportModel::new(&plate).expect("the plate imports");
    let src = SrcRef::Entity(import.name().to_owned());
    before.history.execute(w, import);
    before.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    let (name, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0800").expect("drill");
    before.history.execute(w, AddTool::new(w, name, tool).expect("tool"));
    let mut params = seed_params(OpType::Drill.ordinal());
    let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
    *holes = operation::holes_of(w, Some("Setup1"), &src).expect("holes");
    holes.retain(|h| (h.xy.y - 151.0).abs() < 0.001);
    assert_eq!(holes.len(), 2);
    before.history.execute(w, CreateOperation::new(w, "Drill1", name, src, params).expect("operation"));
    before
}

/// B1. Reproduce the file an older build wrote by changing the setup's
/// alignment in the saved document alone. Even before its first generation
/// the operation must name the misplaced holes and offer a way to confirm.
#[test]
fn b1_saved_places_in_a_turned_setup_ask_for_review() {
    use camcraft_app::{operation, project};

    let before = drill_plate();
    let w = &before.world;
    let mut file: serde_json::Value = serde_json::from_str(&project::save_text(w).expect("save")).expect("json");
    let setup = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup1").expect("Setup1");
    let q = std::f64::consts::FRAC_1_SQRT_2;
    setup["setup"]["part_alignment"] = serde_json::json!({"translation":[111.5, 67.5, 0.0], "rotation":[0.0, 0.0, q, q]});

    let mut opened = State::new();
    project::open(&opened.world, &file.to_string()).expect("open the old project");
    let e = model::find_by_name(&opened.world, "Drill1").expect("op");
    assert!(operation::post_hold(&opened.world, &e).review > 0, "the saved places no longer stand on the part");
    let issue = collect(&opened).into_iter().find(|r| r.op.as_deref() == Some("Drill1") && r.say.stops).expect("a row that stops the post");
    let words = issue.title();
    assert!(words.contains("Drill1") && (words.contains("place") || words.contains("hole")), "{words}");
    opened.run(CommandKind::MarkOperationReviewed("Drill1".into()));
    assert_eq!(operation::post_hold(&opened.world, &e).review, 0, "{}", *opened.status);
    opened.run(CommandKind::Undo);
    assert!(operation::post_hold(&opened.world, &e).review > 0, "undo restores the hold");
}

/// B1. The source can move between Copy and Paste. The places in the
/// clipboard still refer to the alignment as it was at the time of Copy.
#[test]
fn b1_paste_uses_the_part_as_it_lay_when_copied() {
    use camcraft_app::setup_turn::TurnPivot;

    let mut st = drill_plate();
    st.copy_operation("Drill1");
    st.run(CommandKind::CreateSetup { name: None, datum_from: Some("Setup1".into()) });
    for (setup, angle) in [("Setup1", 90.0), ("Setup2", 180.0)] {
        st.run(CommandKind::TurnPart { setup: setup.into(), angles: [0.0, 0.0, angle], pivot: TurnPivot::WcsOrigin });
        assert!(camcraft_app::setup_align::stored(&st.world, setup).is_some(), "{}", *st.status);
    }
    st.paste_operation_into(Some("Setup2"));
    st.drain_actions();
    let copy = model::find_by_name(&st.world, "Drill1 Copy").unwrap_or_else(|| panic!("{}", *st.status));
    let op = model::operation_of(&st.world, &copy).expect("operation");
    assert_eq!(op.setup.as_deref(), Some("Setup2"));
    let OpParams::Drill { holes, .. } = op.params else { panic!("a drill") };
    assert_eq!(holes.len(), 2);
    for x in [-6.0, -38.0] {
        assert!(holes.iter().any(|h| (h.xy.x - x).abs() < 0.001 && (h.xy.y + 151.0).abs() < 0.001), "{holes:?}");
    }
    st.run(CommandKind::Undo);
    assert!(model::find_by_name(&st.world, "Drill1 Copy").is_none(), "one undo removes the copy");
}

#[test]
fn part_turn_1_pending_drill_follows_undo_redo_and_generate() {
    use camcraft_app::setup_turn::TurnPivot;

    let mut st = drill_plate();
    st.run(CommandKind::SetStock { shape: StockShape::Box { dx: 48.0, dy: 183.0, dz: 19.0 }, pos: [22.0, 89.5, -2.0], yaw_deg: 0.0 });
    st.run(CommandKind::TurnPart { setup: "Setup1".into(), angles: [0.0, 0.0, 90.0], pivot: TurnPivot::PartCentre });
    crate::actions::target(&mut st, UiTarget::Operation("Drill1".into()));
    st.sync_ops_ui();
    let OpParams::Drill { holes, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes.retain(|h| h.xy.y > 100.0);
    *plunge_feed = 137.0;
    let check = |params: &OpParams, x: f64, y: f64| {
        let OpParams::Drill { holes, plunge_feed, .. } = params else { panic!("a drill") };
        assert_eq!(*plunge_feed, 137.0);
        assert_eq!(holes.len(), 1);
        assert!((holes[0].xy.x - x).hypot(holes[0].xy.y - y) < 0.001, "wanted ({x}, {y}), got {holes:?}");
    };
    check(&st.op_ui.params, -39.5, 105.5);
    for (command, x, y) in [(CommandKind::Undo, 38.0, 151.0), (CommandKind::Redo, -39.5, 105.5), (CommandKind::Undo, 38.0, 151.0)] {
        st.run(command);
        st.sync_ops_ui();
        check(&st.op_ui.params, x, y);
    }
    st.run(CommandKind::GenerateOperation("Drill1".into()));
    st.settle();
    let e = model::find_by_name(&st.world, "Drill1").unwrap();
    check(&model::operation_of(&st.world, &e).unwrap().params, 38.0, 151.0);
}
