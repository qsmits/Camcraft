//! A field cut on more threads (the display's carried start, `play_carry`):
//! copies that each take a tile of whole bricks, and the join of their cuts.
//!
//! The cut region (`field_batch::region_of`) only says where a claim can matter;
//! a copy with a tile of it walks the bricks of that tile and no other. The cut
//! layers are a running max and a running min of each cell alone, so the bricks
//! of the tiles, put together, are bit for bit the ones of one walk.
//!
//! Provenance: our own design over the brick law of M7.3.

use super::field::{SdfField, BRICK};

/// A tile of the cut region: its bricks along two axes, the first and the last
/// of each, over the whole third axis.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tile {
    axes: [usize; 2],
    bricks: [(i32, i32); 2],
}

impl Tile {
    fn holds(&self, brick: [i32; 3]) -> bool {
        self.axes.iter().zip(self.bricks).all(|(a, (from, to))| (from..=to).contains(&brick[*a]))
    }
}

/// `(first, last)` in at most `n` runs of whole bricks.
fn runs((first, last): (i32, i32), n: i64) -> Vec<(i32, i32)> {
    let all = i64::from(last) - i64::from(first) + 1;
    if all < 1 {
        return Vec::new();
    }
    let n = n.clamp(1, all);
    // Each value lies in `first..=last`.
    let at = |i: i64| i64::from(first) + all * i / n;
    (0..n).filter_map(|i| Some((i32::try_from(at(i)).ok()?, i32::try_from(at(i + 1) - 1).ok()?))).collect()
}

impl SdfField {
    /// At most `n` tiles over the whole cut region, on its two longest axes.
    pub(crate) fn tiles(&self, n: usize) -> Vec<Tile> {
        let region = self.cost.region.map(|r| (r.0.div_euclid(BRICK), r.1.div_euclid(BRICK)));
        let wide = |a: usize| (i64::from(region[a].1) - i64::from(region[a].0) + 1).max(0);
        let thin = (0..3).min_by_key(|a| wide(*a)).unwrap_or(2);
        let axes = match thin {
            0 => [1, 2],
            1 => [0, 2],
            _ => [0, 1],
        };
        // Near square tiles, and never more than `n` of them.
        let n = i64::try_from(n).unwrap_or(1).max(1);
        let share = (n as f64 * wide(axes[0]) as f64 / wide(axes[1]).max(1) as f64).sqrt().floor().clamp(1.0, n as f64) as i64;
        let first = runs(region[axes[0]], share);
        let second = runs(region[axes[1]], n / i64::try_from(first.len()).unwrap_or(1).max(1));
        first.iter().flat_map(|a| second.iter().map(|b| Tile { axes, bricks: [*a, *b] })).collect()
    }

    /// This field, whose cuts reach the bricks of `tile` alone.
    pub(crate) fn in_tile(&self, tile: Tile) -> SdfField {
        let mut part = self.clone();
        for (a, (from, to)) in tile.axes.into_iter().zip(tile.bricks) {
            let r = &mut part.cost.region[a];
            *r = (r.0.max(from.saturating_mul(BRICK)), r.1.min(to.saturating_mul(BRICK).saturating_add(BRICK - 1)));
        }
        part
    }

    /// Take the bricks of `tile` from `part`, a copy that was cut there.
    pub(crate) fn join_tile(&mut self, tile: Tile, part: SdfField) {
        let layers = [(&mut self.cuts, part.cuts), (&mut self.cut_ups, part.cut_ups), (&mut self.cut_downs, part.cut_downs)];
        for (mine, theirs) in layers {
            mine.extend(theirs.into_iter().filter(|(k, _)| tile.holds(*k)));
        }
        self.cost.full.extend(part.cost.full.into_iter().filter(|(k, _)| tile.holds(*k)));
        self.bounded_cuts |= part.bounded_cuts;
    }
}
