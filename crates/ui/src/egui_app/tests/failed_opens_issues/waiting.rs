//! Flow slice 43w: an operation that waits for its picks says so ("Waiting
//! for picks", not "Failed"), offers the pick button as its fix, holds the
//! post all the same and keeps the other operations generating.
//! Gate map: covers ui::operation_state, ui::egui_app::issues_card,
//! ui::egui_app::op_page (band), ui::issues_view.
//! Provenance: our own tests over our own design notes, flow v1/v2.

use super::*;
use crate::egui_app::issues_card::rows::{Fix, Level};
use crate::operation_state::{OperationState, Word};

/// Create `name` (tool `tool`, kind `kind`, source `src`) and generate it.
fn add_and_generate(h: &mut H, name: &str, tool: &str, kind: &str, src: SrcRef) {
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == kind).expect("a kind");
    let st = &mut h.state_mut().state;
    rack(st, &[tool]);
    st.pending.push_back(CommandKind::CreateOperation { name: name.into(), tool: tool.into(), src, params: crate::operations::quick_params(index) });
    st.pending.push_back(CommandKind::GenerateOperation(name.into()));
    h.run_steps(4);
}

fn read(h: &H, name: &str) -> OperationState {
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, name).expect("the operation");
    OperationState::read(st, &e)
}

fn row_of(h: &H, name: &str) -> crate::egui_app::issues_card::rows::IssueRow {
    crate::egui_app::issues_card::rows::collect(&h.state().state).into_iter().find(|r| r.operation() == Some(name)).expect("its Issues row")
}

#[test]
fn a_drill_with_no_hole_waits_and_its_fix_is_pick_holes() {
    let mut h = seeded();
    super::super::operation_state::generate_shallow(&mut h);
    add_and_generate(&mut h, "Drill1", "DR-0680", "Drill", SrcRef::Stock);
    let st = read(&h, "Drill1");
    assert_eq!(st.word, Word::Waiting, "{st:?}");
    assert_eq!(st.headline(), "Waiting for picks");
    // The band line, the Browser row and the Issues row say the same word.
    let (line, tone, _) = crate::egui_app::op_page::status_text(&h.state().state, "Drill1");
    assert!(line.starts_with("Waiting for picks") && tone != crate::egui_app::layout::Tone::Error, "{line}");
    let (rows, _) = panes::browser_rows(&h.state().state);
    let word = rows.into_iter().find(|r| r.label == "Drill1").and_then(|r| r.state).expect("state column");
    assert_eq!(word.word, "Waiting for picks");
    assert_ne!(word.tone, crate::egui_app::tree_state::Tone::Refused, "a wait is not red");
    let row = row_of(&h, "Drill1");
    assert_eq!(row.level, Level::Waiting);
    assert!(row.cause.starts_with("Drill1 waits for its holes: "), "{}", row.cause);
    assert_eq!(row.fix, Fix::Field("Drill1".into(), "Holes"));
    assert_eq!(row.fix.label(), crate::hole_pick::PICK_HOLES);
    assert_eq!(row.say.state, Some(Word::Waiting));
    // No "generation failed" toast: the status line says what to do.
    let bar = h.state().state.status.to_string();
    assert!(!bar.contains("failed"), "{bar}");
    assert_eq!(bar, "Drill1 waits for its holes - pick them on its page");
}

#[test]
fn a_contour_without_picks_waits_and_its_fix_is_pick_geometry() {
    let mut h = seeded();
    add_and_generate(&mut h, "Contour2", "EM-0600-4FL", "2D Contour", SrcRef::Selection(Vec::new()));
    let st = read(&h, "Contour2");
    assert_eq!(st.word, Word::Waiting, "{st:?}");
    let row = row_of(&h, "Contour2");
    assert_eq!(row.level, Level::Waiting);
    assert!(row.cause.starts_with("Contour2 waits for its picks: "), "{}", row.cause);
    assert_eq!(row.fix, Fix::Field("Contour2".into(), "Source"));
    assert_eq!(row.fix.label(), "Pick geometry");
    assert_eq!(h.state().state.status.to_string(), "Contour2 waits for its picks - pick them on its page");
}

#[test]
fn a_waiting_operation_still_holds_the_post_and_the_others_still_generate() {
    let mut h = seeded();
    super::super::operation_state::generate_shallow(&mut h);
    add_and_generate(&mut h, "Contour2", "EM-0600-4FL", "2D Contour", SrcRef::Selection(Vec::new()));
    assert_eq!(read(&h, "Contour2").word, Word::Waiting);
    // Safety: the stored refusal stays an `OpStatus::Failed`, so the gate refuses.
    let e = model::find_by_name(&h.state().state.world, "Contour2").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&h.state().state.world, &e), camcraft_app::operation::OpStatus::Failed);
    let held = camcraft_app::posting::program_ops(&h.state().state.world).expect_err("the post is held");
    assert!(held.contains("Contour2") && held.contains("last generation failed"), "{held}");
    // The other operation of the document generated on.
    let other = read(&h, "Contour1");
    assert!(other.moves > 0 && !matches!(other.word, Word::Failed | Word::Waiting | Word::Never | Word::Stale), "{other:?}");
    // The Issues counts keep it among the rows that stop the post.
    let counts = crate::egui_app::issues_card::rows::Counts::of(&h.state().state);
    assert_eq!((counts.waiting, counts.failed), (1, 0));
    assert!(counts.stops >= 1, "a waiting operation stops the post");
}

#[test]
fn a_real_failure_still_reads_failed() {
    let mut h = seeded();
    refuse_contour(&mut h);
    let st = read(&h, "Contour1");
    assert_eq!(st.word, Word::Failed);
    assert_eq!(row_of(&h, "Contour1").level, Level::Failed);
}

#[test]
fn picking_something_ends_the_wait() {
    let mut h = seeded();
    add_and_generate(&mut h, "Contour2", "EM-0600-4FL", "2D Contour", SrcRef::Selection(Vec::new()));
    assert_eq!(read(&h, "Contour2").word, Word::Waiting);
    // The same stored refusal is a failure again once the operation no longer waits.
    let src = model::operation_of(&h.state().state.world, &model::find_by_name(&h.state().state.world, "Contour1").expect("seed")).expect("op").src;
    let e = model::find_by_name(&h.state().state.world, "Contour2").expect("op");
    let mut op = model::operation_of(&h.state().state.world, &e).expect("op");
    op.src = src;
    assert!(!camcraft_app::operation::waits_for_picks(&h.state().state.world, &op), "a source that is not an empty pick list");
}
