//! The earlier cuts that still stand in a wire cut's plate (#8360): the
//! earlier Wire Contours of the setup, and by name each earlier operation whose
//! cuts the wire laws cannot read.
//! Provenance: our own glue over the sim crate's wire laws.

use flecs_ecs::prelude::*;

use crate::geometry::Triangle;
use crate::model;
use crate::operation::{OpParams, SrcRef};
use crate::verify::wire::{CutSide, PriorCut, TabbedCut};

use super::others::cut_side;
use super::{cutoff_from, op_z_span};

/// The earlier setups whose cuts still stand in the stock of `setup`,
/// nearest first (#8360): a carry ("what the setup before leaves behind"),
/// or the clip of a setup in the same hold ("its own stock" there keeps the
/// earlier cuts, `setup_stock`). A setup with no unsuppressed operation is
/// never entered (`stock_sim_carry::walk`), so it is skipped without moving
/// `cur`; a cutting setup in a different hold with its own stock starts a
/// new block and ends the walk.
pub(in crate::operation) fn standing_setups(world: &World, setup: Option<&str>) -> Vec<String> {
    use crate::setup_stock::{between, same_hold, StockSource};
    let Some(mut cur) = crate::setup::effective(world, setup) else { return Vec::new() };
    let names = crate::setup::names(world);
    let Some(cur_pos) = names.iter().position(|n| *n == cur) else { return Vec::new() };
    let cutting: Vec<Option<String>> = crate::setup::operation_order(world)
        .iter()
        .filter_map(|(_, e)| model::operation_of(world, e))
        .filter(|op| !op.suppressed)
        .map(|op| crate::setup::effective(world, op.setup.as_deref()))
        .collect();
    let mut out = Vec::new();
    for prev in names[..cur_pos].iter().rev() {
        if !cutting.iter().any(|s| s.as_deref() == Some(prev.as_str())) {
            continue;
        }
        if between(world, prev, &cur) == StockSource::FromPrevious || same_hold(world, prev, &cur) {
            out.push(prev.clone());
            cur = prev.clone();
        } else {
            break;
        }
    }
    out
}

pub(super) struct OwnedPriorCut {
    name: String,
    path: crate::cl::Toolpath,
    kerf_offset: f64,
    skim_offsets: Vec<f64>,
    side: CutSide,
    tabbed: Option<TabbedCut>,
    taper: bool,
    z_span: (f64, f64),
}

impl OwnedPriorCut {
    pub(super) fn as_ref(&self) -> PriorCut<'_> {
        PriorCut {
            name: &self.name, path: &self.path, kerf_offset: self.kerf_offset,
            skim_offsets: &self.skim_offsets, side: self.side, tabbed: self.tabbed.as_ref(), taper: self.taper, z_span: self.z_span,
        }
    }
}

/// Why a cut is not judged behind drillings whose holes have no known place.
pub(super) fn unplaced(names: &[String]) -> String {
    format!("the plate is not judged: the holes of {} cannot be placed in this setup (no toolpath, a tilted cut, or the part on its side) - generate it, or suppress it", names.join(", "))
}

/// The earlier wire cuts of the setup, in program order. A drilling whose holes
/// the laws place in this setup is not refused here: its holes are taken out at
/// their real diameter (`others::earlier_cuts`).
///
/// # Errors
/// An earlier operation whose cuts the wire laws cannot read, by name.
pub(super) fn prior_cuts(
    world: &World,
    e: &Entity,
    setup: Option<&str>,
    stock: Option<&[Triangle]>,
) -> Result<Vec<OwnedPriorCut>, String> {
    let cur_setup = crate::setup::effective(world, setup);
    let standing = standing_setups(world, setup);
    let mut out = Vec::new();
    for (other_name, other_e) in crate::setup::operation_order(world) {
        if other_e == *e {
            break;
        }
        let Some(other) = model::operation_of(world, &other_e) else { continue };
        if other.suppressed {
            continue;
        }
        let drill = matches!(other.params, OpParams::Drill { .. });
        if drill && super::others::drill_placed(world, setup, &other_name, &other_e)? {
            continue;
        }
        let other_setup = crate::setup::effective(world, other.setup.as_deref());
        let standing_in = other_setup.as_deref().filter(|s| standing.iter().any(|c| c == s));
        if standing_in.is_none() && other_setup != cur_setup {
            continue;
        }
        if drill {
            return Err(unplaced(&[model::operation_label(world, &other_name, &other_e)]));
        }
        if let Some(s) = standing_in {
            return Err(format!(
                "the wire laws cannot judge the stock left by earlier {} operation '{other_name}' in setup '{s}'",
                other.params.kind()
            ));
        }
        let OpParams::WireContour(ow) = &other.params else {
            return Err(format!(
                "the wire laws cannot judge the remaining stock: earlier {} operation '{other_name}' cuts outside the wire laws",
                other.params.kind()
            ));
        };
        let cache = model::toolpath_of(world, &other_e).ok_or_else(|| {
            format!("the wire laws cannot judge the remaining stock: earlier wire cut '{other_name}' has no toolpath - generate it first")
        })?;
        let cond = super::super::wire_op::condition_of(world, other.setup.as_deref(), &other.tool, ow)?;
        let tabbed = cutoff_from(ow, &cache.path)?.map(|s| TabbedCut { cutoff: s.cutoff, skims: s.skims });
        let o_hs = super::super::resolve_params(world, other.setup.as_deref(), Some(&other.src), &other.params)?;
        let z_span = if super::super::wire_sketch::selected(&other.src, &other.params) {
            let sk = super::super::wire_sketch::resolve_geometry(world, &other, &o_hs, None)?;
            (sk.stock.min.z, sk.stock.max.z)
        } else {
            if matches!(other.src, SrcRef::Stock) {
                return Err(format!(
                    "the wire laws cannot judge the remaining stock: earlier wire cut '{other_name}' is taken from the stock"
                ));
            }
            let o_mat = super::super::material::material_of(world, other.setup.as_deref(), &other.src).map_err(|err| err.to_string())?;
            op_z_span(&o_hs, &o_mat.facets, stock, Some(&other_name))?
        };
        out.push(OwnedPriorCut {
            name: other_name,
            path: cache.path,
            kerf_offset: cond.wire_diameter * 0.5 + cond.gap,
            skim_offsets: cond.skims.iter().map(|s| s.wire_diameter * 0.5 + s.gap).collect(),
            side: cut_side(ow.side),
            tabbed,
            taper: ow.taper_deg != 0.0 || ow.four_axis.is_some(),
            z_span,
        });
    }
    Ok(out)
}
