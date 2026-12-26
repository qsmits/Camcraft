//! #9001: generate's wiring of `verify::rapid_stack_hits` - the shank and the holder on a lateral rapid, read against the stock that stands beside or under the cutter; our own reading of the shop rule "the whole tool must clear the work on a rapid", no vendor material consulted.

use crate::cl::Toolpath;
use crate::geometry::{Triangle, slice};
use crate::stock_sim::Columns;
use crate::verify::{self, Reads, StandingStock, VerifyContext, Warning};

use super::drill_prior::PriorCell;
use super::material::FOOTPRINT_SAMPLES;
use super::rapid_copies::{self, TrueStock};

/// The raw stock that [`judge`] reads, in the frame of the path.
pub(super) struct RawStock<'a> {
    /// The solid of the raw stock (`stock_top_law::kerf_stock`). In a setup that
    /// takes its stock from an earlier one it is the box round that stock.
    pub solid: Option<&'a [Triangle]>,
    /// Its chord is known (#1056).
    pub known: bool,
    /// `material::judged_excess`.
    pub excess: f64,
    /// The true shape of a carried stock, and the places of the copies.
    pub carried: &'a TrueStock,
}

/// The solids that a carried stock is inside of, and the largest distance that
/// a true stock stands past its mesh.
pub(super) struct Carried {
    pub(super) solids: Vec<Vec<Triangle>>,
    pub(super) error: f64,
}

impl Carried {
    /// For the setup of `op_name`; `None` when no stock is carried, or when the
    /// shape or the mesh error of one of its stocks is not known. Then the box
    /// round the stock stands.
    pub(super) fn of(world: &flecs_ecs::prelude::World, op_name: &str, setup: Option<&str>) -> Option<Self> {
        let stocks = crate::rest::carried_solids(world, op_name, setup).ok().flatten()?;
        let mut error = 0.0_f64;
        for (setup, _) in &stocks {
            error = error.max(super::contour_stock::allowance(world, setup.as_deref())?);
        }
        Some(Self { solids: stocks.into_iter().map(|(_, facets)| facets).collect(), error })
    }

    /// The same in the frame of a 3+2 plane.
    pub(super) fn in_plane(&self, frame: &crate::cl::TiltedFrame) -> Self {
        Self { solids: self.solids.iter().map(|s| frame.local_facets(s)).collect(), error: self.error }
    }
}

/// Name each lateral rapid whose shank or holder meets standing stock, in
/// the frame that `cx` was judged in. An unknown chord of the raw stock gives
/// an outline, never a proof of air.
///
/// A carried stock is judged as the box round it, and a round does not fill the
/// corners of that box. So a rapid that meets the box is read against the true
/// solids too ([`Carried`]), and one that clears them is clear. The box stands
/// for each other rapid, and where the shape is not proved.
///
/// A path that a pattern folder posts at more than one place is read at each of
/// them ([`rapid_copies`]); a finding there is given back as a note that names
/// the copy.
///
/// The program ahead is cut only when the raw stock does not clear a
/// rapid. It is read on the sure grid (#6224); where a carried stock has
/// none, on the grid of this setup's own cuts over the stock that entered
/// it uncut (#7236). With neither, and in a 3+2 plane's frame (`prior` is
/// `None`), the raw stock stands, as for the cutter's own rapid law.
///
/// `excess` is `material::judged_excess`, the number that `stamp_9001` reads:
/// the mark of an unknown chord is not in it. As a number the mark would put
/// each holder through the block, and a vouch does not judge the path again.
pub(super) fn judge(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    raw: &RawStock<'_>,
    prior: Option<&mut PriorCell>,
    warns: &mut Vec<Warning>,
) -> Option<String> {
    let stock = raw.solid;
    let cx = &VerifyContext { model_excess: raw.excess, ..cx.clone() };
    let solid = stock.filter(|_| raw.known);
    let mut suspects = verify::rapid_stack_suspects(path, cx, solid, Reads::Stack);
    let mut said = None;
    if !raw.carried.has_copies() {
        if let Some(carried) = &raw.carried.carried {
            suspects = verify::rapid_stack_unproved(path, cx, &carried.solids, carried.error, &suspects, Reads::Stack);
        }
    } else if let Some(first) = stock {
        said = rapid_copies::judge(path, cx, bodies, (raw, first), &mut suspects, warns);
    }
    if suspects.is_empty() {
        return said;
    }
    // The setup's own grid starts at the top of the carried stock. A block that
    // the setup declares higher is not in it, so it proves no air there (#9049).
    let raw_top = stock.map_or(cx.stock_top_z, |s| s.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max));
    let holds_the_top = |d: &&crate::stock_sim::Dexel| d.stock_z >= raw_top - cx.z_tol;
    let dex = prior.and_then(|p| if p.sure().is_some() { p.sure() } else { p.setup_sure().filter(holds_the_top) });
    let columns = dex.map(Columns::of_grid);
    // The projected outline: a Stock source has none in its context, and
    // its region is the operation's own, not the block's.
    let outline = match (&columns, stock) {
        (None, Some(s)) => slice::project(s, FOOTPRINT_SAMPLES).ok().filter(|r| !r.is_empty()),
        _ => None,
    };
    let standing = StandingStock { solid, outline: outline.as_ref(), prior: columns.as_ref() };
    verify::rapid_stack_hits(path, cx, bodies, (&suspects, Reads::Stack), &standing, warns);
    said
}
