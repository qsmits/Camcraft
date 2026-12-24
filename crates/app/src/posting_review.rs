//! Operation-level post-review refusals (#1517, #4718).

use flecs_ecs::prelude::*;

use super::GateProblemKind;
use crate::model;
use crate::operation::types::SrcRef;
use crate::schema::Operation;

/// #8206: an operation whose setup reference gives it no frame to post in.
/// - A name that is neither a setup nor the owner of a work offset: the
///   moves would post in the frame of nothing. A file older than v54 may
///   name a setup that is gone and still hold its work offset (`Gone/WCS`,
///   #342): that operation has its zero, and it posts as before.
/// - A name with a control character (the one rule of #8065), whatever it
///   finds: a line break in it can make records in the post's stream. The
///   load refuses a setup of such a name, but not a reference to none, and
///   that reference can still find a work offset of its name.
///
/// The name is quoted: the reason stays one line. No name is the first
/// setup, never missing.
pub(crate) fn missing_setup_problem(world: &World, key: &str, entity: &Entity) -> Option<String> {
    let setup = model::operation_of(world, entity)?.setup?;
    if camcraft_tools::tool_name::has_refused_character(&setup) {
        return Some(format!("{key}: its setup name {setup:?} has a control character - move the operation to a setup with a plain name"));
    }
    if crate::setup::exists(world, &setup) || crate::setup::wcs_entity(world, Some(&setup)).is_some() {
        return None;
    }
    Some(format!("{key}: its setup {setup:?} is not in this document - move the operation to a setup that is"))
}

/// #8206: a declared setup reference of a row that is not an operation -
/// an entry, a pattern folder, a profile - checked at every door that
/// reads it. The name must be a setup of this document: a reference to
/// none posts moves in the frame of nothing. No work-offset exemption
/// here: `setup::exists` is false for a `Gone/WCS` entity, so an entry
/// of a gone setup is refused whatever its name owns (#8206).
pub(crate) fn declared_setup_problem(world: &World, key: &str, kind: &str, declared: &str) -> Option<String> {
    if camcraft_tools::tool_name::has_refused_character(declared) {
        return Some(format!("{key}: its setup name {declared:?} has a control character - move the {kind} to a setup with a plain name"));
    }
    if crate::setup::exists(world, declared) {
        return None;
    }
    Some(format!("{key}: its setup {declared:?} is not in this document - move the {kind} to a setup that is"))
}

/// #8206: the declared setup of an operation's profile source
/// (`SrcRef::Entity`), read when the generation is staged: a profile of
/// a gone setup cuts in the frame of nothing.
pub(crate) fn profile_source_problem(world: &World, op: &Operation) -> Option<String> {
    let SrcRef::Entity(name) = &op.src else { return None };
    let (_, sketch) = crate::sketch::find(world, name)?;
    let declared = sketch.setup.as_deref()?;
    declared_setup_problem(world, name, "profile", declared)
}

/// Why the operation does not generate, before its generator runs. The one list of
/// both doors: a path that was made before the reason came does not post either
/// ([`review_problem_of`]).
/// - #8206: its setup, or the setup of its profile, is not in the document.
/// - M10.1 C: its tool is gone or of the wrong family. The generators' own shape
///   doors stay the backstop behind this one.
/// - Nobody confirmed the stock that it cuts (`stock_proposal`).
///
/// A refusal of the generator's own inputs is not here: those are in the stamp, so
/// the old path is stale and the post refuses it for that.
pub(crate) fn generation_problem(world: &World, key: &str, entity: &Entity) -> Option<String> {
    let op = model::operation_of(world, entity)?;
    missing_setup_problem(world, key, entity)
        .or_else(|| profile_source_problem(world, &op))
        .or_else(|| crate::operation::tool_gate::tool_problem(world, key, &op))
        .or_else(|| unconfirmed_stock_problem(world, key, &op))
}

fn unconfirmed_stock_problem(world: &World, key: &str, op: &Operation) -> Option<String> {
    crate::stock_proposal::problem(world, op.setup.as_deref()).map(|why| format!("{key}: {why}"))
}

/// What the program walk (`posting::gated_ops`) refuses an operation for
/// before it reads the path: what generation refuses it for, then its review notes.
pub(crate) fn review_problem_of(world: &World, key: &str, entity: &Entity) -> Option<String> {
    generation_problem(world, key, entity).or_else(|| migration_problem(world, key, entity))
}

/// Review refusal for an operation saved with parameters that need repair.
fn migration_problem(world: &World, key: &str, entity: &Entity) -> Option<String> {
    if let Some(op) = model::operation_of(world, entity) {
        if let Some(why) = op.params.face_floor_stock_refusal() {
            return Some(format!("{key}: {why}"));
        }
        if let Some(why) =
            crate::operation::floor_stock_depth_refusal(world, op.setup.as_deref(), Some(&op.src), &op.params)
        {
            return Some(format!("{key}: {why}"));
        }
    }
    let meta = model::operation_meta_of(world, entity);
    let notes = crate::commands::turn_places::review_notes(world, entity);
    if notes.is_empty() {
        return None;
    }
    let label = meta.label.unwrap_or_else(|| key.to_owned());
    if crate::commands::turn_places::held(&meta.needs_review) {
        return Some(format!("{label}: {}", crate::commands::turn_places::REPICK));
    }
    Some(format!(
        "{label}: needs review before posting ({}) - inspect the operation and mark it reviewed",
        notes.join("; ")
    ))
}

/// #7774, **Path kernel on main**: a V2 path is shown and simulated, and
/// never posted until the switch PR of its kind. The post gate
/// ([`review_problems`]) and the post's record stream
/// (`posting::op_streams_through`) read this; the walk that the simulation
/// and the playback share (`posting::gated_ops`) does not (#7785).
pub(crate) fn experimental_problem(world: &World, key: &str, entity: &Entity) -> Option<String> {
    is_experimental(world, entity).then(|| {
        format!(
            "{key}: the path is experimental (DEBUGGING V2 PATHS) and cannot be posted - turn DEBUGGING V2 PATHS off and generate again"
        )
    })
}

/// True when the path on record was planned by the V2 path planner: the
/// one test that the UI mark reads too (#8179).
pub(crate) fn is_experimental(world: &World, entity: &Entity) -> bool {
    crate::operation::planner_choice::is_v2_path(world, entity)
}

/// #8180: the planner of the current path of `entity`, `planner` (v1 or v2)
/// and `experimental` (a v2 path, which the post refuses), on an operation
/// row of MCP and the script; no key when the operation has no path.
pub(crate) fn planner_fields(world: &World, entity: &Entity, row: &mut serde_json::Value) {
    if model::with_toolpath(world, entity, |_| ()).is_some() {
        let v2 = is_experimental(world, entity);
        row["planner"] = serde_json::json!(if v2 { "v2" } else { "v1" });
        row["experimental"] = serde_json::json!(v2);
    }
}

/// The gate's problems of single operations of the program, each with its
/// kind: a missing setup (#8206, #8551), then migration `needs_review` notes (#1517).
pub(super) fn review_problems(world: &World) -> Vec<(GateProblemKind, String)> {
    let mut out: Vec<(GateProblemKind, String)> = crate::active_program::active(world)
        .into_iter()
        .filter_map(|(name, e)| {
            let missing = missing_setup_problem(world, &name, &e).map(|why| (GateProblemKind::MissingSetup, why));
            missing.or_else(|| {
                let stock = || unconfirmed_stock_problem(world, &name, &model::operation_of(world, &e)?);
                let why = migration_problem(world, &name, &e).or_else(stock).or_else(|| experimental_problem(world, &name, &e))?;
                Some((GateProblemKind::MigrationReview, why))
            })
        })
        .collect();
    // #8206: every profile's declared setup, at the same door as the
    // operations - a profile of a gone setup holds the post by name.
    for (name, e) in crate::sketch::sketches(world) {
        if let Some(declared) = crate::sketch::sketch_of(world, &e).and_then(|s| s.setup)
            && let Some(why) = declared_setup_problem(world, &name, "profile", &declared)
        {
            out.push((GateProblemKind::MissingSetup, why));
        }
    }
    // #8551: every program entry too, as the post's walk of the gaps
    // (`program_entry::posted_afters`) reads them; that walk stops at the
    // first one.
    for (name, e) in crate::program_entry::sequence(world) {
        let Some(entry) = crate::program_entry::entry_of(world, &e) else { continue };
        if !entry.suppressed
            && entry.action != crate::post::AfterOperation::None
            && let Some(declared) = entry.setup.as_deref()
            && let Some(why) = declared_setup_problem(world, &name, "entry", declared)
        {
            out.push((GateProblemKind::MissingSetup, why));
        }
    }
    out
}

/// #8551: the refusal of the post's own plan (`streams::prepare`: the tool
/// numbers, the family of each operation, the after-actions of each gap,
/// the setup changes, the pattern folders and each section's inputs). The
/// post reads it after the gate, so a gate without it passed a program that
/// the post then refused. The files are grouped as the mounted posts group
/// them. Nothing here when the walk of the program refuses: that refusal is
/// the clauses' above, and a text that the gate has is not added again.
pub(super) fn judge_plan(world: &World, gate: &mut super::GateReport) {
    if super::program_ops(world).is_ok()
        && let Err(why) = super::prepare_streams(world, true)
    {
        gate.add_once(GateProblemKind::ProgramPlan, why);
    }
}

/// `ops`, or the hold line of the first one whose path is experimental
/// (#7785): a V2 path walks the program for the simulation and the
/// playback, and its records are never written.
pub(super) fn unheld(world: &World, ops: Vec<(String, Entity)>) -> Result<Vec<(String, Entity)>, String> {
    match ops.iter().find_map(|(name, e)| experimental_problem(world, name, e)) {
        Some(why) => Err(why),
        None => Ok(ops),
    }
}
