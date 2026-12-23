//! B1. Establish identity before moving a hole, even on a symmetric plate.
//! Provenance: CamCraft's source recognition and operation review holds.

use flecs_ecs::prelude::World;

use super::{Location, OpParams, Operation, Point2, Point3, transform_point, vertical};
use crate::drilling::{CrossHole, Hole};
use crate::{model, operation, setup, setup_align};

/// Persist with the other operation review notes. A new turn with no
/// provable match is a refusal, not an operator-confirmable migration.
pub const REPICK: &str = "the places were given before the part was turned: pick them again";
pub const CHECK: &str = "some saved places miss the holes in the turned part. Check the places or pick them again";
const AMBIGUOUS: &str = "the part has turned and several holes match. Check the saved places or pick them again";

#[must_use]
pub fn place_note(note: &str) -> bool {
    matches!(note, CHECK | REPICK | AMBIGUOUS)
}

pub(crate) fn held(notes: &[String]) -> bool {
    notes.iter().any(|s| s == REPICK)
}

pub(crate) fn generation_refusal(world: &World, name: &str) -> Option<String> {
    let e = model::find_by_name(world, name)?;
    held(&model::operation_meta_of(world, &e).needs_review).then(|| REPICK.to_owned())
}

fn list(params: &OpParams) -> &[Hole] {
    match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes,
        _ => &[],
    }
}

fn directed(params: &OpParams) -> &[CrossHole] {
    if let OpParams::Drill { cross, .. } = params { cross } else { &[] }
}

fn on_axis(a: &CrossHole, b: &CrossHole) -> bool {
    let (u, v) = (a.origin, b.origin);
    (u.x - v.x).hypot(u.y - v.y).hypot(u.z - v.z) <= 1e-6
        && (a.dir.x - b.dir.x).hypot(a.dir.y - b.dir.y).hypot(a.dir.z - b.dir.z) <= 1e-9
}

#[derive(Clone, Debug, Default)]
pub(super) struct Recognised(pub(super) Vec<Hole>, pub(super) Vec<CrossHole>);

impl Recognised {
    pub(super) fn of(world: &World, op: &Operation) -> Self {
        Self::read(world, op, false)
    }

    pub(super) fn read(world: &World, op: &Operation, page: bool) -> Self {
        let setup = op.setup.as_deref();
        let drill = matches!(op.params, OpParams::Drill { .. });
        let cross = if !directed(&op.params).is_empty() || (page && drill) {
            operation::cross_holes_of(world, setup, &op.src).unwrap_or_default()
        } else { Vec::new() };
        let can_pick = drill || matches!(op.params, OpParams::Bore { .. } | OpParams::Thread { .. });
        if list(&op.params).is_empty() && !(page && can_pick) {
            return Self(Vec::new(), cross);
        }
        let found = if matches!(op.params, OpParams::Thread { external: true, .. }) {
            operation::bosses_of(world, setup, &op.src)
        } else {
            operation::holes_of(world, setup, &op.src)
        };
        // Failure to establish the identity of a place cannot grant a turn.
        let mut places = found.unwrap_or_default();
        if matches!(op.params, OpParams::Bore { .. }) && places.iter().any(|h| h.stepped)
            && let Ok(rings) = operation::counterbores_of(world, setup, &op.src)
        {
            // A picked mouth can retain the mesh centre of the wider ring
            // while its narrow hole was refined from a cylindrical face.
            for c in rings.into_iter().filter(|c| c.at_mouth) {
                if !places.iter().any(|h| (h.xy.x - c.xy.x).hypot(h.xy.y - c.xy.y) <= 1e-6) {
                    places.push(Hole { xy: c.xy, radius: c.radius, entry_z: c.entry_z, floor_z: c.floor_z, through: false, stepped: false });
                }
            }
        }
        Self(places, cross)
    }

    fn at(&self, h: &Hole) -> Option<&Hole> {
        // A Bore on the counterbore ring shares the bore's centre, not
        // its radius. Never substitute another ring or a different depth.
        let mut matches = self.0.iter().filter(|m| (m.xy.x - h.xy.x).hypot(m.xy.y - h.xy.y) <= 1e-6);
        let one = matches.next()?;
        matches.next().is_none().then_some(one)
    }

    fn matches(&self, params: &OpParams) -> bool {
        directed(params).iter().all(|h| self.1.iter().any(|m| on_axis(m, h))) && list(params).iter().all(|h| self.at(h).is_some())
    }

    // A turn preserves size and kind, but not the mouth's position or
    // approach direction. A picked counterbore can use a different ring.
    fn ambiguous(&self, params: &OpParams) -> bool {
        let alike = |a: &Hole, b: &Hole| {
            a.through == b.through && a.stepped == b.stepped && (a.radius - b.radius).abs() <= 1e-6
        };
        list(params).iter().any(|h| {
            let Some(here) = self.at(h) else { return true };
            self.0.iter().any(|m| !std::ptr::eq(m, here) && (alike(m, h) || alike(m, here)))
        }) || directed(params).iter().any(|h| {
            self.1.iter().any(|m| !on_axis(m, h) && m.through == h.through && (m.radius - h.radius).abs() <= 1e-6)
        })
    }

    pub(super) fn carry(&self, params: &mut OpParams, delta: Location) -> bool {
        let mut ok = true;
        if let OpParams::Drill { cross, .. } = params {
            for h in cross {
                let dir = crate::geometry::quat_rotate_point(delta.rot, h.dir);
                let origin = transform_point(h.origin, delta.pos, delta.rot);
                let next = CrossHole { origin, dir, ..*h };
                // A turret can still plunge along X or Y. A reverse-Z hole
                // cannot acquire a new approach just by changing the setup.
                if h.dir.z.abs() < 1e-10 && dir.z.abs() < 1e-10 && dir.x.abs().min(dir.y.abs()) < 1e-10
                    && next.is_usable() && self.1.iter().any(|m| on_axis(m, h))
                {
                    *h = next;
                } else {
                    ok = false;
                }
            }
        }
        let boss = matches!(params, OpParams::Thread { external: true, .. });
        let (OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. }) = params else {
            return true;
        };
        let Some(flip) = vertical(delta) else { return holes.is_empty() && ok };
        for h in holes {
            let Some(source) = self.at(h) else {
                ok = false;
                continue;
            };
            // A through bore can be approached from either end. A blind
            // floor or a counterbore cannot become an entry by swapping Z.
            if flip && (boss || !source.through || !h.through || source.stepped || h.stepped) {
                ok = false;
                continue;
            }
            let point = |z| transform_point(Point3::new(source.xy.x, source.xy.y, z), delta.pos, delta.rot);
            let (top, bottom) = (point(h.entry_z), point(h.floor_z));
            let next = Hole {
                xy: Point2::new(top.x, top.y),
                entry_z: if flip { bottom.z } else { top.z },
                floor_z: if flip { top.z } else { bottom.z },
                ..*h
            };
            if next.is_usable() {
                *h = next;
            } else {
                ok = false;
            }
        }
        ok
    }
}

/// A tilt can take every bore off the axes that recognition can see.
/// Look in the part's own frame too before treating a list as plain drilling.
fn has_model_holes(world: &World, op: &Operation) -> bool {
    let super::SrcRef::Entity(name) = &op.src else { return false };
    let Some(facets) = model::find_by_name(world, name).and_then(|e| model::facets_of(world, &e)) else {
        return false;
    };
    if matches!(op.params, OpParams::Thread { external: true, .. }) {
        return !crate::drilling::recognize_bosses(&facets).is_empty();
    }
    !crate::drilling::recognize(&facets).is_empty() || !crate::drilling::recognize_cross(&facets).is_empty()
}

pub(crate) fn list_alignment(world: &World, op: &Operation) -> Option<[f64; 7]> {
    if list(&op.params).is_empty() && directed(&op.params).is_empty() {
        return None;
    }
    let Location { pos, rot: [x, y, z, w] } = setup_align::alignment(world, op.setup.as_deref())?;
    Some([pos.x, pos.y, pos.z, x, y, z, w])
}

/// Check after all the models and setups have loaded. A known pose only
/// settles identity. It never excuses a place that misses the part.
pub(crate) fn check_loaded(world: &World, saved: &std::collections::HashMap<String, [f64; 7]>) {
    for (name, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let ctx = op.setup.as_deref();
        let Some(at) = list_alignment(world, &op) else { continue };
        let mut meta = model::operation_meta_of(world, &e);
        if meta.needs_review.iter().any(|s| place_note(s)) {
            continue;
        }
        let found = Recognised::of(world, &op);
        let note = if found.matches(&op.params) {
            if saved.get(&name) == Some(&at) || !found.ambiguous(&op.params) {
                continue;
            }
            AMBIGUOUS
        } else if !found.0.is_empty() || !found.1.is_empty() || has_model_holes(world, &op)
            || operation::cross_holes_of(world, ctx, &op.src).is_ok_and(|v| !v.is_empty())
        {
            CHECK
        } else {
            continue;
        };
        meta.needs_review.insert(0, note.to_owned());
        e.entity_view(world).set(meta);
    }
}

/// Only a replacement list, including clearing the list, can repair a
/// hard refusal. A feed edit or confirmation must never repair it.
#[derive(Default)]
pub(crate) struct Review(Option<Vec<String>>);

impl Review {
    pub(crate) fn edit(world: &World, name: &str, prev: &Operation, next: &Operation) -> Self {
        let (old, new) = (list(&prev.params), list(&next.params));
        if old == new && directed(&prev.params) == directed(&next.params) {
            return Self::default();
        }
        let Some(e) = model::find_by_name(world, name) else { return Self::default() };
        let notes = model::operation_meta_of(world, &e).needs_review;
        if !notes.iter().any(|s| place_note(s)) {
            return Self::default();
        }
        // Reordering a list or editing a depth does not pick places again.
        // This matters if a turn brought other holes under the old XY.
        let found = Recognised::of(world, next);
        if !found.matches(&next.params) {
            return Self::default();
        }
        if (held(&notes) || notes.iter().any(|s| s == AMBIGUOUS)) && found.matches(&prev.params)
            && (new.iter().any(|n| old.iter().any(|o| o.xy == n.xy))
                || directed(&next.params).iter().any(|n| directed(&prev.params).iter().any(|o| on_axis(n, o))))
        {
            return Self::default();
        }
        Self(Some(notes))
    }

    pub(crate) fn write(&self, world: &World, e: &flecs_ecs::prelude::Entity, forward: bool) {
        if let Some(notes) = &self.0 {
            let mut meta = model::operation_meta_of(world, e);
            meta.needs_review.clone_from(notes);
            if forward {
                meta.needs_review.retain(|s| !place_note(s));
            }
            e.entity_view(world).set(meta);
        }
    }
}
