//! Where the probe of "Probe work offset" touches (#6645, #8755, #8770): the
//! stock that stands in its setup when the program gets there.
//! Provenance: our own design; split out of `job.rs` for the 400-line law.

use flecs_ecs::prelude::World;

use super::super::carried_stock::Incoming;
use super::{GenError, OpParams};

/// Whether the operation is the probe that a setup manages.
fn is_setup_probe(world: &World, op_name: &str) -> bool {
    !op_name.is_empty() && crate::model::find_by_name(world, op_name).is_some_and(|e| crate::model::operation_meta_of(world, &e).setup_work_offset_probe)
}

/// Give the setup probe its target, and raise the clearance over the stock.
/// Returns the highest top of the stock where cuts stand behind a clip: the
/// probe is judged on that stock, not on the uncut block of its setup.
/// `incoming` is the stock carried in, and whether its grid is not to be read.
pub(super) fn aim(world: &World, op_name: &str, setup: Option<&str>, (incoming, distrust_prior): (Option<&Incoming>, bool), tool_r: f64, params: &mut OpParams, clearance: &mut f64) -> Result<Option<f64>, GenError> {
    let OpParams::Probe { target, .. } = params else { return Ok(None) };
    if !is_setup_probe(world, op_name) {
        return Ok(None);
    }
    let refuse = |e: String| GenError::Invalid(format!("{op_name}: {e}"));
    if let Some(incoming) = incoming.filter(|_| distrust_prior) {
        return Err(refuse(format!(
            "setup-managed 'Probe work offset' cannot use declared stock beyond carried stock from '{}'",
            incoming.origin.as_deref().unwrap_or("prior setup")
        )));
    }
    let clipped = crate::rest::clipped_digest(world, op_name, setup).is_some();
    if let Some(incoming) = incoming.filter(|_| !clipped && crate::rest::cuts_ahead(world, op_name, setup)) {
        let ((bmin, bmax), dexel) = crate::rest::carried_stock_body(world, op_name, setup, tool_r, incoming.block)
            .map_err(refuse)?
            .ok_or_else(|| refuse("setup-managed 'Probe work offset' has no verified incoming carried stock".to_owned()))?;
        let cx = 0.5 * (bmin.x + bmax.x);
        let cy = 0.5 * (bmin.y + bmax.y);
        let top_z = crate::stock_sim::Columns::of_grid(&dexel)
            .top_over(crate::geo2d::Point2::new(cx, cy))
            .filter(|z| z.is_finite() && *z > bmin.z)
            .ok_or_else(|| refuse(format!("incoming carried stock has no solid top surface at probe center ({cx:.2}, {cy:.2})")))?;
        *target = [cx, cy, top_z];
        *clearance = clearance.max(top_z + 25.0);
        return Ok(None);
    }
    let (mut at, stock_top) = crate::commands::setup_probe::stock_surface_target(world, setup).map_err(refuse)?;
    let mut judged = None;
    if clipped {
        // The face of the block is exact; the grid says only what was cut off.
        let (top, highest) = crate::rest::standing_top(world, op_name, setup, tool_r, [at[0], at[1]]).map_err(refuse)?;
        at[2] = at[2].min(top);
        judged = Some(highest.min(stock_top));
    }
    *target = at;
    *clearance = clearance.max(stock_top + 25.0);
    Ok(judged)
}
