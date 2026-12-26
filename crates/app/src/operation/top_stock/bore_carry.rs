//! #9019: a rings bore whose first rapid ends in the stock that stands over a mouth is planned again, with that hole's entry above the stock (the #1559 carry, for each hole); our own design notes, no vendor material consulted.

use super::super::super::{GenError, Z_TOL};
use super::super::super::drill_prior::PriorCell;
use super::super::{CARRIED_STOCK_NOTE, carried, disc, dives_into};
use super::LevelStock;
use crate::cl::Toolpath;
use crate::geometry::Triangle;
use crate::machining2d::{BoreHole, BoreParams, BoreStrategy, PassStart, bore_carried, bore_started};

impl LevelStock<'_> {
    /// The bore of `p`, and the highest stock over the operation's Top
    /// that a first entry was raised over. The plain plan stays, move
    /// for move, unless one of its rapids down ends in stock. Only the
    /// holes with such a rapid are raised, so a hole that an operation
    /// ahead cleared keeps its short feed. A helical bore starts over the
    /// top of the whole stock already. Where the raised plan is refused,
    /// the plain plan stays with a note, and the rapid law blocks it.
    pub fn bore(&self, p: &BoreParams, start: PassStart, prior: &mut PriorCell) -> Result<(Toolpath, Option<f64>), GenError> {
        let mut plain = bore_started(p, start)?;
        if p.strategy != BoreStrategy::Rings || !(self.upright && self.boxed) {
            return Ok((plain, None));
        }
        let over: Vec<Option<f64>> = p.holes.iter().map(|h| self.over_mouth(p, h, &plain, prior)).collect();
        let Some(top) = over.iter().flatten().copied().reduce(f64::max) else {
            return Ok((plain, None));
        };
        match bore_carried(p, start, &over) {
            // The shared carried-stock note names the operation's Top.
            Ok(raised) if self.top.is_some_and(|t| t < top - Z_TOL) => Ok((raised, Some(top))),
            // A mouth under that Top: the note is about the hole.
            Ok(mut raised) => {
                raised.notes.push(format!(
                    "{CARRIED_STOCK_NOTE} stock stands to Z{top:.3} over the mouth of a hole - \
                     the first rapid stops above it and the tool feeds down through it"
                ));
                Ok((raised, None))
            }
            Err(GenError::Cancelled) => Err(GenError::Cancelled),
            Err(why) => {
                plain.notes.push(format!(
                    "{CARRIED_STOCK_NOTE} stock stands to Z{top:.3} over a hole, and the bore cannot start above it ({why}) - \
                     its first rapid stays under that stock; face the stock first"
                ));
                Ok((plain, None))
            }
        }
    }

    /// The stock over hole `h`, where a rapid down of `path` in that hole
    /// ends in it. The read covers the whole disc that the tool sweeps.
    fn over_mouth(&self, p: &BoreParams, h: &BoreHole, path: &Toolpath, prior: &mut PriorCell) -> Option<f64> {
        let sweep = (h.radius - p.stock_to_leave).max(self.tool_r);
        let near = beside(self.stock(), h, sweep + self.tool_r);
        let m = carried(Some(h.top_z), &disc(h.xy, sweep)?, &near, self.analytic.then_some(&mut *prior))?;
        let own = Toolpath::new(
            path.moves.iter().filter(|mv| (mv.to.x - h.xy.x).hypot(mv.to.y - h.xy.y) <= h.radius).cloned().collect(),
        );
        dives_into(&own, m, &near, prior.get(), self.tool_r).then_some(m)
    }
}

/// The facets whose XY box comes within `r` of the hole's axis: the only
/// ones that a disc in the hole can read, so a large mesh is clipped once.
fn beside(stock: &[Triangle], h: &BoreHole, r: f64) -> Vec<Triangle> {
    let reach = |c: f64, v: [f64; 3]| {
        let (lo, hi) = (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
        // A facet that no number can place is kept: the reader refuses it.
        !(lo > c + r || hi < c - r)
    };
    stock
        .iter()
        .filter(|t| reach(h.xy.x, [t.a.x, t.b.x, t.c.x]) && reach(h.xy.y, [t.a.y, t.b.y, t.c.y]))
        .copied()
        .collect()
}
