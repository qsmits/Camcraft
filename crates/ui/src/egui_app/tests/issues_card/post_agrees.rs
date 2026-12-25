//! A failed row says that it stops the post exactly when the post refuses the
//! job for it. Each case runs the real post beside the row: the machine in
//! use whose file is refused, the condition of a sinker burn that the machine
//! does not state, and a setup that cannot take the carried stock.
//!
//! Gate map: covers ui::egui_app::issues_card (machine_reasons, edm_reasons,
//! stock_reasons).
//! Provenance: our own tests over our own shipped examples.

use camcraft_app::commands::{AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, SetSetupMachine};
use camcraft_app::machine::library::{MachineEntry, MachineSource};
use camcraft_app::operation::OpParams;
use camcraft_app::{model, posting, project, setup};

use crate::egui_app::issues_card::rows::{IssueRow, collect};
use crate::state::{State, UiTarget};

/// A shipped project with a path for each operation.
fn example(path: &str) -> State {
    let mut st = State::new();
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    project::load(&st.world, &repo.join(path)).expect("the example opens");
    for (name, _) in setup::operation_order(&st.world) {
        generate(&mut st, &name);
    }
    post(&st).expect("the example posts");
    st
}

fn generate(st: &mut State, name: &str) {
    let c = GenerateOperation::new(&st.world, name).expect("a path");
    st.history.execute(&st.world, c);
    st.doc_version += 1;
}

fn post(st: &State) -> Result<(), String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock").as_nanos();
    let dir = std::env::temp_dir().join(format!("camcraft-agrees-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&dir).expect("a folder");
    let posted = posting::post_mounts(&st.world, &dir.join("JOB.nc")).map(|_| ()).map_err(|e| e.to_string());
    let _ = std::fs::remove_dir_all(&dir);
    posted
}

#[track_caller]
fn row(st: &State, part: &str) -> IssueRow {
    let rows = collect(st);
    rows.iter().find(|r| r.cause.contains(part)).unwrap_or_else(|| panic!("{part}: {rows:?}")).clone()
}

#[test]
fn a_refused_file_of_the_machine_in_use_does_not_stop_the_post() {
    let mut st = example("examples/catalog/edm/sinker/sinker.camproj");
    let (mounted, machine) = camcraft_app::machine::of(&st.world);
    assert!(machine.is_some(), "the job holds its machine");
    let source = MachineSource::File(mounted.into());
    let broken = MachineEntry::from_text("Broken", source, "{ not a machine");
    st.machines_pane.list = Some(std::sync::Arc::new(vec![broken]));
    st.machines_pane.selected = Some(0);
    let row = row(&st, "Machine Broken refused");
    post(&st).expect("the job posts with the machine that it holds");
    assert!(!row.say.stops && row.cause.contains("does not stop the post"), "{row:?}");
}

#[test]
fn a_burn_condition_that_the_machine_does_not_state_stops_the_post() {
    const ROW: &str = "states no condition with id";
    let mut st = example("examples/catalog/edm/sinker/sinker.camproj");
    st.ui_target = UiTarget::Operation("Rough burn".into());
    st.sync_ops_ui();
    let OpParams::SinkerBurn(p) = &mut st.op_ui.params else { panic!("a sinker burn") };
    p.condition = "NOPE".into();
    assert!(row(&st, ROW).say.stops, "typed on the page: Post takes it first");
    assert!(st.flush_open_page("Post"), "{}", st.status);
    post(&st).expect_err("the edit is in the job, and no path is made for it");
    assert!(GenerateOperation::new(&st.world, "Rough burn").is_err(), "nor can one be made");
    assert!(row(&st, ROW).say.stops);
    let off = EditOperationParams::with_suppressed(&st.world, "Rough burn", true).expect("suppressed");
    st.history.execute(&st.world, off);
    st.doc_version += 1;
    post(&st).expect("the other burn posts alone");
    assert!(!row(&st, ROW).say.stops, "a suppressed burn is not in the program");
}

#[test]
fn a_refused_carried_stock_stops_the_post_while_its_setup_has_an_operation() {
    const ROW: &str = "Setup2 takes what Setup1 leaves behind";
    let mut st = example("examples/first-part.camproj");
    for _ in 0..2 {
        let c = CreateSetup::new(&st.world, None, None).expect("a setup");
        st.history.execute(&st.world, c);
    }
    let turn = AlignPartToSetup::angles(&st.world, "Setup2", [0.0, 0.0, 90.0]).expect("a turn");
    st.history.execute(&st.world, turn);
    let of = |st: &State, name: &str| model::find_by_name(&st.world, name).and_then(|e| model::operation_of(&st.world, &e)).expect("the operation");
    let face = of(&st, "Face1");
    let second = CreateOperation::new(&st.world, "Face2", &face.tool, face.src, face.params).expect("a second Face");
    st.history.execute(&st.world, second);
    assert_eq!(of(&st, "Face2").setup.as_deref(), Some("Setup2"));
    generate(&mut st, "Face2");
    post(&st).expect("Setup2 takes the stock on the same machine");
    let own = SetSetupMachine::new(&st.world, "Setup2", Some(("own.mch".into(), None))).expect("its own machine");
    st.history.execute(&st.world, own);
    st.doc_version += 1;
    post(&st).expect_err("the path of Face2 has no stock");
    assert!(GenerateOperation::new(&st.world, "Face2").is_err(), "and no other can be made");
    let found = row(&st, ROW);
    assert!(found.say.stops && !found.cause.contains("does not stop the post"), "{found:?}");
    let off = EditOperationParams::with_suppressed(&st.world, "Face2", true).expect("suppressed");
    st.history.execute(&st.world, off);
    st.doc_version += 1;
    post(&st).expect("nothing of Setup2 is in the program");
    let found = row(&st, ROW);
    assert!(!found.say.stops && found.cause.contains("does not stop the post"), "{found:?}");
}
