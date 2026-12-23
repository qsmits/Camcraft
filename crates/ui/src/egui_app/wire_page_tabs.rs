//! The Wire Contour's Tabs group (flow slice 52): the tabs that hold the
//! freed piece (#539, #1148; their cut-off condition is the pass plan's
//! stop row), the statement that it is caught, the two statements of an open cut-off that only the Agie post reads (#3996),
//! and when the tabs are cut off - a word, not a field (Q10).
//!
//! Provenance: our own UI over our own wire parameters (general wire EDM
//! practice, cited in `motion::wire_edm`); no vendor text.

use super::super::fields::*;
use super::super::layout::grammar;
use camcraft_app::operation::wire_defaults;
use camcraft_app::operation::{WireContourOp, WireSide};

fn tab_fields(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &Cx<'_>) {
    let (u, setup) = (cx.u, cx.op_ctx.as_deref());
    let mut on = p.tabs.is_some();
    check_row(ui, "Hold with tabs", &mut on);
    if !on {
        p.tabs = None;
        return;
    }
    // Flow slice 52d: one tab, its width from the plate, the main cut's
    // condition for the cut-off and a place on a long side - all changeable.
    if p.tabs.is_none() {
        p.tabs = Some(wire_defaults::tab_defaults(world, setup, cx.tool_name, cx.op_src, p));
    }
    let thick = wire_defaults::thickness(world, setup, cx.op_src, p);
    let Some(t) = p.tabs.as_mut() else { return };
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
        let width = t.width.get_or_insert(wire_defaults::TAB_WIDTH_MIN);
        prop_row(ui, "Tab width", |ui| num(ui, u, width));
        if let Some(th) = thick.filter(|th| (wire_defaults::tab_width(*th) - *width).abs() < 1e-9) {
            grammar::result(ui, &format!("{} \u{d7} thickness {} \u{2192} {} {}", wire_defaults::TAB_WIDTH_SHARE, units::len(th, u, 3), units::len(*width, u, 3), u.suffix()));
        }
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
    // The cut-off condition is the stop row of the pass plan (slice 52b).
    // Q10: when the tabs are cut follows the side that stays; while skims
    // and tabs are refused together, that is always right after the main cut.
    grammar::value(ui, "Cut off", "after the main cut");
}

/// The rows of the Tabs group.
pub(super) fn fields(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &Cx<'_>) {
    let setup = cx.op_ctx.as_deref();
    tab_fields(ui, world, p, cx);
    check_row(ui, "Freed piece captured", &mut p.capture);
    hint(ui, "state that the freed piece is caught by a slug catcher, magnet or the machine's slug retention before allowing it to drop");
    // Agie-only: only the Agie Wire EDM post reads these two statements.
    if matches!(p.side, WireSide::Left | WireSide::Right) && super::super::agie_inspection::agie_job(world, setup) {
        check_row(ui, "Both pieces clamped through all passes", &mut p.both_pieces_restrained);
        check_row(ui, "Stock centered in installed XY travel", &mut p.stock_centered_in_xy_travel);
        hint(ui, "The Agie Wire EDM job requires both clamps to hold independently until all trims finish. Center the stock on both installed travel midpoints and clear the wire corridors at both ends.");
    }
}
