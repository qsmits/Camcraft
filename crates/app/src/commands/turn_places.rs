//! Carry operation coordinates in the same command as their part (B1).
//! Provenance: our setup alignment law, rigid transforms and hole recognition.
//! Feature IDs, selected heights and guard faces resolve again at generation.

use flecs_ecs::prelude::World;

use super::CommandError;
use crate::geo2d::Point2;
use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::operation::{OpParams, SrcRef};
use crate::schema::{Location, Operation, OperationMeta};
use crate::setup_align::{alignment, compose, inverse};
use crate::{model, setup};

mod holes;
mod draft;
mod page_holes;
#[cfg(test)]
mod page_tests;
pub use holes::{CHECK, REPICK, place_note};
pub(crate) use holes::{Review, check_loaded, generation_refusal, held, list_alignment};
#[cfg(test)]
mod tests;

/// A clipboard must remember the pose and recognised places at Copy.
/// Reading the source setup at Paste would lose any intervening turn.
#[derive(Clone, Debug)]
pub struct Places {
    pose: Location,
    holes: holes::Recognised,
    page: Option<std::sync::Arc<page_holes::Source>>,
}

fn pose(world: &World, op: &Operation, setup: Option<&str>) -> Location {
    let a = alignment(world, setup).unwrap_or_default();
    let name = match &op.src {
        SrcRef::Entity(n) => n,
        SrcRef::Selection(items) => match items.first() {
            Some(first) if items.iter().all(|i| i.entity == first.entity) => &first.entity,
            _ => return a,
        },
        SrcRef::Stock => {
            let stock = setup::stock_entity_name(world, setup);
            if let Some(crate::stock::StockShape::FromModel { source }) =
                model::find_by_name(world, &stock).and_then(|e| model::stock_def_of(world, &e))
            {
                return model::find_by_name(world, &source).and_then(|e| model::transform_of(world, &e)).map_or(a, |p| compose(a, p));
            }
            let mut parts = model::model_entities(world).into_iter().filter(|(_, e)| !model::is_fixture(world, e));
            return match (parts.next(), parts.next()) {
                (Some((_, e)), None) => model::transform_of(world, &e).map_or(a, |p| compose(a, p)),
                _ => a,
            };
        }
    };
    model::find_by_name(world, name).and_then(|e| model::transform_of(world, &e)).map_or(a, |p| compose(a, p))
}

impl Places {
    #[must_use]
    pub fn copy(world: &World, op: &Operation) -> Self {
        Self { pose: pose(world, op, op.setup.as_deref()), holes: holes::Recognised::of(world, op), page: None }
    }

    /// Re-express a copy before validating it in the target setup.
    pub fn place(&self, world: &World, name: &str, op: &mut Operation, notes: &mut Vec<String>) -> Result<(), CommandError> {
        let target = pose(world, op, op.setup.as_deref());
        if self.pose != target {
            carry(name, op, notes, compose(target, inverse(self.pose)), self.recognised())?;
        }
        Ok(())
    }
}

fn carry(name: &str, op: &mut Operation, notes: &mut Vec<String>, delta: Location, found: &holes::Recognised) -> Result<(), CommandError> {
    // The setup has already normalised its absolute pose. Even a small
    // change between two real poses can move a hole far from the pivot.
    if delta == Location::default() {
        return Ok(());
    }
    carry_points(&mut op.params, delta).map_err(|why| CommandError::Invalid(format!("{name}: {why}")))?;
    if !found.carry(&mut op.params, delta) && !held(notes) {
        notes.insert(0, REPICK.to_owned());
    }
    Ok(())
}

/// Only operations whose values change occupy space in undo history.
pub(super) struct Changes(Vec<(String, State, State)>);
#[derive(PartialEq)]
struct State(Operation, OperationMeta);

impl Changes {
    pub(super) fn setup(world: &World, name: &str, old: Option<Location>, new: Option<Location>) -> Result<Self, CommandError> {
        let delta = compose(new.unwrap_or_default(), inverse(old.unwrap_or_default()));
        Self::collect(world, |op| {
            // Indexed planes are defined only on the part as modelled.
            // setup_align::generation_problem refuses them under *any*
            // alignment. Keep their document coordinates for the return
            // to As modelled. MoveModel, below, moves the document itself.
            (op.params.tilt().is_none() && setup::belongs(world, op.setup.as_deref(), name)).then_some(delta)
        }, false)
    }

    pub(super) fn model(world: &World, name: &str, old: Location, new: Location, stock_moves: impl Fn(&str) -> bool) -> Result<Self, CommandError> {
        if new == old {
            return Ok(Self(Vec::new()));
        }
        let delta = compose(new, inverse(old));
        Self::collect(world, |op| {
            let follows = match &op.src {
                SrcRef::Entity(n) => n == name || stock_moves(n),
                SrcRef::Stock => stock_moves(&setup::stock_entity_name(world, op.setup.as_deref())),
                SrcRef::Selection(items) => items.iter().any(|i| i.entity == name || stock_moves(&i.entity)),
            };
            let a = alignment(world, op.setup.as_deref()).unwrap_or_default();
            follows.then(|| compose(a, compose(delta, inverse(a))))
        }, true)
    }

    fn collect(world: &World, change: impl Fn(&Operation) -> Option<Location>, single_move: bool) -> Result<Self, CommandError> {
        let mut edits = Vec::new();
        for (name, e) in setup::operation_order(world) {
            let Some(op) = model::operation_of(world, &e) else { continue };
            let Some(delta) = change(&op) else { continue };
            let found = holes::Recognised::of(world, &op);
            let meta = model::operation_meta_of(world, &e);
            let mut next = State(op.clone(), meta.clone());
            carry(&name, &mut next.0, &mut next.1.needs_review, delta, &found)?;
            let prev = State(op, meta);
            if prev != next {
                if single_move && let SrcRef::Selection(items) = &prev.0.src
                    && items.windows(2).any(|pair| pair[0].entity != pair[1].entity)
                {
                    return Err(CommandError::Invalid(format!("{name}: these places belong to more than one part")));
                }
                edits.push((name, prev, next));
            }
        }
        Ok(Self(edits))
    }

    pub(super) fn write(&self, world: &World, forward: bool) {
        for (name, before, after) in &self.0 {
            if let Some(e) = model::find_by_name(world, name) {
                let State(op, meta) = if forward { after } else { before };
                e.entity_view(world).set(op.clone());
                if before.1 != after.1 {
                    e.entity_view(world).set(meta.clone());
                }
            }
        }
    }
}

fn vertical(delta: Location) -> Option<bool> {
    let axis = quat_rotate_point(delta.rot, Point3::new(0.0, 0.0, 1.0));
    (axis.x.hypot(axis.y) < 1e-10 && (axis.z.abs() - 1.0).abs() < 1e-10).then_some(axis.z < 0.0)
}

fn carry_points(params: &mut OpParams, delta: Location) -> Result<(), &'static str> {
    // A stated entry includes the operator's promise that the hole exists
    // to the given depth. Never transfer that promise to a new placement.
    if params.links().is_some_and(|l| l.approach.typed_hole.is_some()) {
        return Err("clear the typed entry hole before moving the part");
    }
    if let Some(Some(tilt)) = params.tilt_slot() {
        // A translation preserves the index and its local coordinates.
        // Never infer new machine angles or remove the aligned-tilt gate.
        let [x, y, z, _] = delta.rot;
        if x.abs().max(y.abs()).max(z.abs()) > 1e-14 {
            return Err("clear the tilted plane before turning the part");
        }
        let [x, y, z] = tilt.origin;
        let mut moved = *tilt;
        moved.origin = [x + delta.pos.x, y + delta.pos.y, z + delta.pos.z];
        if !moved.is_sane() {
            return Err("the tilted plane would be outside the drawing");
        }
        *tilt = moved;
        return Ok(());
    }
    let xy = |point: &mut Point2| carry_xy(point, delta);
    match params {
        OpParams::Circular { center, .. } => xy(center)?,
        OpParams::Slot { a, b, .. } | OpParams::TrochoidalSlot { a, b, .. } => {
            xy(a)?;
            xy(b)?;
        }
        OpParams::SlotUndercut(s) => {
            xy(&mut s.a)?;
            xy(&mut s.b)?;
            if vertical(delta) == Some(true) {
                s.bulge = -s.bulge;
            }
        }
        OpParams::Probe { .. } => return Err("the probe target and direction need setting again before this move"),
        OpParams::SinkerBurn(_) | OpParams::SinkerSideBurn(_) => return Err("the electrode position cannot follow this move"),
        OpParams::Trace { edge: Some(e), .. } if e.keep.is_some() => return Err("clear the picked ends of the edge before this move"),
        OpParams::Pocket { corner_relief, .. } | OpParams::Offset2D { corner_relief, .. }
        | OpParams::Adaptive2D { corner_relief, .. } if !corner_relief.overrides.is_empty() => {
            return Err("clear the individual corner reliefs before this move");
        }
        OpParams::WireContour(w) if w.tabs.as_ref().is_some_and(|t| !t.at.is_empty())
            || w.four_axis.as_ref().is_some_and(|f| !f.sync.is_empty()) => {
            return Err("clear the wire tabs and matching points before this move");
        }
        _ => {}
    }
    let sheet = match params {
        OpParams::WaterjetProfile(o) => Some((&o.tabs, &mut o.rules)),
        OpParams::LaserProfile(o) => Some((&o.tabs, &mut o.rules)),
        OpParams::PlasmaProfile(o) => Some((&o.tabs, &mut o.rules)),
        _ => None,
    };
    if let Some((tabs, rules)) = sheet {
        if tabs.as_ref().is_some_and(|t| t.carries_xy()) {
            return Err("clear the individual tab positions before this move");
        }
        // Feed, torch height control and the signal belong to the same
        // stretch of the cut, even on an exactly symmetric profile.
        for action in &mut rules.actions {
            xy(&mut action.at).map_err(|_| "the action point cannot follow this move. Pick it again after moving the part")?;
        }
    }
    // The wire start belongs to the setup's threading hole.
    let wire = matches!(params, OpParams::WireContour(_));
    if let Some(picks) = params.path_picks_mut() {
        carry_picks(picks, delta, wire)?;
    }
    Ok(())
}

fn carry_xy(point: &mut Point2, delta: Location) -> Result<(), &'static str> {
    if vertical(delta).is_none() {
        return Err("a point without a height cannot follow this turn");
    }
    let p = transform_point(Point3::new(point.x, point.y, 0.0), delta.pos, delta.rot);
    if !p.is_finite() {
        return Err("the point would be outside the drawing");
    }
    *point = Point2::new(p.x, p.y);
    Ok(())
}

fn carry_picks(picks: &mut crate::path_picks::PathPicks, delta: Location, wire: bool) -> Result<(), &'static str> {
    let start = picks.start.iter_mut().filter(|_| !wire);
    for pick in start.chain(&mut picks.exit).chain(&mut picks.tabs) {
        if let Some(z) = pick.z {
            let p = transform_point(Point3::new(pick.xy.x, pick.xy.y, z), delta.pos, delta.rot);
            pick.xy = Point2::new(p.x, p.y);
            pick.z = Some(p.z);
        } else {
            carry_xy(&mut pick.xy, delta)?;
        }
    }
    if picks.refusal().is_some() {
        return Err("a start, exit or tab would be outside the drawing");
    }
    Ok(())
}
