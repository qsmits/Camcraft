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
//! A face to size has the marks, and so has each new milling operation for which nobody gave a
//! feed ([`takes`]; the window, `add_operation` and their like say so). Its stored numbers are the
//! ones that a new operation always had, so nothing makes it faster than before. An operation that
//! becomes another kind runs its stored numbers, by the rules of that kind.
//!
//! A command that writes an operation back reads the stored one
//! (`model::stored_operation_of`). A door that hands parameters to `EditOperationParams`
//! gives their feeds, whatever the numbers are; one that edits another field says so
//! (`EditOperationParams::giving`).
//!
//! Provenance: our own rule over this repo's cutting-data rows.

use std::cell::RefCell;
use std::collections::HashMap;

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

/// Which of the two feeds of an operation nobody gave.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenFeeds {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub feed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plunge_feed: bool,
}

impl OpenFeeds {
    /// Nobody gave a feed.
    pub const BOTH: Self = Self { feed: true, plunge_feed: true };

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

/// Can an operation with the parameters `p` have the marks? Each mill kind with a cutting and a
/// plunge feed can. Not a Drill and a Thread: the post refuses more than their tool states, and they
/// have a rule of their own (`operation::feed_rating`). Not a Slot Undercut: its cutter states no
/// feed for the undercut, and both of its feeds are start values that the user sets.
#[must_use]
pub fn takes(p: &OpParams) -> bool {
    pair(p).is_some()
}

/// Set the marks of the operation `entity`; without a mark it has no component, and only a kind
/// that can have them does ([`takes`]).
pub fn set(world: &World, entity: &Entity, open: OpenFeeds) {
    let view = entity.entity_view(world);
    if open.any() && view.try_get::<&Operation>(|o| takes(&o.params)).unwrap_or_default() {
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

/// The cutting and the plunge feed of a kind that can have the marks. A change of kind drops them
/// (`ChangeOperationKind`).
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

/// The cutting and the plunge feed of a kind that can have the marks.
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

/// The least feed of a tool that holds a new operation. A tool that states less leaves it at the start
/// value: the entry of a pocket can take a tenth of the feed, and a post in inches writes less than
/// F0.005 as F0. A Face has no such entry, and stays as #9636 has it.
const LEAST: f64 = 10.0;

/// [`cap`] for an operation with the parameters `p`. `None`: the tool holds nothing.
#[must_use]
pub fn holds(p: &OpParams, cap: Option<f64>) -> Option<f64> {
    cap.filter(|feed| *feed >= LEAST || matches!(p, OpParams::Face { .. }))
}

/// The feeds that the stored operation `op` runs when its tool has the numbers of `tool`.
#[must_use]
pub fn with_tool(world: &World, op: &Operation, open: OpenFeeds, tool: &Tool) -> Option<(f64, f64)> {
    let cap = holds(&op.params, cap(tool, crate::stock_material::in_force(world, op.setup.as_deref())));
    pair(&op.params).map(|stored| capped(stored, open, cap))
}

/// Lower the open feeds of `p` to what they run with the tool `tool` on the setup `setup`.
pub fn lower(world: &World, p: &mut OpParams, open: OpenFeeds, tool: &str, setup: Option<&str>) {
    let Some(stored) = pair(p).filter(|_| open.any()) else { return };
    let cap = holds(p, cap_of(world, tool, setup));
    put(p, capped(stored, open, cap));
}

type Caps = HashMap<(usize, String, Option<String>), Option<f64>>;

thread_local! {
    static CAPS: RefCell<Option<Caps>> = const { RefCell::new(None) };
}

/// While it lives, the cap of a tool on a setup is worked out one time on this thread. For
/// code that reads many operations and changes nothing of the document (a list that is
/// drawn).
pub struct OneLook(bool);

impl OneLook {
    #[must_use]
    pub fn new() -> Self {
        Self(CAPS.with_borrow_mut(|caps| caps.is_none() && caps.insert(Caps::new()).is_empty()))
    }
}

impl Default for OneLook {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for OneLook {
    fn drop(&mut self) {
        if self.0 {
            CAPS.take();
        }
    }
}

fn cap_of(world: &World, tool: &str, setup: Option<&str>) -> Option<f64> {
    let look = || {
        let tool = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e))?;
        cap(&tool, crate::stock_material::in_force(world, setup))
    };
    let key = (std::ptr::from_ref(world).addr(), tool.to_owned(), setup.map(str::to_owned));
    if let Some(known) = CAPS.with_borrow(|caps| caps.as_ref().and_then(|c| c.get(&key).copied())) {
        return known;
    }
    let cap = look();
    CAPS.with_borrow_mut(|caps| {
        if let Some(caps) = caps {
            caps.insert(key, cap);
        }
    });
    cap
}

/// The stored operation `op` with the feeds that it runs.
#[must_use]
pub fn running(world: &World, mut op: Operation, open: OpenFeeds) -> Operation {
    let (tool, setup) = (op.tool.clone(), op.setup.clone());
    lower(world, &mut op.params, open, &tool, setup.as_deref());
    op
}

/// Which of the two feeds of `p` stands at the address `at`: for a field of a page, which
/// knows the number that it writes and not its name.
#[must_use]
pub fn feed_at(p: &mut OpParams, at: usize) -> OpenFeeds {
    let here = |v: &f64| std::ptr::from_ref(v).addr() == at;
    feeds_mut(p).map_or_else(OpenFeeds::default, |(f, d)| OpenFeeds { feed: here(f), plunge_feed: here(d) })
}

/// The feeds that a parameter patch names.
#[must_use]
pub fn named(patch: &serde_json::Value) -> OpenFeeds {
    let has = |key: &str| patch.get(key).is_some_and(|v| !v.is_null());
    OpenFeeds { feed: has("feed"), plunge_feed: has("plunge_feed") }
}
