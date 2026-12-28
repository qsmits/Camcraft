//! #9636: the feeds of a face to size that nobody gave. They are those of its
//! tool for the material of the stock: the feed of the row in force
//! (`cutting_rows::row_in`), whose speed the operation runs, and a quarter of it
//! to plunge, the share of the start values 300 and 1200. Neither is above those
//! start values, which a face to size had before: a faster tool does not raise
//! them here. A feed that somebody gave stays as it is.
//!
//! Provenance: our own rule over this repo's cutting-data rows.

use flecs_ecs::prelude::World;

use super::{CommandError, FaceToSizeSpec};
use crate::cutting_rows::row_in;

/// The most that a feed gets that nobody gave: the start value of a new operation.
const MOST: f64 = 1200.0;
/// The plunge feed as a share of the cutting feed.
const PLUNGE_SHARE: f64 = 0.25;

/// The cutting and the plunge feed (mm/min) that `spec` runs on the active setup.
/// The plunge feed that nobody gave is at most that of the tool, and at most 300,
/// also under a higher cutting feed. `None`: a feed is missing, and the tool states none.
#[must_use]
pub fn face_to_size_feeds(world: &World, spec: &FaceToSizeSpec) -> Option<(f64, f64)> {
    if let (Some(feed), Some(plunge)) = (spec.feed(), spec.plunge_feed()) {
        return Some((feed, plunge));
    }
    let tool = crate::model::find_by_name(world, spec.tool()).and_then(|e| crate::model::tool_of(world, &e))?;
    let material = crate::stock_material::in_force(world, crate::setup::active(world).as_deref());
    let usable = |f: f64| (f.is_finite() && f > 0.0).then_some(f);
    let its = row_in(&tool, material).and_then(|r| usable(r.feed)).or_else(|| usable(tool.feed))?.min(MOST);
    let feed = spec.feed().unwrap_or(its);
    Some((feed, spec.plunge_feed().unwrap_or_else(|| plunge_of(feed.min(its)))))
}

/// The plunge feed of the cutting feed `feed`: whole mm/min, rounded down. It is at
/// least 1, because a post can write less as F0, and never above `feed`.
fn plunge_of(feed: f64) -> f64 {
    (PLUNGE_SHARE * feed + 1e-6).floor().max(1.0).min(feed)
}

/// [`face_to_size_feeds`], or the refusal.
pub(super) fn or_refuse(world: &World, spec: &FaceToSizeSpec) -> Result<(f64, f64), CommandError> {
    face_to_size_feeds(world, spec)
        .ok_or_else(|| CommandError::Needs(format!("face to size needs a feed and a plunge feed: the tool '{}' states no feed", spec.tool())))
}

/// The numbers that somebody gave, by their names in the file. A feed that nobody gave is that of
/// the tool, and follows it.
pub(super) fn stated(spec: &FaceToSizeSpec) -> Vec<String> {
    let given = [("feed", spec.feed.is_some()), ("plunge_feed", spec.plunge_feed.is_some()), ("stepover", true), ("stepdown", true)];
    given.into_iter().filter(|(_, given)| *given).map(|(what, _)| what.to_owned()).collect()
}
