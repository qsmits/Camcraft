//! The cached result of generating an operation ([`Toolpath`]), a
//! component of [`super`], moved here whole for the 400-line rule when
//! it took the pose signature (#7511).
//!
//! Provenance: our own domain model; no vendor material.

use flecs_ecs::prelude::*;

use crate::cl::Toolpath as ClPath;
use crate::verify::Warning;

/// The cached result of generating an operation: the path plus the
/// warnings `verify` attached to it. Deleting the operation entity frees
/// both through the Rust-owned drop hooks (AGENTS.md resource invariant).
/// `sig` is the path's [`crate::path_sig::of`], computed once in
/// [`Toolpath::new`], the only way to build one (the field is private),
/// so the program-ahead digest reads it per frame without a clone
/// (#109 review B1). The cache is written whole, never edited in place.
/// `pose` is [`crate::path_sig::poses`], kept the same way: the reading
/// of Rotary Flow's stepdown (#7511) also depends on the tool's pose.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Toolpath {
    pub path: SharedPath,
    pub warnings: Vec<Warning>,
    sig: u64,
    pose: u64,
}

impl Toolpath {
    #[must_use]
    pub fn new(path: ClPath, warnings: Vec<Warning>) -> Self {
        let sig = crate::path_sig::of(&path.moves);
        let pose = crate::path_sig::poses(&path.moves);
        Self { path: path.into(), warnings, sig, pose }
    }

    /// The stored signature of `path` (see the type's doc).
    #[must_use]
    pub fn path_sig(&self) -> u64 {
        self.sig
    }

    /// The stored signature of the poses of `path`: each move's tool axis
    /// and C angle, which [`Self::path_sig`] does not hold.
    #[must_use]
    pub fn pose_sig(&self) -> u64 {
        self.pose
    }
}

impl Default for Toolpath {
    fn default() -> Self {
        Self::new(ClPath::default(), Vec::new())
    }
}

/// A path that several worlds hold at one time (`document_copy::twin`): a clone is a
/// count, and a change makes a copy of its own first. It reads as the path itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SharedPath(std::sync::Arc<ClPath>);

impl SharedPath {
    /// The path itself, without a copy when nobody else holds it.
    #[must_use]
    pub fn into_path(self) -> ClPath {
        std::sync::Arc::unwrap_or_clone(self.0)
    }
}

impl PartialEq<ClPath> for SharedPath {
    fn eq(&self, other: &ClPath) -> bool {
        *self.0 == *other
    }
}

impl From<ClPath> for SharedPath {
    fn from(path: ClPath) -> Self {
        Self(std::sync::Arc::new(path))
    }
}

impl std::ops::Deref for SharedPath {
    type Target = ClPath;

    fn deref(&self) -> &ClPath {
        &self.0
    }
}

impl std::ops::DerefMut for SharedPath {
    fn deref_mut(&mut self) -> &mut ClPath {
        std::sync::Arc::make_mut(&mut self.0)
    }
}
