//! Flow slice 51b (#3183): a setup's wire EDM facts as files hold them,
//! flattened into the setup's DTO. `start_holes` is absent when the setup
//! states none (every earlier file, and every setup never given any), so
//! the absent key is the whole migration and an untouched document saves
//! byte for byte as before: additive, no version step. An older reader
//! drops the key; nothing it posts reads the holes yet.
//!
//! File shape: `"start_holes": [{"at": [x, y], "made_by": {"op": "Drill1",
//! "at": [x, y]}}]`, x, y in the part frame, mm; `made_by` absent when no
//! operation is named as making the hole. An untied hole carries
//! `"part_frame": true` (second read of the final review); without it it
//! is the earlier test version's record (see `part_frame`). An older
//! version ignores the key.
//!
//! Provenance: our own file grammar; no vendor material consulted.

use flecs_ecs::prelude::{Entity, World};
use serde::{Deserialize, Serialize};

use crate::model;
use crate::setup_start_holes::{self as store, HoleTie, StartHole};

/// The wire EDM keys of one setup.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct SetupWireDto {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start_holes: Vec<StartHoleDto>,
}

/// One start hole as files hold it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct StartHoleDto {
    pub at: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_by: Option<HoleTieDto>,
    /// The untied hole's `at` is in the part frame (second read of the
    /// final review): written for every untied hole of this version.
    /// Absent on an untied hole is the earlier test version's record, whose
    /// X Y may be the setup's: not used in a setup that turns the part.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub part_frame: bool,
}

/// The operation hole that makes a start hole, as files hold it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct HoleTieDto {
    pub op: String,
    pub at: [f64; 2],
}

impl SetupWireDto {
    /// The keys of the setup `entity`, for the save.
    #[must_use]
    pub fn of(world: &World, entity: &Entity) -> Self {
        // An old untied record is marked once it is known to be in the part
        // frame: always, unless its setup turns the part (then it waits).
        let turns = model::name_of(world, entity).is_some_and(|n| crate::start_hole_tie::turns(world, Some(&n)));
        let start_holes = store::of_entity(world, entity)
            .into_iter()
            .map(|h| {
                let part_frame = h.made_by.is_none() && !(h.legacy && turns);
                StartHoleDto { at: h.at, made_by: h.made_by.map(|t| HoleTieDto { op: t.op, at: t.at }), part_frame }
            })
            .collect();
        Self { start_holes }
    }

    /// The stored holes; a list no command would accept is a corrupt
    /// file, refused by the setup's name.
    pub fn check(&self, setup: &str) -> Result<Vec<StartHole>, String> {
        let holes: Vec<StartHole> = self
            .start_holes
            .iter()
            .map(|h| StartHole { at: h.at, made_by: h.made_by.as_ref().map(|t| HoleTie { op: t.op.clone(), at: t.at }), legacy: h.made_by.is_none() && !h.part_frame })
            .collect();
        match store::invalid(&holes) {
            Some(why) => Err(format!("setup '{setup}': {why}")),
            None => Ok(holes),
        }
    }

    /// Land the keys on the setup `entity` ([`Self::check`] first).
    pub fn apply(&self, world: &World, entity: &Entity, setup: &str) -> Result<(), String> {
        store::set(world, entity, self.check(setup)?);
        Ok(())
    }
}
