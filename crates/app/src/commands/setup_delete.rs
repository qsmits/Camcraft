//! Setup deletion and its guards, split from commands::setup (#398).
//! Provenance: our own design over general re-clamp practice; no vendor implementation inspected.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::setup::StockSnap;
use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::{CopiedStock, STOCK_NAME, SetupDef, StockDef, LEGACY_WCS_NAMES, Wcs};
use crate::setup;

/// Delete a setup, its private furniture, and its claim on the program.
/// Refused while any operation still machines in it.
pub struct DeleteSetup {
    name: String,
    def: SetupDef,
    /// Furniture that goes with the setup: entities this setup alone
    /// names. Shared legacy names (`Stock`, `G54`..) and anything
    /// another setup points at are NOT deleted.
    stock: Option<StockSnap>,
    /// The owned WCS: its name, placement and (#1720) flipped axes.
    wcs: Option<crate::setup_origin::Snapshot>,
    prev_active: Option<String>,
    /// Flow slice 51b: the setup's start holes, put back by undo.
    holes: Vec<crate::setup_start_holes::StartHole>,
}

impl DeleteSetup {
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, name)
            .ok_or_else(|| CommandError::NotFound(name.to_string()))?;
        let def = entity
            .entity_view(world)
            .try_get::<&SetupDef>(|d| d.clone())
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a setup")))?;
        // Refusal: an operation that would orphan its own program
        // position. `belongs` is the single predicate the order law uses.
        // #155: a Pause / Home entry of its list holds it the same way.
        for (op_name, op_e) in crate::program_entry::sequence(world) {
            let declared = crate::program_entry::declared_setup(world, &op_e);
            if setup::belongs(world, declared.as_deref(), name) {
                return Err(CommandError::Invalid(format!(
                    "'{op_name}' machines in '{name}' - move or delete it first"
                )));
            }
        }
        // #316: a setup placed relative to this one would lose the setup
        // its edits follow - refused by name, like an operation.
        // #1862: a DXF profile lies on this setup's stock - it is not
        // deleted with the setup behind the user's back.
        if let Some(profile) = crate::sketch::placed_in(world, Some(name)).first() {
            return Err(CommandError::Invalid(format!(
                "the DXF profile '{profile}' is placed in '{name}' - delete it first"
            )));
        }
        if let Some(child) = crate::setup_relative::dependents(world, name).first() {
            return Err(CommandError::Invalid(format!(
                "'{child}' is placed relative to '{name}' - unlink it first"
            )));
        }
        let owned = |n: &str| {
            n != STOCK_NAME
                && !LEGACY_WCS_NAMES.contains(&n)
                && !setup::is_furniture_of_other(world, n, name)
        };
        let stock = if owned(&def.stock) {
            model::find_by_name(world, &def.stock).and_then(|e| {
                model::stock_def_of(world, &e).map(|shape| StockSnap {
                    name: def.stock.clone(),
                    shape,
                    location: model::transform_of(world, &e).unwrap_or_default(),
                    facets: model::facets_of(world, &e).unwrap_or_default(),
                    coarse_mm: crate::model_fidelity::chord_of(world, &e),
                    file_tolerance: crate::model_fidelity::file_tolerance_of(world, &e),
                    coarse_cause: crate::model_fidelity::cause_of(world, &e),
                    hole: crate::mesh_open::hole_of(world, &e),
                    material: crate::stock_material::of_entity(world, &e),
                    proposed: crate::stock_proposal::is_proposed(world, &e),
                    copied: e.entity_view(world).has(CopiedStock),
                })
            })
        } else {
            None
        };
        let wcs = if owned(&def.wcs) {
            model::find_by_name(world, &def.wcs)
                .filter(|e| model::is_wcs(world, e))
                .and_then(|e| {
                    let flip = crate::setup_wcs_flip::of_entity(world, &e);
                    model::transform_of(world, &e).map(|loc| (def.wcs.clone(), loc, flip, crate::setup_origin::source(world, &e)))
                })
        } else {
            None
        };
        Ok(DeleteSetup {
            name: name.to_string(),
            def,
            stock,
            wcs,
            prev_active: setup::active(world),
            holes: crate::setup_start_holes::of_entity(world, &entity),
        })
    }
}

/// What a document would lose with its only setup `name`. A document without a
/// named setup has one all the same: the shared stock, the shared work zero
/// and the document's machine and post. Empty when the setup is just that, so
/// it can go and the document posts as before, but for the setup's name.
#[must_use]
pub fn only_setup_holds(world: &World, name: &str) -> Vec<&'static str> {
    let Some(def) = setup::def_of(world, name) else { return Vec::new() };
    let shared = SetupDef {
        stock: STOCK_NAME.to_owned(),
        wcs: LEGACY_WCS_NAMES[0].to_owned(),
        datum_from: String::new(),
        work_offset: setup::document_work_offset(world),
        part_alignment: None,
        machine: None,
        post: None,
        post_source: Default::default(),
        relative_to: None,
        stock_source: None,
        post_options: None,
        post_properties: None,
        nose_to_axis: None,
        workholding_max_rpm: None,
        sheet_job: None,
        part_in_spindle: None,
        trunnion_pivot: None,
        work_datum: None,
        wcs_from_pivot: None,
        order: def.order,
    };
    let parts = [
        ("its machine", def.machine != shared.machine),
        ("its post", def.post != shared.post || def.post_source != shared.post_source || def.post_options != shared.post_options || def.post_properties != shared.post_properties),
        ("its stock", def.stock != shared.stock),
        ("its work zero", def.wcs != shared.wcs || def.work_offset != shared.work_offset),
    ];
    let mut out: Vec<&'static str> = parts.into_iter().filter(|(_, own)| *own).map(|(what, _)| what).collect();
    if !crate::setup_start_holes::of(world, name).is_empty() {
        out.push("its start holes");
    }
    if out.is_empty() && def != (SetupDef { datum_from: def.datum_from.clone(), ..shared }) {
        out.push("its settings");
    }
    out
}

impl Command for DeleteSetup {
    fn apply(&self, world: &World) {
        if let Some(s) = &self.stock
            && let Some(e) = model::find_by_name(world, &s.name)
        {
            model::remove(world, &e);
        }
        if let Some((wname, ..)) = &self.wcs
            && let Some(e) = model::find_by_name(world, wname)
        {
            model::remove(world, &e);
        }
        if let Some(e) = model::find_by_name(world, &self.name) {
            model::remove(world, &e);
        }
        // The active-setup singleton is left pointing where it pointed:
        // `setup::active`'s existence fallback makes a deleted name read
        // as the first remaining setup, exactly the law.
    }

    fn invert(&self, world: &World) {
        let entity = model::spawn(world, &self.name);
        entity.entity_view(world).set(self.def.clone());
        crate::setup_start_holes::set(world, &entity, self.holes.clone());
        if let Some(s) = &self.stock {
            let e = model::spawn(world, &s.name);
            model::set_transform(world, &e, s.location);
            model::set_facets(world, &e, s.facets.clone());
            crate::model_fidelity::set_with_reason(world, &e, s.coarse_mm, s.file_tolerance, s.coarse_cause);
            crate::mesh_open::set(world, &e, s.hole.as_deref());
            e.entity_view(world).set(StockDef {
                shape: s.shape.clone(),
            });
            crate::stock_material::land_entity(world, &e, s.material);
            crate::stock_proposal::land_entity(world, &e, s.proposed);
            if s.copied {
                e.entity_view(world).add(CopiedStock);
            }
        }
        if let Some((wname, loc, flip, source)) = &self.wcs {
            let e = model::spawn(world, wname);
            e.entity_view(world).add(Wcs);
            model::set_transform(world, &e, *loc);
            crate::setup_origin::set_source(world, &e, *source);
            crate::setup_wcs_flip::set(world, &e, *flip);
        }
        setup::set_active(world, self.prev_active.clone());
    }
}
