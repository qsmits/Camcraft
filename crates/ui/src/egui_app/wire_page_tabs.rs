//! The Wire Contour's Tabs group (flow slice 52): the tabs that hold the
//! freed piece (#539, #1148), the statement that it is caught, the two
//! statements of an open cut-off that only the Agie post reads (#3996),
//! and when the tabs are cut off - a word, not a field (Q10).
//!
//! Provenance: our own UI over our own wire parameters (general wire EDM
//! practice, cited in `motion::wire_edm`); no vendor text.

use super::super::fields::*;
use super::super::layout::grammar;
use super::condition_field;
use camcraft_app::operation::{WireContourOp, WireSide, WireTabs};

fn tab_fields(ui: &mut Ui, u: Unit, tabs: &mut Option<WireTabs>, ids: &[String]) {
    let mut on = tabs.is_some();
    check_row(ui, "Hold with tabs", &mut on);
    if !on {
        *tabs = None;
        return;
    }
    let t = tabs.get_or_insert_with(WireTabs::default);
    let mut stated = t.count.is_some();
    check_row(ui, "Tab count stated", &mut stated);
    if stated {
        let count = t.count.get_or_insert(1);
        prop_row(ui, "Tab count", |ui| drag_row(ui, count, 0..=u32::MAX, super::super::fields::numeric::Field::new(1.0)));
    } else {
        t.count = None;
    }
    let mut stated = t.width.is_some();
    check_row(ui, "Tab width stated", &mut stated);
    if stated {
        prop_row(ui, "Tab width", |ui| num(ui, u, t.width.get_or_insert(1.0)));
    } else {
        t.width = None;
    }
    let mut remove = None;
    for (i, xy) in t.at.iter_mut().enumerate() {
        prop_row(ui, &format!("Tab {} X", i + 1), |ui| num(ui, u, &mut xy[0]));
        prop_row(ui, &format!("Tab {} Y", i + 1), |ui| num(ui, u, &mut xy[1]));
        prop_row(ui, "Tab position", |ui| {
            if button(ui, format!("Remove tab position {}", i + 1)).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        t.at.remove(i);
    }
    prop_row(ui, "Tab positions", |ui| {
        if button_enabled(ui, t.at.len() < 1024, "Add tab position").clicked() {
            t.at.push([0.0, 0.0]);
        }
    });
    hint(ui, "state one world XY position on the profile per tab; the count, width and cut-off condition must be stated before generation");
    condition_field(ui, "Tab cut-off condition", &mut t.cutoff_condition, ids);
    // Q10: when the tabs are cut follows the side that stays; while skims
    // and tabs are refused together, that is always right after the main cut.
    grammar::value(ui, "Cut off", "after the main cut");
}

/// The rows of the Tabs group.
pub(super) fn fields(ui: &mut Ui, world: &World, u: Unit, p: &mut WireContourOp, setup: Option<&str>) {
    let ids = operation::wire_op::conditions_of(world, setup);
    tab_fields(ui, u, &mut p.tabs, &ids);
    check_row(ui, "Freed piece captured", &mut p.capture);
    hint(ui, "state that the freed piece is caught by a slug catcher, magnet or the machine's slug retention before allowing it to drop");
    // Agie-only: only the Agie Wire EDM post reads these two statements.
    if matches!(p.side, WireSide::Left | WireSide::Right) && super::super::agie_inspection::agie_job(world, setup) {
        check_row(ui, "Both pieces clamped through all passes", &mut p.both_pieces_restrained);
        check_row(ui, "Stock centered in installed XY travel", &mut p.stock_centered_in_xy_travel);
        hint(ui, "The Agie Wire EDM job requires both clamps to hold independently until all trims finish. Center the stock on both installed travel midpoints and clear the wire corridors at both ends.");
    }
}
