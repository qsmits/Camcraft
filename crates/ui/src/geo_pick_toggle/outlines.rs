//! The closed outlines of a 2D Contour (#6099): a click on a wall takes the
//! rim below the pointer, the pointer lights it first, and Select all takes
//! the rims of one level. Select all reads a large part on a worker, so the
//! window stays live and the user can stop it.
//!
//! Provenance: our own feature graph and operation command queue; no vendor
//! material consulted.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use camcraft_app::machining2d::Side;
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, OpParams, SrcRef};
use camcraft_app::pick::outline::{self, Ring, Wall};
use camcraft_app::pick::outline_input::{OutlineBody, OutlineInput};
use camcraft_app::pick::{FeaturePick, PickTarget};
use camcraft_app::schema::Operation;

use crate::interact::Mods;
use crate::pick_collectors;
use crate::state::{CommandKind, ErrorScope, GeoPick, State};

/// Up to this many facets Select all answers in the same frame.
const SAME_FRAME_FACETS: usize = 512;

/// View state of the outline picks: never a command, never saved.
#[derive(Default)]
pub(crate) struct OutlinePick {
    /// The wall under the pointer and all walls of the outline that a click takes.
    lit: Option<(GeoSel, Vec<GeoSel>)>,
    job: Option<Job>,
}

impl OutlinePick {
    /// The walls to light for the hovered pick, `None` for any other pick.
    pub(crate) fn walls_of(&self, hovered: &GeoSel) -> Option<&[GeoSel]> {
        self.lit.as_ref().filter(|(wall, _)| wall == hovered).map(|(_, walls)| walls.as_slice())
    }
}

/// Does the pick row offer outlines: a 2D Contour picks its faces or edges.
pub(crate) fn outline_button(state: &State) -> bool {
    matches!(state.geo_pick, GeoPick::Face | GeoPick::Edge)
        && outline::takes_outline(&state.op_ui.params)
        && state.boundary_pick.is_none()
}

fn open_op(state: &State) -> Option<(String, Operation)> {
    let name = state.picked_operation();
    let op = model::find_by_name(&state.world, &name).and_then(|e| model::operation_of(&state.world, &e))?;
    Some((name, op))
}

/// The outline of the wall under the pointer. `Ok(None)`: the pick is no
/// wall, or another tool owns it. An error is a wall without a closed rim.
fn wall_at(state: &State, target: &PickTarget, pick: &GeoSel, at: [f64; 3]) -> Result<Option<(String, Wall)>, &'static str> {
    let ours = matches!(target, PickTarget::Face { .. })
        && state.geo_pick == GeoPick::Face
        && outline_button(state)
        && pick_collectors::current(state).is_none()
        && !state.axis_rows_shown;
    if !ours {
        return Ok(None);
    }
    let Some((name, op)) = open_op(state) else { return Ok(None) };
    Ok(outline::wall_of(&state.world, op.setup.as_deref(), pick, at)?.map(|wall| (name, wall)))
}

/// Light the outline that a click on this wall takes. False when the wall
/// has none: then nothing lights, because the click is refused.
pub(crate) fn hover_wall(state: &mut State, found: &FeaturePick, sel: &FeatureSel) -> bool {
    state.outline_pick.lit = None;
    let pick = GeoSel { entity: found.entity.clone(), feature: sel.clone() };
    match wall_at(state, &found.target, &pick, found.at) {
        Ok(Some((_, wall))) => {
            state.outline_pick.lit = Some((pick, wall.highlights().to_vec()));
            true
        }
        Ok(None) => true,
        Err(_) => false,
    }
}

/// A click on a wall of a 2D Contour takes its outline. False: the click is
/// no such click and goes on to the pick list. Shift and the command key add
/// and remove the face itself, as for each other face.
pub(crate) fn click_wall(state: &mut State, target: &PickTarget, pick: &GeoSel, at: [f64; 3], mods: Mods) -> bool {
    if mods.command || mods.shift {
        return false;
    }
    match wall_at(state, target, pick, at) {
        Ok(None) => return false,
        // The first click of a double-click took the outline; the second
        // must not take it back for a band of upright faces.
        _ if mods.double => {}
        Ok(Some((name, wall))) => {
            state.last_pick_entry = None;
            let (items, said) = (wall.picks().to_vec(), "Selected the outline of this wall".to_owned());
            state.pending.push_back(CommandKind::SetOperationOutline { name, items, said });
        }
        Err(why) => state.refuse(ErrorScope::Operation, format!("geometry selection not updated: {why}")),
    }
    true
}

/// What Select all looks for.
#[derive(Clone, Copy)]
struct Choice {
    /// The cut level, in the frame of the operation.
    level: f64,
    /// Side Outside: the outside of a part only, never a hole or a pocket.
    outside: bool,
    /// Every level, not only the nearest one.
    all: bool,
}

struct Batch {
    bodies: Vec<OutlineBody>,
    picks: Vec<GeoSel>,
    said: String,
}

struct Job {
    name: String,
    doc: u64,
    mode: GeoPick,
    params: OpParams,
    src: SrcRef,
    stop: Arc<AtomicBool>,
    result: mpsc::Receiver<Batch>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The rims of `inputs` that `choice` asks for; `None` when stopped.
fn collect(inputs: Vec<OutlineInput>, choice: Choice, stop: &AtomicBool) -> Option<Batch> {
    let (mut bodies, mut rims) = (Vec::new(), Vec::<Ring>::new());
    for input in inputs {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let body = input.prepare();
        if choice.outside && !choice.all {
            rims.extend(body.exterior().0.into_iter().map(|(_, ring)| ring));
        } else {
            rims.extend(body.rings());
        }
        bodies.push(body);
    }
    // One depth holds for the whole operation, so one level is taken for all
    // parts: the nearest one, and of two at the same distance the higher.
    let near = |z: f64| (z - choice.level).abs();
    let level = rims.iter().map(|r| r.z).min_by(|a, b| near(*a).total_cmp(&near(*b)).then_with(|| b.total_cmp(a)));
    let mut seen = std::collections::HashSet::new();
    let (mut picks, mut count) = (Vec::new(), 0_usize);
    for ring in rims {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        if choice.all || level.is_some_and(|z| (ring.z - z).abs() <= outline::LEVEL) {
            count += 1;
            picks.extend(ring.picks.into_iter().filter(|g| seen.insert((g.entity.clone(), g.feature.clone()))));
        }
    }
    let noun = if count == 1 { "outline" } else { "outlines" };
    let said = match level {
        Some(z) if !choice.all => format!("{count} {noun} at Z {z:.3}"),
        _ => format!("{count} {noun} at all levels"),
    };
    Some(Batch { bodies, picks, said })
}

fn finish(state: &mut State, name: String, batch: Batch) {
    for body in batch.bodies {
        body.install();
    }
    if batch.picks.is_empty() {
        *state.status = "No closed outline found. Pick a flat horizontal face.".into();
        return;
    }
    // The rims land whole or not at all: a part of a rim is another cut.
    state.pending.push_back(CommandKind::SetOperationOutline { name, items: batch.picks, said: batch.said });
}

/// Take the closed outlines at the cut level, or with `all` at each level.
pub(crate) fn select_outlines(state: &mut State, all: bool) {
    state.last_pick_entry = None;
    state.outline_pick.job = None;
    let Some((name, op)) = open_op(state) else { return };
    let op = state.drafted_operation(&name, op);
    let OpParams::Contour { bottom_z, side, .. } = &op.params else { return };
    let Some(level) = operation::resolve_height(&state.world, op.setup.as_deref(), Some(&op.src), *bottom_z) else {
        *state.status = "Set the Bottom of the operation first, or pick a flat face.".into();
        return;
    };
    let choice = Choice { level, outside: *side == Side::Outside, all };
    // A named model or a list of picks keeps Select all on its own parts.
    let parts: Vec<&str> = match &op.src {
        SrcRef::Entity(part) if !part.is_empty() => vec![part.as_str()],
        SrcRef::Selection(items) => items.iter().map(|g| g.entity.as_str()).collect(),
        _ => Vec::new(),
    };
    let inputs = OutlineInput::visible(&state.world, op.setup.as_deref(), |n| {
        state.hidden_in_view(n) || (!parts.is_empty() && !parts.contains(&n))
    });
    let stop = Arc::new(AtomicBool::new(false));
    if inputs.iter().fold(0_usize, |n, i| n.saturating_add(i.facets())) <= SAME_FRAME_FACETS {
        if let Some(batch) = collect(inputs, choice, &stop) {
            finish(state, name, batch);
        }
        return;
    }
    let (send, result) = mpsc::channel();
    let flag = Arc::clone(&stop);
    let work = move || {
        if let Some(batch) = collect(inputs, choice, &flag) {
            let _ = send.send(batch); // nobody waits any more: stopped
        }
    };
    match std::thread::Builder::new().name("select outlines".into()).spawn(work) {
        Ok(_) => {
            let (doc, mode) = (state.doc_version, state.geo_pick);
            state.outline_pick.job = Some(Job { name, doc, mode, params: op.params, src: op.src, stop, result });
        }
        Err(e) => *state.status = format!("Select all did not start: {e}"),
    }
}

/// Is a Select all under way?
pub(crate) fn selecting(state: &State) -> bool {
    state.outline_pick.job.is_some()
}

/// Take the answer of the worker. A change of the document, the operation or
/// the page since the start drops it: it was read for something else.
pub(crate) fn poll(state: &mut State, stop: bool) {
    let Some(job) = state.outline_pick.job.take() else { return };
    let same = state.doc_version == job.doc
        && state.picked_operation() == job.name
        && state.geo_pick == job.mode
        && state.op_ui.params == job.params
        && state.op_ui.src() == job.src
        && outline_button(state);
    if stop || !same {
        *state.status = "Select all stopped. The selection did not change.".into();
        return;
    }
    match job.result.try_recv() {
        Ok(batch) if batch.bodies.iter().any(|b| state.hidden_in_view(b.name())) => {
            *state.status = "The view changed. Select again.".into();
        }
        Ok(batch) => finish(state, job.name.clone(), batch),
        Err(mpsc::TryRecvError::Empty) => state.outline_pick.job = Some(job),
        Err(mpsc::TryRecvError::Disconnected) => *state.status = "Select all stopped. Pick a flat face.".into(),
    }
}
