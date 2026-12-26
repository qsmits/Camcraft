//! The plate that a copy of a pattern folder stands on with the first place (#9212): past its edge that copy meets nothing.
//!
//! A copy that is as far away as the stock is wide has a block of its own. A nearer copy stands on the plate of the first place, for
//! two blocks beside each other are at least one block apart along an axis. After an earlier setup that proves nothing, and the reader
//! asks `rest::one_part` too (#9319).
//!
//! Provenance: our own document model of the pattern folders (#3012).

use super::copies::V;

/// Float noise of a size (mm).
const SAME: f64 = 1e-6;

/// One plate holds the first place and the copy at `at`: nothing stands past its edge.
#[derive(Clone, Copy)]
pub(super) struct Plate {
    at: V,
    /// x0, x1, y0, y1 of the plate.
    block: [f64; 4],
    bottom: f64,
}

/// The shift is shorter than the block along each axis.
pub(super) fn in_one_block(at: V, block: [f64; 4]) -> bool {
    at[0].abs() < block[1] - block[0] - SAME && at[1].abs() < block[3] - block[2] - SAME
}

impl Plate {
    /// The plate of the copy at `at`; none for a copy that can have a block of its own.
    pub(super) fn of(at: V, block: [f64; 4], bottom: f64) -> Option<Self> {
        in_one_block(at, block).then_some(Self { at, block, bottom })
    }

    /// The part of the plate that this copy sees in the plate of the first one.
    pub(super) fn shared(&self) -> (f64, f64, f64, f64) {
        let [x0, x1, y0, y1] = self.block;
        (x0.max(x0 - self.at[0]), x1.min(x1 - self.at[0]), y0.max(y0 - self.at[1]), y1.min(y1 - self.at[1]))
    }

    /// Its numbers, for a key.
    pub(super) fn numbers(&self) -> impl Iterator<Item = f64> {
        self.at.into_iter().chain(self.block).chain([self.bottom])
    }
}
