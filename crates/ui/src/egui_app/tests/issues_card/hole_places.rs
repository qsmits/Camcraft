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
