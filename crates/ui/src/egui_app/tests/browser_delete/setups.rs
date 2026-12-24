//! What the question of a setup's delete names, and when there is no question.
//! Gate map (M4.4): covers ui::state_delete, ui::egui_app::kit_prompt.
//! Provenance: CamCraft's setup, stock carry and program entry laws.

use super::*;
use camcraft_app::commands::{AddProgramEntry, DxfOptions, ImportDxf, SetSetupRelative, SetSetupStockSource};
use camcraft_app::operation::{self, AfterOperation, OpStatus};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::{program_entry, setup};

fn ask(h: &mut H, setup: &str) {
    h.get_by_label(&format!("Browser: {setup}")).click();
    h.run_steps(3);
    h.key_press(Key::Delete);
    h.run_steps(4);
}

fn status(h: &H, op: &str) -> OpStatus {
    let w = &h.state().state.world;
    operation::status_of(w, &model::find_by_name(w, op).expect("operation"))
}

fn rows(h: &H) -> Vec<String> {
    program_entry::sequence(&h.state().state.world).into_iter().map(|(n, _)| n).collect()
}

fn redo(h: &mut H) {
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run_steps(3);
}

/// Setup2 cuts what Setup1 leaves, and its path is up to date.
fn taken_over() -> H {
    let mut h = two_setups();
    let st = &mut h.state_mut().state;
    let take = SetSetupStockSource::new(&st.world, "Setup2", StockSource::FromPrevious).expect("takes it over");
    st.history.execute(&st.world, take);
    for name in ["Contour1", "Contour2"] {
        st.run(CommandKind::GenerateOperation(name.into()));
        st.settle();
    }
    h.run_steps(4);
    assert_eq!(status(&h, "Contour2"), OpStatus::Ok);
    h
}

#[test]
fn an_empty_setup_asks_when_another_one_takes_its_stock() {
    let mut h = taken_over();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::DeleteOperation("Contour1".into()));
    st.run(CommandKind::GenerateOperation("Contour2".into()));
    st.settle();
    h.run_steps(4);
    assert_eq!(status(&h, "Contour2"), OpStatus::Ok);
    let before = h.state().state.history.done_len();

    ask(&mut h, "Setup1");
    assert!(shown(&h, "Delete Setup1?") && exists(&h, "Setup1"));
    assert!(shown(&h, "Setup2 takes its stock from here: 1 operation must be generated again."));
    assert!(!shown(&h, "0 operations"));
    answer(&mut h, "Cancel");
    assert_eq!((exists(&h, "Setup1"), h.state().state.history.done_len()), (true, before));

    ask(&mut h, "Setup1");
    answer(&mut h, "Delete");
    assert!(!exists(&h, "Setup1") && exists(&h, "Setup2") && exists(&h, "Contour2"));
    assert_eq!(status(&h, "Contour2"), OpStatus::Stale, "the question said so");
    assert_eq!(h.state().state.history.done_len(), before + 1);
    answer(&mut h, "Undo");
    assert_eq!((exists(&h, "Setup1"), status(&h, "Contour2")), (true, OpStatus::Ok));
    redo(&mut h);
    assert_eq!((exists(&h, "Setup1"), status(&h, "Contour2")), (false, OpStatus::Stale));
}

#[test]
fn a_used_setup_names_its_operations_and_the_setup_after_it() {
    let mut h = taken_over();
    ask(&mut h, "Setup1");
    assert!(shown(&h, "1 operation uses it.") && shown(&h, "Also deletes Contour1."));
    assert!(shown(&h, "Setup2 takes its stock from here: 1 operation must be generated again."));
}

#[test]
fn pause_and_home_go_with_the_setup_in_one_step() {
    let mut h = two_setups();
    let st = &mut h.state_mut().state;
    for (action, after) in [(AfterOperation::ProgramStop, "Contour2"), (AfterOperation::GoHome, "Contour2")] {
        let add = AddProgramEntry::new(&st.world, action, Some(after)).expect("entry");
        st.history.execute(&st.world, add);
    }
    h.run_steps(3);
    let (before, steps) = (rows(&h), h.state().state.history.done_len());
    assert_eq!(before.len(), 4, "{before:?}");
    ask(&mut h, "Setup2");
    assert!(shown(&h, "1 operation uses it."), "Pause and Home are no operations");
    assert!(shown(&h, &format!("Also deletes {}.", before[1..].join(", "))), "{before:?}");
    answer(&mut h, "Delete");
    assert!(!exists(&h, "Setup2"), "{}", *h.state().state.status);
    assert_eq!((rows(&h), h.state().state.history.done_len()), (vec!["Contour1".to_owned()], steps + 1));
    answer(&mut h, "Undo");
    assert_eq!((rows(&h), exists(&h, "Setup2")), (before, true));
    redo(&mut h);
    assert_eq!((rows(&h), exists(&h, "Setup2")), (vec!["Contour1".to_owned()], false));
}

#[test]
fn a_setup_with_only_a_pause_asks_and_names_it() {
    let mut h = two_setups();
    let st = &mut h.state_mut().state;
    let add = AddProgramEntry::new(&st.world, AfterOperation::ProgramStop, Some("Contour2")).expect("pause");
    st.history.execute(&st.world, add);
    st.run(CommandKind::DeleteOperation("Contour2".into()));
    h.run_steps(3);
    let pause = rows(&h).pop().expect("pause");
    ask(&mut h, "Setup2");
    assert!(shown(&h, &format!("Also deletes {pause}.")) && !shown(&h, "0 operations"));
    answer(&mut h, "Delete");
    assert!(!exists(&h, "Setup2") && !exists(&h, &pause));
}

/// No question that ends in a refusal: the reason and the way out at once.
fn refused(h: &mut H, setup: &str, words: &[&str]) {
    let steps = h.state().state.history.done_len();
    ask(h, setup);
    let st = &h.state().state;
    assert!(st.deletion.ask.is_none(), "no question first");
    assert!(setup::exists(&st.world, setup));
    assert_eq!(st.history.done_len(), steps);
    for w in words {
        assert!(st.status.contains(w), "'{w}' in '{}'", *st.status);
    }
}

#[test]
fn a_setup_that_another_one_is_placed_from_says_so_at_once() {
    let mut h = two_setups();
    let st = &mut h.state_mut().state;
    let link = SetSetupRelative::link(&st.world, "Setup2", "Setup1", [0.0; 3]).expect("linked");
    st.history.execute(&st.world, link);
    refused(&mut h, "Setup1", &["setup not deleted", "Setup2", "placed relative to", "unlink it first"]);
}

#[test]
fn a_setup_with_a_dxf_profile_says_so_at_once() {
    let mut h = two_setups();
    let st = &mut h.state_mut().state;
    let dxf = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
                0\nCIRCLE\n8\ncut\n10\n20\n20\n20\n40\n10\n0\nENDSEC\n0\nEOF\n";
    let ring = ImportDxf::from_bytes(&st.world, Some("Setup2"), "ring.dxf", dxf, &DxfOptions::default()).expect("profile");
    st.history.execute(&st.world, ring);
    refused(&mut h, "Setup2", &["setup not deleted", "DXF profile", "ring", "delete it first"]);
}

#[test]
fn the_only_setup_says_what_to_do() {
    let mut h = two_setups();
    ask(&mut h, "Setup1");
    answer(&mut h, "Delete");
    refused(&mut h, "Setup2", &["setup not deleted", "only setup", "Create another setup first"]);
}

/// The question of a model that the stock is made from: the stock, and what goes
/// with the last part.
#[test]
fn the_question_names_the_stock_and_the_lost_check() {
    use crate::egui_app::kit_prompt::deletion::NO_PART_LEFT;
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::SetStock { shape: camcraft_app::stock::StockShape::FromModel { source: "Block".into() }, pos: [0.0; 3], yaw_deg: 0.0 });
    st.run(CommandKind::DeleteByName("Block".into()));
    h.run_steps(5);
    assert!(shown(&h, "The stock is made from it.") && shown(&h, NO_PART_LEFT));
    answer(&mut h, "Cancel");
    assert!(exists(&h, "Block"));
}
