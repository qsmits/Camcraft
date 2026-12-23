//! Flow slice 51a fix: what the wire Setup home does, not only shows. A
//! plate thinner than the part is refused at the Thickness field (the
//! flagged outline and one line) and as an Issues row whose fix lands on
//! that field.
//! Gate map: covers ui::egui_app::stock_page, ui::egui_app::issues_card
//! (edm_reasons, SetupField), ui::egui_app::setup_home.
//! Provenance: our own tests over a built-in wire machine and public test
//! parts; no vendor material.

use super::setup_home_wire::{H, ctx, has, home_again, wire_home};
use super::*;
use crate::egui_app::issues_card::rows::Fix;

pub(super) fn import(h: &mut H, rel: &str) {
    let part = super::guide_projects::workspace_root().join(rel);
    h.state_mut().state.pending.push_back(CommandKind::ImportFile(part));
    h.state_mut().state.settle();
    h.run_steps(3);
    home_again(h);
}

/// A plate around the imported part (the room on top only).
pub(super) fn around(h: &mut H) {
    let st = &mut h.state_mut().state;
    st.sync_setup_ui();
    (st.stock_ui.shape, st.stock_ui.fixed) = (0, false);
    st.stock_ui.edit = Some(crate::state::StockEdit::Fit);
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
}

/// Q3: a plate thinner than the part stands refused at its field (the
/// flagged outline and one line) and as an Issues row; the row's fix opens
/// the Stock group at the field and marks it; a thickness that fits takes
/// both away.
#[test]
fn a_thin_plate_is_refused_at_the_field_and_in_issues() {
    let mut h = wire_home(Vec2::new(1366.0, 1400.0));
    import(&mut h, "testdata/models/filleted_block.step");
    around(&mut h);
    crate::egui_app::grammar_test_util::type_into(&mut h, "Thickness", "1");
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    let thin = h.state().state.stock_ui.thin.expect("the refusal stands");
    assert!((thin[0] - 1.0).abs() < 1e-9, "the field keeps what was typed: {thin:?}");
    let line = crate::egui_app::stock_page::thin_line(thin[1], h.state().state.units());
    assert!(has(&h, &line), "one short line at the field: {line}");
    assert_eq!(crate::egui_app::stock_page::thin_drawn(), Some(true), "the field has the flagged outline");
    let rows = crate::egui_app::issues_card::rows::collect(&h.state().state);
    let setup = ctx(&h).unwrap_or_default();
    let row = rows.iter().find(|r| r.fix == Fix::SetupField(setup.clone(), crate::egui_app::stock_page::THICKNESS)).expect("an Issues row");
    assert!(row.cause.contains("at least"), "{}", row.cause);
    // The Stock header says it too: the issue mark, no claim of the size.
    let (check, line) = crate::egui_app::setup_home::wire::stock_fact(&h.state().state, ctx(&h).as_deref());
    assert_eq!(check, crate::egui_app::op_page::groups::Check::Issue, "{line}");
    assert!(line.starts_with("not taken") && !line.contains('\u{d7}'), "the summary claims no plate: {line}");
    // The fix lands on the field: the Stock group opens and the row is marked.
    h.state_mut().state.setup_groups.set_open(crate::setup_groups::HomeGroup::Stock, false);
    h.run_steps(2);
    let c = h.ctx.clone();
    crate::egui_app::issues_card::run_fix(&c, &mut h.state_mut().state, row.fix.clone());
    let _ = crate::egui_app::layout::field_mark::drawn();
    h.run_steps(3);
    assert!(h.state().state.setup_groups.is_open(crate::setup_groups::HomeGroup::Stock), "the Stock group opens");
    assert_eq!(crate::egui_app::layout::field_mark::drawn(), Some(crate::egui_app::stock_page::THICKNESS), "the field is marked");
    // A thickness that fits ends the refusal.
    let part_h = camcraft_app::stock_fit::part_bounds(&h.state().state.world, ctx(&h).as_deref()).map_or(0.0, |b| b.max.z - b.min.z);
    let ok = part_h + h.state().state.stock_ui.fit_sides[4] + 3.0;
    crate::egui_app::grammar_test_util::type_into(&mut h, "Thickness", &format!("{ok}"));
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    assert!(h.state().state.stock_ui.thin.is_none() && !has(&h, &line), "the refusal goes");
    let rows = crate::egui_app::issues_card::rows::collect(&h.state().state);
    assert!(!rows.iter().any(|r| matches!(r.fix, Fix::SetupField(..))), "and its Issues row");
}


/// Flow slice 52g: a plate has its room around the part as a mill's box
/// has: "Add sides", and each side on its own; the bottom stays at 0.
#[test]
fn a_plate_adds_sides_and_each_side_on_its_own() {
    let mut h = wire_home(Vec2::new(1366.0, 1400.0));
    import(&mut h, "testdata/models/filleted_block.step");
    around(&mut h);
    assert!(has(&h, crate::egui_app::stock_page::ADD_SIDES), "Add sides on a plate");
    assert!(has(&h, "Each side on its own"));
    h.state_mut().state.stock_ui.fit_per_side = true;
    h.run_steps(3);
    for side in ["Add -X", "Add +X", "Add -Y", "Add +Y"] {
        assert!(has(&h, side), "{side}");
    }
    assert!(!has(&h, "Add bottom"), "the plate's bottom stays on the part's");
    assert_eq!(h.state().state.stock_ui.fit_sides[4], 0.0);
}
