//! #9636: the feeds of an operation that nobody gave ([`OpenFeeds`]), and the feeds that it
//! runs ([`running`]).
//!
//! The stored parameters are the numbers that an operation always had: a face to size
//! without given feeds stores 1200 and 300 mm/min, and each rule that moves a stored feed
//! runs on them as for each other operation. Only what runs is lower: at most the feed
//! that the tool gives for the material in force, and a quarter of that to plunge. It is
//! worked out where an operation is read (`model::operation_of`), as the speed is. So a
//! row, a tool or a material that changes needs no word here, and what runs is never
//! above the stored number, also where a mark is lost or old.
//!
//! A command that writes an operation back reads the stored one
//! (`model::stored_operation_of`).
//!
//! Provenance: our own rule over this repo's cutting-data rows.

use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Component, Entity, World};
use serde::{Deserialize, Serialize};

use crate::cutting_rows::row_in;
use crate::model;
use crate::operation::OpParams;
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};

/// The most that a feed runs that nobody gave: the start value of a new operation.
pub const MOST: f64 = 1200.0;
/// The plunge feed as a share of the cutting feed.
const PLUNGE_SHARE: f64 = 0.25;

/// Which of the two feeds of a milling operation nobody gave.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenFeeds {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub feed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plunge_feed: bool,
}

impl OpenFeeds {
    #[must_use]
    pub fn any(self) -> bool {
        self.feed || self.plunge_feed
    }

    /// Those that `given` does not name.
    #[must_use]
    pub fn without(self, given: Self) -> Self {
        Self { feed: self.feed && !given.feed, plunge_feed: self.plunge_feed && !given.plunge_feed }
    }
}

/// The marks of the operation `entity`.
#[must_use]
pub fn of(world: &World, entity: &Entity) -> OpenFeeds {
    entity.entity_view(world).try_get::<&OpenFeeds>(|o| *o).unwrap_or_default()
}

/// Set the marks of the operation `entity`; without a mark it has no component.
pub fn set(world: &World, entity: &Entity, open: OpenFeeds) {
    let view = entity.entity_view(world);
    if open.any() {
        view.set(open);
    } else {
        view.remove(world.component::<OpenFeeds>());
    }
}

/// The plunge feed of the cutting feed `feed`: whole mm/min, rounded down. It is at
/// least 1, because a post can write less as F0, and never above `feed`.
#[must_use]
pub fn plunge_of(feed: f64) -> f64 {
    (PLUNGE_SHARE * feed.min(MOST) + 1e-6).floor().max(1.0).min(feed)
}

fn usable(feed: f64) -> Option<f64> {
    (feed.is_finite() && feed > 0.0).then_some(feed)
}

/// The most that an open feed runs on `tool` in `material`: the feed of the row in force,
/// else that of the tool. A tool that states less than 1 mm/min gives 1, because a post
/// can write less as F0. `None`: the tool states no feed.
#[must_use]
pub fn cap(tool: &Tool, material: Option<WorkMaterial>) -> Option<f64> {
    row_in(tool, material).and_then(|r| usable(r.feed)).or_else(|| usable(tool.feed)).map(|f| f.max(1.0))
}

/// The cutting and the plunge feed of a milling kind that has the two.
fn feeds_mut(p: &mut OpParams) -> Option<(&mut f64, &mut f64)> {
    match p {
        OpParams::Face { feed, plunge_feed, .. }
        | OpParams::Contour { feed, plunge_feed, .. }
        | OpParams::Pocket { feed, plunge_feed, .. }
        | OpParams::Adaptive2D { feed, plunge_feed, .. }
        | OpParams::Offset2D { feed, plunge_feed, .. }
        | OpParams::VCarve { feed, plunge_feed, .. }
        | OpParams::Engrave { feed, plunge_feed, .. }
        | OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Circular { feed, plunge_feed, .. }
        | OpParams::Slot { feed, plunge_feed, .. }
        | OpParams::TrochoidalSlot { feed, plunge_feed, .. }
        | OpParams::Trace { feed, plunge_feed, .. }
        | OpParams::Pocket3D { feed, plunge_feed, .. }
        | OpParams::Finish3D { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::RotaryOffset { feed, plunge_feed, .. }
        | OpParams::MultiAxisRough { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. }
        | OpParams::Bore { feed, plunge_feed, .. } => Some((feed, plunge_feed)),
        _ => None,
    }
}

/// The cutting and the plunge feed of a kind that can have a mark.
#[must_use]
pub fn pair(p: &OpParams) -> Option<(f64, f64)> {
    feeds_mut(&mut p.clone()).map(|(f, d)| (*f, *d))
}

/// Write the two feeds of `p`.
pub fn put(p: &mut OpParams, (feed, plunge): (f64, f64)) {
    if let Some((f, d)) = feeds_mut(p) {
        (*f, *d) = (feed, plunge);
    }
}

/// The feeds that run where `stored` are the stored ones.
#[must_use]
pub fn capped((feed, plunge): (f64, f64), open: OpenFeeds, cap: Option<f64>) -> (f64, f64) {
    let Some(cap) = cap else { return (feed, plunge) };
    let runs = if open.feed { feed.min(cap) } else { feed };
    (runs, if open.plunge_feed { plunge.min(plunge_of(runs.min(cap))) } else { plunge })
}

/// Lower the open feeds of `p` to what they run with the tool `tool` on the setup `setup`.
pub fn lower(world: &World, p: &mut OpParams, open: OpenFeeds, tool: &str, setup: Option<&str>) {
    let Some((feed, plunge)) = feeds_mut(p).filter(|_| open.any()) else { return };
    let tool = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e));
    let cap = tool.and_then(|t| cap(&t, crate::stock_material::in_force(world, setup)));
    (*feed, *plunge) = capped((*feed, *plunge), open, cap);
}

/// The stored operation `op` with the feeds that it runs.
#[must_use]
pub fn running(world: &World, mut op: Operation, open: OpenFeeds) -> Operation {
    let (tool, setup) = (op.tool.clone(), op.setup.clone());
    lower(world, &mut op.params, open, &tool, setup.as_deref());
    op
}

/// What `params` mean for the stored operation `prev` with the marks `open`. Who edits an
/// operation read the running feeds: an open feed that is still that number, or the
/// stored one, is not an edit. Each other number is given.
pub(crate) fn taken(world: &World, prev: &Operation, open: OpenFeeds, mut params: OpParams) -> (OpParams, OpenFeeds) {
    let (Some(stored), Some(new)) = (pair(&prev.params), pair(&params)) else { return (params, OpenFeeds::default()) };
    if !open.any() {
        return (params, open);
    }
    let runs = pair(&running(world, prev.clone(), open).params).unwrap_or(stored);
    let left = |open: bool, new: f64, runs: f64, stored: f64| open && (new.to_bits() == runs.to_bits() || new.to_bits() == stored.to_bits());
    let open = OpenFeeds { feed: left(open.feed, new.0, runs.0, stored.0), plunge_feed: left(open.plunge_feed, new.1, runs.1, stored.1) };
    put(&mut params, (if open.feed { stored.0 } else { new.0 }, if open.plunge_feed { stored.1 } else { new.1 }));
    (params, open)
}

/// The feeds that a parameter patch names.
#[must_use]
pub fn named(patch: &serde_json::Value) -> OpenFeeds {
    let has = |key: &str| patch.get(key).is_some_and(|v| !v.is_null());
    OpenFeeds { feed: has("feed"), plunge_feed: has("plunge_feed") }
}
