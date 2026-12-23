//! The Wire Contour's Passes group (flow slice 52): the main cut's machine
//! condition, the skim passes after it (#538, #1148) and, behind
//! "Advanced", the no-core burnout (#540).
//!
//! Provenance: our own UI over our own wire parameters (general wire EDM
//! practice, cited in `motion::wire_edm`); no vendor text.

use super::super::fields::*;
use super::super::op_tabs::adv;
use super::condition_field;
use camcraft_app::operation::{WireContourOp, WireSkim, SKIMS_MAX};

fn skim_fields(ui: &mut Ui, skims: &mut Vec<WireSkim>, ids: &[String]) {
    let len = skims.len();
    let mut remove = None;
    let mut swap = None;
    for (i, skim) in skims.iter_mut().enumerate() {
        let n = i + 1;
        condition_field(ui, &format!("Skim {n} condition"), &mut skim.condition, ids);
        check_row(ui, &format!("Skim {n} reverse"), &mut skim.reverse);
        prop_row(ui, &format!("Skim {n} order"), |ui| {
            ui.vertical(|ui| {
                if button_enabled(ui, i > 0, format!("Move skim {n} up")).clicked() {
                    swap = Some((i, i.saturating_sub(1)));
                }
                if button_enabled(ui, n < len, format!("Move skim {n} down")).clicked() {
                    swap = Some((i, n));
                }
                if button(ui, format!("Remove skim {n}")).clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        skims.remove(i);
    } else if let Some((a, b)) = swap {
        skims.swap(a, b);
    }
    prop_row(ui, "Skim passes", |ui| {
        if button_enabled(ui, skims.len() < SKIMS_MAX, "Add skim").clicked() {
            skims.push(WireSkim { condition: String::new(), reverse: false });
        }
    });
    hint(ui, "skims run in list order after the rough cut; choose each pass's condition from the machine, and reverse its travel if required");
}

/// The rows of the Passes group, or (`adv(SEC_PASSES)`) its Advanced rows.
pub(super) fn fields(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &mut Cx<'_>) {
    if cx.tab == adv(SEC_PASSES) {
        burnout(ui, cx.u, &mut p.burnout);
        return;
    }
    // The conditions the op's machine states; one it no longer states
    // stays visible, named as such, until another is picked.
    let ids = operation::wire_op::conditions_of(world, cx.op_ctx.as_deref());
    condition_field(ui, "Condition", &mut p.condition, &ids);
    hint(ui, "the machine's EDM condition states the spark gap, and the mounted wire tool states the wire diameter; the path stands wire radius + gap off the profile");
    skim_fields(ui, &mut p.skims, &ids);
}

/// #540: no-core burnout - the pocket's interior burnt out by offset
/// rings, the wire at least the clearance from the walls.
fn burnout(ui: &mut Ui, u: Unit, burnout: &mut Option<f64>) {
    let mut on = burnout.is_some();
    check_row(ui, "Burn out the pocket (no core)", &mut on);
    match (on, burnout.as_mut()) {
        (true, Some(c)) => {
            prop_row(ui, "Wall clearance", |ui| num(ui, u, c));
        }
        (true, None) => *burnout = Some(0.5),
        (false, _) => *burnout = None,
    }
    hint(ui, "a burnout leaves no slug to drop; the wall clearance may not be under the kerf offset (wire radius + gap)");
}
