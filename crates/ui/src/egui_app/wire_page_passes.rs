//! The Wire Contour's Passes group (flow slice 52): the pass plan as one
//! table (`plan`, slice 52b) and, behind "Advanced", the no-core burnout
//! (#540).
//!
//! Provenance: our own UI over our own wire parameters (general wire EDM
//! practice, cited in `motion::wire_edm`); no vendor text.

use super::super::fields::*;
use super::super::op_tabs::adv;
use super::plan::{self, Plan};
use camcraft_app::operation::WireContourOp;
use camcraft_app::tools::ToolKind;

/// The rows of the Passes group, or (`adv(SEC_PASSES)`) its Advanced rows.
pub(super) fn fields(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &mut Cx<'_>) {
    if cx.tab == adv(SEC_PASSES) {
        burnout(ui, cx.u, &mut p.burnout);
        return;
    }
    let setup = cx.op_ctx.as_deref();
    let conds = plan::conditions(world, setup);
    // The mounted wire states the radius; the condition states the gap.
    let wire = cx.tool.filter(|t| t.kind == ToolKind::Wire).map(|t| t.diameter);
    let agie = super::super::agie_inspection::agie_job(world, setup);
    plan::draw(ui, p, &Plan { conds: &conds, wire, agie, u: cx.u });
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
