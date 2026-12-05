//! The parts of an operation stamp (#4479): one digest for each group of
//! inputs beside the combined `GenStamp`, so a Stale state can say which
//! input moved. The combined digest keeps its bytes; the parts only explain.
//! Provenance: our own staleness design (design note of #4479).

use std::hash::{DefaultHasher, Hasher};

/// A group of the inputs that a generation reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StampPart {
    /// The salt, the generator-output version and the law tags of a kind.
    Version,
    /// The tool, its numbers and the machine conditions it cuts with.
    Tool,
    /// The parameters of the operation, except its heights.
    Params,
    /// The heights of the operation and what each resolves to.
    Heights,
    /// The source geometry: models, sketches and picks.
    Geometry,
    /// The stock of the setup.
    Stock,
    /// The setup: work offset, alignment, machine and post.
    Setup,
    /// The area controls (boundaries, containment, do-not-touch).
    Area,
    /// The program ahead of the operation.
    Prior,
}

impl StampPart {
    /// Every part, in file order.
    pub const ALL: [StampPart; 9] = [
        StampPart::Version,
        StampPart::Tool,
        StampPart::Params,
        StampPart::Heights,
        StampPart::Geometry,
        StampPart::Stock,
        StampPart::Setup,
        StampPart::Area,
        StampPart::Prior,
    ];

    /// The order in which a Stale reason asks: a cause before its effect
    /// (a moved stock moves each height measured from it), a user edit
    /// before the version of CamCraft (decision D2 of #4479).
    pub const ASK_ORDER: [StampPart; 9] = [
        StampPart::Tool,
        StampPart::Params,
        StampPart::Geometry,
        StampPart::Stock,
        StampPart::Setup,
        StampPart::Heights,
        StampPart::Area,
        StampPart::Prior,
        StampPart::Version,
    ];

    /// The key in the project file. Never renamed: a saved key that no
    /// build knows is ignored on load.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            StampPart::Version => "version",
            StampPart::Tool => "tool",
            StampPart::Params => "params",
            StampPart::Heights => "heights",
            StampPart::Geometry => "geometry",
            StampPart::Stock => "stock",
            StampPart::Setup => "setup",
            StampPart::Area => "area",
            StampPart::Prior => "prior",
        }
    }

    /// The part of a file key, `None` for a key that this build does not know.
    #[must_use]
    pub fn from_key(k: &str) -> Option<StampPart> {
        Self::ALL.into_iter().find(|p| p.key() == k)
    }

    pub(crate) const fn index(self) -> usize {
        match self {
            StampPart::Version => 0,
            StampPart::Tool => 1,
            StampPart::Params => 2,
            StampPart::Heights => 3,
            StampPart::Geometry => 4,
            StampPart::Stock => 5,
            StampPart::Setup => 6,
            StampPart::Area => 7,
            StampPart::Prior => 8,
        }
    }
}

/// One digest for each part. `None`: the record does not know the part
/// (a file of a build without it). An unknown part is never "moved".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartStamps([Option<u64>; 9]);

impl PartStamps {
    #[must_use]
    pub fn get(&self, p: StampPart) -> Option<u64> {
        self.0.get(p.index()).copied().flatten()
    }

    pub fn set(&mut self, p: StampPart, v: u64) {
        if let Some(slot) = self.0.get_mut(p.index()) {
            *slot = Some(v);
        }
    }

    /// The parts that both sides know and that differ, in `ASK_ORDER`.
    #[must_use]
    pub fn moved(&self, live: &PartStamps) -> Vec<StampPart> {
        StampPart::ASK_ORDER
            .into_iter()
            .filter(|&p| matches!((self.get(p), live.get(p)), (Some(a), Some(b)) if a != b))
            .collect()
    }

    /// Both sides know all nine parts, and each of them differs.
    #[must_use]
    pub fn all_moved(&self, live: &PartStamps) -> bool {
        self.moved(live).len() == StampPart::ALL.len()
    }
}

/// Feeds each write to the combined stream and to the stream of the current
/// part. `finish` is the combined digest: byte for byte the digest of a
/// plain `DefaultHasher` that got the same writes.
#[derive(Clone, Debug)]
pub struct StampHasher {
    combined: DefaultHasher,
    parts: [DefaultHasher; 9],
    part: StampPart,
}

impl Default for StampHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl StampHasher {
    /// A new stream; the writes go to `Params` until a part is set.
    #[must_use]
    pub fn new() -> Self {
        Self {
            combined: DefaultHasher::new(),
            parts: std::array::from_fn(|_| DefaultHasher::new()),
            part: StampPart::Params,
        }
    }

    /// Send the next writes to `p`; returns the part before.
    pub fn set_part(&mut self, p: StampPart) -> StampPart {
        std::mem::replace(&mut self.part, p)
    }

    /// Run `f` with the writes going to `p`, then go back to the part before.
    pub fn scoped<R>(&mut self, p: StampPart, f: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.set_part(p);
        let r = f(self);
        self.set_part(before);
        r
    }

    /// Start a new combined stream that opens with the digest so far (the
    /// area block of `op_stamp`). The part streams continue; the digest is
    /// not written to a part.
    pub fn rebase(&mut self) {
        let d = self.combined.finish();
        self.combined = DefaultHasher::new();
        self.combined.write_u64(d);
    }

    /// The digest of each part so far.
    #[must_use]
    pub fn parts(&self) -> PartStamps {
        let mut out = PartStamps::default();
        for p in StampPart::ALL {
            if let Some(h) = self.parts.get(p.index()) {
                out.set(p, h.finish());
            }
        }
        out
    }

    fn both(&mut self, f: impl Fn(&mut DefaultHasher)) {
        f(&mut self.combined);
        if let Some(h) = self.parts.get_mut(self.part.index()) {
            f(h);
        }
    }
}

impl Hasher for StampHasher {
    fn finish(&self) -> u64 {
        self.combined.finish()
    }
    fn write(&mut self, bytes: &[u8]) {
        self.both(|h| h.write(bytes));
    }
    fn write_u8(&mut self, i: u8) {
        self.both(|h| h.write_u8(i));
    }
    fn write_u16(&mut self, i: u16) {
        self.both(|h| h.write_u16(i));
    }
    fn write_u32(&mut self, i: u32) {
        self.both(|h| h.write_u32(i));
    }
    fn write_u64(&mut self, i: u64) {
        self.both(|h| h.write_u64(i));
    }
    fn write_u128(&mut self, i: u128) {
        self.both(|h| h.write_u128(i));
    }
    fn write_usize(&mut self, i: usize) {
        self.both(|h| h.write_usize(i));
    }
    fn write_i8(&mut self, i: i8) {
        self.both(|h| h.write_i8(i));
    }
    fn write_i16(&mut self, i: i16) {
        self.both(|h| h.write_i16(i));
    }
    fn write_i32(&mut self, i: i32) {
        self.both(|h| h.write_i32(i));
    }
    fn write_i64(&mut self, i: i64) {
        self.both(|h| h.write_i64(i));
    }
    fn write_i128(&mut self, i: i128) {
        self.both(|h| h.write_i128(i));
    }
    fn write_isize(&mut self, i: isize) {
        self.both(|h| h.write_isize(i));
    }
}

#[cfg(test)]
#[path = "stamp_parts_tests.rs"]
mod tests;
