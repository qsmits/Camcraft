//! What stands of the stock in a setup with "Its own stock" in the same hold
//! (#8770). The rest reads such a setup as uncut, which is the safe side for a
//! path. A probe that states the work offset needs the real height: the part
//! was not moved, so the cuts of the setups before it are in it.
//! Provenance: our own design; the walk is the one of the program sim.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{Entry, Segment, carry, segments_of};
use crate::geo2d::Point2;
use crate::rest::ahead::digest_of;
use crate::stock_sim::{Columns, SimOp, held::Held};

/// The digest of the program ahead, when a cut ahead stands in the stock of
/// `setup` behind a clip; `None` when the rest chain reads the same stock.
/// A refused carry gives `None`: it has its own refusal.
pub fn clipped_digest(world: &World, name: &str, setup: Option<&str>) -> Option<u64> {
    let segments = segments_of(world, name, setup, false);
    let (mut cut, mut behind_clip) = (false, false);
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"camcraft-standing-v1");
    for (i, s) in segments.iter().enumerate() {
        if let Some(before) = i.checked_sub(1).map(|i| &segments[i]) {
            match carry::entry(world, before.setup.as_deref(), s.setup.as_deref()).ok()? {
                Entry::Clip => behind_clip |= cut,
                Entry::Carry(turn) => h.write(format!("{turn:?}").as_bytes()),
                Entry::NewBlock => (cut, behind_clip) = (false, false),
            }
        }
        if i + 1 < segments.len() {
            cut |= s.ops.iter().any(|a| a.cut);
            h.write_u64(digest_of(&s.ops));
        }
        h.write(s.setup.as_deref().unwrap_or("").as_bytes());
        if crate::operation::write_setup_stock(world, s.setup.as_deref(), &mut h).is_none() {
            h.write_u8(0xfe);
        }
    }
    behind_clip.then(|| h.finish())
}

/// The top of the stock at `at`, and its highest top, when the program enters
/// `setup`.
///
/// # Errors
/// A refused carry or clip, a cut that the grid cannot hold, and no material
/// at `at`.
pub fn standing_top(world: &World, name: &str, setup: Option<&str>, tool_r: f64, at: [f64; 2]) -> Result<(f64, f64), String> {
    let segments = segments_of(world, name, setup, true);
    let cuts = |s: &Segment| s.ops.iter().filter(|a| a.cut && a.radius > 0.0).map(|a| a.radius).fold(f64::INFINITY, f64::min);
    let min_r = segments.iter().map(cuts).fold(tool_r, f64::min);
    let first = |s: &Segment| carry::first_carried(world, s.setup.as_deref(), min_r).map(Held::Carried);
    let mut held = first(segments.first().ok_or("no setup")?)?;
    for (i, s) in segments.iter().enumerate() {
        if let Some(before) = i.checked_sub(1).map(|i| &segments[i]) {
            match carry::entry(world, before.setup.as_deref(), s.setup.as_deref())? {
                Entry::Clip => carry::clip_to_setup_stock(&mut held, world, s.setup.as_deref(), min_r)?,
                Entry::Carry(turn) => held = Held::Carried(held.into_carried(world, before.setup.as_deref())?.carry_through(&turn)?),
                Entry::NewBlock => held = first(s)?,
            }
        }
        if i + 1 == segments.len() {
            break;
        }
        for a in s.ops.iter().filter(|a| a.cut) {
            let op = [SimOp { moves: &a.moves, radius: a.radius, ball: a.ball, cone: a.cone, corner: a.corner }];
            if a.drill { held.simulate_drill(&op)? } else { held.simulate(&op)? }
        }
    }
    let grid = held.into_tops()?;
    let cols = Columns::of_grid(&grid);
    let tops = (0..cols.ny()).flat_map(|iy| (0..cols.nx()).map(move |ix| (ix, iy))).map(|(ix, iy)| cols.top_at(ix, iy));
    let highest = tops.filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max);
    // A column that is cut through keeps the depth of the cutter: a finite top
    // at or below the floor, where no material stands.
    let floor = crate::setup_stock::effective_stock_aabb(world, setup).map(|b| b.min.z).ok_or("the setup has no stock")?;
    cols.top_over(Point2::new(at[0], at[1]))
        .filter(|z| z.is_finite() && *z > floor + 1e-6)
        .map(|top| (top, highest))
        .ok_or_else(|| format!("no stock stands at the probe center ({:.2}, {:.2}) after the cuts before this setup", at[0], at[1]))
}
