//! The `picks` value of Face, Trace, Engrave and Trochoidal Slot (#2832):
//! the start and exit picks every cutting kind has, plus the depth
//! ladder's mode, which these four kinds have no `links` object to hold,
//! and Face's row direction (#7910), which only Face reads.
//!
//! Why here and not a field of its own: each literal of the four variants
//! already fills `picks` with `Default::default()`, so a new literal on
//! any branch builds with the remainder ladder and never names the mode
//! (`docs/decisions/2832-equal-steps-four-ops.md`). The mode is read only
//! through `OpParams::equal_steps`.
//!
//! Provenance: our own parameter model (#2012's equal-steps ladder); no
//! vendor material.

use crate::path_picks::PathPicks;

/// The start and exit picks of a kind with a depth ladder and no links,
/// and that ladder's mode. Derefs to the picks, so every pick reader
/// reads it as the `PathPicks` of any other kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LadderPicks {
    /// The user's start and exit picks (#1448).
    pub path: PathPicks,
    /// The equal-steps depth ladder (#2012, #2832): `false` (the default)
    /// is the remainder ladder every earlier file holds.
    pub equal_steps: bool,
    /// Which way a Face's rows run (#7910, F4): `AlongX` (the default) is
    /// every earlier file; a new Face states `Auto`. Every other kind
    /// ignores it.
    pub face_rows: crate::machining2d::FaceRows,
    /// A Face made since the first-five-minutes walk (#7910): its rows
    /// are spaced evenly over the band (the stepover only goes down), and
    /// its entry rapids down to just over the stock that stands and feeds
    /// only the last bit (`machining2d::FaceLaw`). `false` is every
    /// earlier file, to the byte. Every other kind ignores it.
    pub fitted: bool,
}

impl LadderPicks {
    /// No pick, the remainder ladder, and rows in the automatic direction:
    /// what a new Face starts from (#7910).
    #[must_use]
    pub fn auto_rows() -> Self {
        Self { face_rows: crate::machining2d::FaceRows::Auto, fitted: true, ..Self::default() }
    }
}

impl From<PathPicks> for LadderPicks {
    fn from(path: PathPicks) -> Self {
        Self { path, ..Self::default() }
    }
}

impl std::ops::Deref for LadderPicks {
    type Target = PathPicks;
    fn deref(&self) -> &PathPicks {
        &self.path
    }
}

impl std::ops::DerefMut for LadderPicks {
    fn deref_mut(&mut self) -> &mut PathPicks {
        &mut self.path
    }
}
