//! The 'Do not touch' guard on the emitter's links (#7407): with a
//! keep-out set, every retract, cylinder index and plunge the emitter
//! writes is read against it, and a link that comes within the clearance
//! is refused by name, with the remedy (`Keepout::link`).
//!
//! Provenance: our own (#7407); the keep-out law is `rotary_keepout`'s.

use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::super::rotary_keepout::Keepout;
use super::Emitter;

impl<'a> Emitter<'a> {
    /// The same emitter, its links held clear of `keep` (#7407).
    pub(in super::super) fn keeping(mut self, keep: Option<&'a Keepout>) -> Self {
        self.keep = keep;
        self
    }

    /// The link chord `a..b` of ball centres read against the keep-out;
    /// always clear when none is set.
    pub(super) fn kept(&self, a: Point3, b: Point3) -> Result<(), GenError> {
        self.keep.map_or(Ok(()), |k| k.link(self.ax, self.kind, &[a, b]))
    }
}
