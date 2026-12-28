//! Where the probe of "Probe work offset" touches (#6645, #8755, #8770): the
//! stock that stands in its setup when the program gets there.
//! Provenance: our own design; split out of `job.rs` for the 400-line law.

use flecs_ecs::prelude::World;

use super::super::carried_stock::Incoming;
use super::{GenError, OpParams};
use crate::geo2d::Point2;
use crate::stock_sim::{Columns, Dexel, auto_cell};

/// Whether the operation is the probe that a setup manages.
fn is_setup_probe(world: &World, op_name: &str) -> bool {
    !op_name.is_empty() && crate::model::find_by_name(world, op_name).is_some_and(|e| crate::model::operation_meta_of(world, &e).setup_work_offset_probe)
}

/// Give the setup probe its target, and raise the clearance over the stock.
/// Returns the highest top of the stock where cuts stand behind a clip: the
/// probe is judged on that stock, not on the uncut block of its setup.
/// `incoming` is the stock carried in, and whether its grid is not to be read.
/// Each grid read here has a cell for `tool_r`, the radius of the probe: a cell of
/// a large cutter alone can read a wall beside the touch as its height (#9266).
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
    let standing = crate::rest::standing_stock(world, op_name, setup, tool_r).map_err(refuse)?;
    let highest = |grid: &Dexel| {
        let cols = Columns::of_grid(grid);
        let tops = (0..cols.ny()).flat_map(|iy| (0..cols.nx()).map(move |ix| (ix, iy))).map(|(ix, iy)| cols.top_at(ix, iy));
        tops.filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max)
    };
    // A column that is cut through keeps the depth of the cutter: a finite top
    // at or below the floor, where no material stands. On a long stock the cell
    // is larger than the probe needs, and the height is not the one of a column (#9432).
    let top_at = |grid: &Dexel, x: f64, y: f64, floor: f64| {
        grid.touch_top(Point2::new(x, y), floor, auto_cell(tool_r, 0.0, 0.0)).map_err(|why| {
            let long = grid.nx.max(grid.ny) as f64 * grid.cell;
            refuse(format!(
                "the height of the stock at the probe center ({x:.2}, {y:.2}) is not known: the stock is {long:.0} mm long, so it is read in steps of {:.2} mm, and {why} - use a shorter stock, or turn off 'Probe work offset' in this setup",
                grid.cell
            ))
        })
    };
    if let Some(incoming) = incoming {
        let carried = match &standing {
            Some(grid) => Some((Some(highest(grid)), crate::rest::bounds_in(grid, incoming.block).map(|b| (b, grid.clone())))),
            None if crate::rest::carried_placed_digest(world, op_name, setup).is_some() => {
                crate::rest::carried_placed_body(world, op_name, setup, tool_r, incoming.block).map_err(refuse)?.map(|b| (None, Some(b)))
            }
            // No copy of a folder is ahead: the reading, and so the stamp, of before #9266.
            None if crate::rest::cuts_ahead(world, op_name, setup) => {
                Some((None, crate::rest::carried_stock_body(world, op_name, setup, tool_r, incoming.block).map_err(refuse)?))
            }
            None => None,
        };
        if let Some((judged, body)) = carried {
            let ((bmin, bmax), grid) = body.ok_or_else(|| refuse("setup-managed 'Probe work offset' has no verified incoming carried stock".to_owned()))?;
            let cx = 0.5 * (bmin.x + bmax.x);
            let cy = 0.5 * (bmin.y + bmax.y);
            let top_z = top_at(&grid, cx, cy, bmin.z)?
                .ok_or_else(|| refuse(format!("incoming carried stock has no solid top surface at probe center ({cx:.2}, {cy:.2})")))?;
            *target = [cx, cy, top_z];
            *clearance = clearance.max(top_z + 25.0);
            return Ok(judged);
        }
    }
    let (mut at, stock_top) = crate::commands::setup_probe::stock_surface_target(world, setup).map_err(refuse)?;
    let mut judged = None;
    if let Some(grid) = standing {
        // The face of the block is exact; the grid says only what was cut off.
        let floor = crate::setup_stock::effective_stock_aabb(world, setup).map(|b| b.min.z).ok_or_else(|| refuse("the setup has no stock".to_owned()))?;
        let top = top_at(&grid, at[0], at[1], floor)?
            .ok_or_else(|| refuse(format!("no stock stands at the probe center ({:.2}, {:.2}) after the cuts before this setup", at[0], at[1])))?;
        at[2] = at[2].min(top);
        judged = Some(highest(&grid).min(stock_top));
    }
    *target = at;
    *clearance = clearance.max(stock_top + 25.0);
    Ok(judged)
}
