//! Flow design 2.7: the button of an Issues row lands on the field. The page
//! opens the group (or the tab of an old page), scrolls to the row and marks
//! it. The mark goes when the document changes. The cause is saved with the
//! operation, so a re-opened project has the same rows and buttons.
//! Gate map: covers ui::egui_app::issues_card (refusal_field, rows),
//! ui::egui_app::layout (field_mark, field_find), ui::egui_app::heights_page.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use egui_kittest::kittest::Queryable;

use super::super::pane_fold::{H, seeded};
use super::*;
use crate::egui_app::issues_card::refusal_field;
use crate::egui_app::layout::{field_find, field_mark};
use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_HEIGHTS, has_section};
use crate::state::{State, UiTarget};
use camcraft_app::commands::CommandError;
use camcraft_app::machining2d::GenError;
use camcraft_app::operation::{Height, KindInfo, OpParams, OpType, failure_of};

const KEYS: [&str; 5] = ["Tool", GenError::CLEARANCE_FIELD, GenError::RETRACT_FIELD, GenError::BOTTOM_FIELD, GenError::STEPDOWN_FIELD];

/// The seed with its Properties pane on another page and the card open.
fn elsewhere(h: &mut H) {
    open_card(h);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::Select(None));
    crate::actions::target(st, UiTarget::Wcs);
    h.run_steps(3);
    let _ = field_mark::drawn();
}

/// "Choose tool" of the seed's row: the group opens, the Tool row is marked
/// and stays marked, and a change of the document ends the mark.
#[test]
fn choose_tool_marks_the_tool_row_until_the_document_changes() {
    let mut h = seeded();
    elsewhere(&mut h);
    let done = h.state().state.history.done_len();
    h.get_by_label("Choose tool").click();
    h.run_steps(6);
    assert_eq!(field_mark::drawn(), Some("Tool"), "the Tool row wears the mark");
    let kind = h.state().state.op_ui.params.kind();
    assert!(h.state().state.op_groups.is_open(kind, SEC_FEEDS), "its group is open");
    assert_eq!(field_find::open_requests(&h.ctx), 0, "the row took the request");
    assert_eq!(h.state().state.history.done_len(), done, "no undo step");
    h.run_steps(20);
    assert_eq!(field_mark::drawn(), Some("Tool"), "it stays while the cause stands");
    // A second look at the page keeps it; an edit ends it.
    super::super::pane_fold::make_stale(&mut h);
    h.run_steps(2);
    let _ = field_mark::drawn();
    h.run_steps(3);
    assert_eq!((field_mark::drawn(), field_mark::count(&h.ctx)), (None, 0), "the document changed");
}

/// "Choose tool" of a blocked row (its tool is gone) lands on the Tool row
/// too: one label does one thing.
#[test]
fn choose_tool_of_a_blocked_row_marks_the_tool_row() {
    let mut h = seeded();
    {
        let st = &mut h.state_mut().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("op");
        let mut op = model::operation_of(&st.world, &e).expect("op");
        op.tool = "gone".into();
        e.entity_view(&st.world).set(op);
        st.doc_version += 1;
    }
    h.run_steps(2);
    let row = rows_of(&h).into_iter().find(|r| r.operation() == Some("Contour1")).expect("the row");
    assert_eq!(row.fix, Fix::ChooseTool("Contour1".into()));
    elsewhere(&mut h);
    h.get_by_label("Choose tool").click();
    h.run_steps(6);
    assert_eq!(field_mark::drawn(), Some("Tool"));
    assert_eq!(h.state().state.op_tab, SEC_FEEDS);
}

/// "Cut top below cut bottom" names two heights: both rows wear the mark, a
/// refusal of the clearance marks one.
#[test]
fn a_top_below_the_bottom_marks_both_heights() {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let ctx = ui.ctx();
        field_mark::set(ctx, "Pocket1", GenError::BOTTOM_FIELD, SEC_HEIGHTS, 1);
        field_mark::on_page(ctx, "Pocket1", 1);
        assert!(field_mark::is(ctx, GenError::BOTTOM_FIELD) && field_mark::is(ctx, field_mark::TOP));
        field_mark::set(ctx, "Pocket1", GenError::CLEARANCE_FIELD, SEC_HEIGHTS, 1);
        field_mark::on_page(ctx, "Pocket1", 1);
        assert!(field_mark::is(ctx, GenError::CLEARANCE_FIELD) && !field_mark::is(ctx, field_mark::TOP));
    });
    out.textures_delta.clear();
}

/// The page of another operation never wears the mark.
#[test]
fn the_page_of_another_operation_has_no_mark() {
    let mut h = seeded();
    elsewhere(&mut h);
    h.get_by_label("Choose tool").click();
    h.run_steps(6);
    assert_eq!(field_mark::count(&h.ctx), 1);
    let ctx = h.ctx.clone();
    refusal_field::pump(&ctx, &mut h.state_mut().state, "Another");
    assert_eq!(field_mark::count(&ctx), 0);
}

/// A clearance plane below the cut, through the real generator: the row
/// offers "Open Heights", and the click lands on the Clearance row. It
/// writes no value.
#[test]
fn a_refused_clearance_lands_on_its_row() {
    let mut h = seeded();
    let mut params = {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        model::operation_of(w, &e).expect("op").params
    };
    let OpParams::Contour { clearance_z, .. } = &mut params else { panic!("a contour") };
    *clearance_z = Height::fixed(-50.0);
    {
        let st = &mut h.state_mut().state;
        st.run(CommandKind::EditOperationParams { name: "Contour1".into(), params });
        let err = camcraft_app::commands::GenerateOperation::new(&st.world, "Contour1").err().expect("refused");
        assert_eq!(err.field(), Some(GenError::CLEARANCE_FIELD), "{err}");
        let record = camcraft_app::commands::RecordGenerationFailure::new(&st.world, "Contour1", &err).expect("record");
        st.history.execute(&st.world, record);
        st.doc_version += 1;
    }
    h.run_steps(2);
    let row = rows_of(&h).into_iter().find(|r| r.operation() == Some("Contour1")).expect("the row");
    assert_eq!(row.title(), "Contour1: clearance plane below the first cut level.");
    assert_eq!((row.fix.clone(), row.fix.label()), (Fix::Field("Contour1".into(), GenError::CLEARANCE_FIELD), "Open Heights"));
    elsewhere(&mut h);
    let done = h.state().state.history.done_len();
    h.get_by_label("Open Heights").click();
    h.run_steps(6);
    let st = &h.state().state;
    assert_eq!((st.op_tab, field_mark::drawn()), (SEC_HEIGHTS, Some(GenError::CLEARANCE_FIELD)));
    assert_eq!(st.history.done_len(), done, "no undo step");
}

/// Turn on the rows that a kind draws only when its option is set (a hop
/// plane, the depth steps of a Face): a refusal names them only then.
fn show_optional_rows(params: &mut OpParams) {
    match params {
        OpParams::Pocket { retract_z, .. }
        | OpParams::Adaptive2D { retract_z, .. }
        | OpParams::Offset2D { retract_z, .. }
        | OpParams::Chamfer2D { retract_z, .. }
        | OpParams::Circular { retract_z, .. }
        | OpParams::Bore { retract_z, .. } => {
            *retract_z = Some(Height::fixed(15.0));
        }
        OpParams::Face { top_z, stepdown, .. } => {
            *top_z = Some(Height::fixed(20.0));
            *stepdown = Some(1.0);
        }
        // The Waterline is the one pattern that reads the stepdown.
        OpParams::Finish3D { pattern, .. } => *pattern = camcraft_app::finishing3d::FinishPattern::Waterline,
        // #8034: Rotary Offset hides Clearance Z beside a clearance radius.
        OpParams::RotaryOffset { clearance_r, .. } => *clearance_r = None,
        _ => {}
    }
}

/// Every field that the table gives to a kind is a row of that kind's page:
/// the click finds it there, on the plan-B page and on the old tab page.
#[test]
fn every_field_of_the_table_is_a_row_of_its_page() {
    let mut h = seeded();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(4);
    let start = h.state().state.op_ui.params.clone();
    let mut missing = Vec::new();
    for (k, info) in KindInfo::ALL.iter().enumerate() {
        for key in KEYS {
            let Some((label, section)) = refusal_field::find(info.ty, key) else { continue };
            assert!(has_section(info.ty, section), "{:?} {key}: a section that the page has", info.ty);
            {
                let st = &mut h.state_mut().state;
                st.op_ui.params = crate::operations::retype(&start, k);
                show_optional_rows(&mut st.op_ui.params);
                st.op_tab = section;
                st.op_groups.show_only(info.ty, section);
            }
            h.run_steps(2);
            let _ = field_mark::drawn();
            field_mark::set(&h.ctx, "Contour1", label, section, h.state().state.doc_version);
            h.run_steps(2);
            if field_mark::drawn() != Some(label) {
                missing.push(format!("{:?} {key}", info.ty));
            }
        }
    }
    assert!(missing.is_empty(), "no such row: {missing:?}");
}

/// The rows of `st` as the user reads them.
fn told(st: &State) -> Vec<(String, String, Fix)> {
    rows::collect(st).into_iter().filter(|r| r.operation().is_some()).map(|r| (r.title().to_owned(), r.subtitle(), r.fix.clone())).collect()
}

/// Save, open: the findings of a refused path and the field of a refused
/// generation are in the file, so the card says the same.
#[test]
fn a_reopened_project_has_the_same_rows() {
    for refusal in [None, Some(CommandError::MachiningField { msg: "Contour1: the clearance is wrong".into(), field: GenError::CLEARANCE_FIELD })] {
        let mut h = seeded();
        if let Some(err) = &refusal {
            let st = &mut h.state_mut().state;
            let record = camcraft_app::commands::RecordGenerationFailure::new(&st.world, "Contour1", err).expect("record");
            st.history.execute(&st.world, record);
            st.doc_version += 1;
        }
        let before = told(&h.state().state);
        assert_eq!(before.len(), 1, "{before:?}");
        let text = camcraft_app::project::save_text(&h.state().state.world).expect("save");
        let again = State::new();
        camcraft_app::project::open(&again.world, &text).expect("open");
        assert_eq!(told(&again), before, "the same title, count, remedy and button");
        let e = model::find_by_name(&again.world, "Contour1").expect("op");
        assert_eq!(failure_of(&again.world, &e).is_some(), refusal.is_some());
    }
}

/// The kinds of the table are not empty: a renamed key would pass the loop.
#[test]
fn the_table_has_the_fields_of_the_common_kinds() {
    for ty in [OpType::Contour, OpType::Pocket, OpType::Face] {
        for key in ["Tool", GenError::CLEARANCE_FIELD, GenError::STEPDOWN_FIELD] {
            assert!(refusal_field::find(ty, key).is_some(), "{ty:?} {key}");
        }
    }
}

/// The last review (Fable, S3): the button of an unchecked speed lands on the
/// row that states the tool's material, also when its group is folded.
#[test]
fn the_button_of_an_unchecked_speed_lands_on_the_tool_material() {
    let mut h = super::super::shell_harness();
    h.run();
    {
        let st = &mut h.state_mut().state;
        let (n, t) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("catalog tool");
        let t = camcraft_app::tools::Tool { tool_material: None, ..t };
        st.history.execute(&st.world, camcraft_app::commands::AddTool::new(&st.world, "Bare", t).expect(n));
        let name = st.op_ui.name.clone();
        let name = if name.is_empty() { camcraft_app::setup::operation_order(&st.world).first().map(|(n, _)| n.clone()).expect("an operation") } else { name };
        st.history.execute(&st.world, camcraft_app::commands::EditOperationLinks::new(&st.world, &name, Some("Bare"), None).expect("tool"));
        st.pending.push_back(CommandKind::SetWorkMaterial(Some(camcraft_app::tools::WorkMaterial::MildSteel)));
        st.pending.push_back(CommandKind::GenerateOperation(name));
        st.drain_actions();
        st.settle();
    }
    h.run_steps(6);
    elsewhere(&mut h);
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("drill-cutting-data-open"), false));
    h.get_by_label("Open Tool material").click();
    h.run_steps(6);
    assert_eq!(field_mark::drawn(), Some("Tool material"), "{}", *h.state().state.status);
    assert_eq!(field_find::open_requests(&h.ctx), 0, "the row took the request");
}
