//! A setup's start holes (flow slice 51b, #3183): the points in the part
//! frame where a wire EDM setup has a hole for the wire to be threaded
//! through, as a fact of the setup. A hole may say which hole of which
//! operation makes it (`made_by`); this slice stores and reads that tie
//! but never writes it. The generators do not read the store yet: a Wire
//! Contour still takes its start from its own picks.
//!
//! Stored as one component on the setup entity; absent is no start holes
//! (every earlier file, and every setup never given any). Each number
//! must be finite and inside [`MAX_COORD_MM`]; at most
//! [`MAX_START_HOLES`] holes. A list breaking either is refused by name,
//! at the command and at the open.
//!
//! Provenance: our own design (flow-v2 design 3.3, wire EDM setup); the
//! need for threading holes is general wire EDM practice from the
//! machine-tool handbooks. No vendor material consulted.

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::*;

use crate::model;

/// The most start holes one setup may state: far past any plate, so a
/// runaway list is refused rather than stored.
pub const MAX_START_HOLES: usize = 1000;

/// The largest coordinate a start hole may state, mm: past any wire
/// machine's travel, so a typo (an extra zero) is refused, not stored.
pub const MAX_COORD_MM: f64 = 100_000.0;

/// The hole of an operation that makes a start hole: the operation's
/// name and the x, y of that hole in the part frame, mm.
#[derive(Debug, Clone, PartialEq)]
pub struct HoleTie {
    pub op: String,
    pub at: [f64; 2],
}

/// One start hole: x, y in the part frame, mm, and what makes it.
#[derive(Debug, Clone, PartialEq)]
pub struct StartHole {
    pub at: [f64; 2],
    pub made_by: Option<HoleTie>,
    /// Read from a file without the part-frame mark (the earlier test
    /// version stored an untied hole's setup X Y): see
    /// `start_hole_tie::Placed::legacy`. Every hole written now is false.
    pub legacy: bool,
}

/// The start holes of one setup, on the setup entity; never empty (an
/// empty list is the component's absence).
#[derive(Component, Debug, Clone, PartialEq, Default)]
pub struct SetupStartHoles(pub Vec<StartHole>);

fn bad_point(what: &str, at: [f64; 2]) -> Option<String> {
    for (axis, v) in ["x", "y"].into_iter().zip(at) {
        if !v.is_finite() {
            return Some(format!("{what}: {axis} is not a finite number ({v})"));
        }
        if v.abs() > MAX_COORD_MM {
            return Some(format!("{what}: {axis} {v} mm is past any machine (at most {MAX_COORD_MM} mm)"));
        }
    }
    None
}

/// Why `holes` cannot be a setup's start holes; `None` when they can.
/// The answer names the hole (1-based) and the number.
#[must_use]
pub fn invalid(holes: &[StartHole]) -> Option<String> {
    if holes.len() > MAX_START_HOLES {
        return Some(format!("{} start holes are more than a setup may state (at most {MAX_START_HOLES})", holes.len()));
    }
    for (i, h) in holes.iter().enumerate() {
        let what = format!("start hole {}", i.saturating_add(1));
        if let Some(why) = bad_point(&what, h.at) {
            return Some(why);
        }
        if let Some(tie) = &h.made_by {
            if tie.op.trim().is_empty() {
                return Some(format!("{what} is made by an operation without a name"));
            }
            if let Some(why) = bad_point(&format!("{what}, the hole of '{}'", tie.op), tie.at) {
                return Some(why);
            }
        }
    }
    None
}

/// The start holes stored on `entity` (empty when it states none).
#[must_use]
pub fn of_entity(world: &World, entity: &Entity) -> Vec<StartHole> {
    entity.entity_view(world).try_get::<&SetupStartHoles>(|s| s.0.clone()).unwrap_or_default()
}

/// The start holes of the setup named `setup` (empty when it states
/// none or no such setup exists).
#[must_use]
pub fn of(world: &World, setup: &str) -> Vec<StartHole> {
    model::find_by_name(world, setup).map(|e| of_entity(world, &e)).unwrap_or_default()
}

/// Store `holes` on `entity`; an empty list removes the component. A pure
/// write: callers validate first ([`invalid`]).
pub fn set(world: &World, entity: &Entity, holes: Vec<StartHole>) {
    let view = entity.entity_view(world);
    if holes.is_empty() {
        view.remove(world.component::<SetupStartHoles>());
    } else {
        view.set(SetupStartHoles(holes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hole(x: f64, y: f64) -> StartHole {
        StartHole { at: [x, y], made_by: None, legacy: false }
    }

    #[test]
    fn finite_holes_in_range_pass_and_others_are_named() {
        assert_eq!(invalid(&[hole(1.0, -2.0)]), None);
        let why = invalid(&[hole(0.0, 0.0), hole(f64::NAN, 0.0)]).unwrap_or_default();
        assert!(why.contains("start hole 2") && why.contains("x is not a finite"), "{why}");
        let why = invalid(&[hole(0.0, 2.0e5)]).unwrap_or_default();
        assert!(why.contains("start hole 1") && why.contains("y 200000"), "{why}");
        let tied = StartHole { at: [0.0, 0.0], made_by: Some(HoleTie { op: "Drill1".into(), at: [f64::INFINITY, 0.0] }), legacy: false };
        let why = invalid(&[tied]).unwrap_or_default();
        assert!(why.contains("the hole of 'Drill1'"), "{why}");
        let many = vec![hole(0.0, 0.0); MAX_START_HOLES + 1];
        assert!(invalid(&many).is_some_and(|w| w.contains("more than a setup may state")));
    }
}
