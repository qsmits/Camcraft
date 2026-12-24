//! A page's two versions belong to one part pose until the next merge.
//! Provenance: CamCraft's command and clipboard placement rules.

use super::{Location, OpParams, Operation, Places, World, carry_picks, carry_points, compose, holes::Recognised, inverse, pose};
use crate::path_picks::PathPicks;

impl Places {
    /// An empty page can acquire a hole before the document changes.
    #[must_use]
    pub fn page(world: &World, op: &Operation) -> Self {
        let page = super::page_holes::Source::capture(world, op);
        let holes = if page.is_some() { Recognised::default() } else { Recognised::read(world, op, true) };
        Self { pose: pose(world, op, op.setup.as_deref()), holes, page }
    }

    pub(super) fn recognised(&self) -> &Recognised {
        self.page.as_ref().map_or(&self.holes, |page| page.get())
    }

    #[must_use]
    pub fn moved(&self, world: &World, op: &Operation) -> bool {
        self.pose != pose(world, op, op.setup.as_deref())
    }

    /// Move both sides of the edit, including when a turn leaves the
    /// stored values identical. Return true if a pending choice was lost.
    #[must_use]
    pub fn follow_page(&self, world: &World, op: &Operation, base: &mut OpParams, mine: &mut OpParams) -> bool {
        let to = pose(world, op, op.setup.as_deref());
        let now = &op.params;
        if to == self.pose || mine.kind() != now.kind() || base.kind() != now.kind() {
            return false;
        }
        if mine == base {
            mine.clone_from(now);
            base.clone_from(now);
            return false;
        }
        // No face to ride on: the choices of the page cannot follow.
        let Some(delta) = to.zip(self.pose).map(|(to, from)| compose(to, inverse(from))) else {
            mine.clone_from(now);
            base.clone_from(now);
            return true;
        };
        let mut dropped = false;
        // Never merge a partially moved list, even if the remaining stale
        // coordinates happen to hit good holes on the other side.
        let holes = self.recognised();
        if !holes.carry(mine, delta) || !holes.carry(base, delta) {
            for p in [&mut *mine, &mut *base] {
                match (p, now) {
                    (OpParams::Drill { holes, cross, .. }, OpParams::Drill { holes: h, cross: c, .. }) => {
                        holes.clone_from(h);
                        cross.clone_from(c);
                    }
                    (OpParams::Bore { holes, .. }, OpParams::Bore { holes: h, .. })
                    | (OpParams::Thread { holes, .. }, OpParams::Thread { holes: h, .. }) => holes.clone_from(h),
                    _ => {}
                }
            }
            dropped = true;
        }
        // An indexed operation stays in its own plane during setup
        // alignment. Generation is still held until it is as modelled.
        if base.tilt().is_some() && mine.tilt() == base.tilt() && now.tilt() == base.tilt() {
            return dropped;
        }
        for p in [base, mine] {
            if !move_points(p, now, delta) {
                dropped = true;
            }
        }
        dropped
    }
}

fn move_points(p: &mut OpParams, now: &OpParams, delta: Location) -> bool {
    // The command can stop halfway. Only take a complete result.
    let mut trial = p.clone();
    if carry_points(&mut trial, delta).is_ok() {
        *p = trial;
        return true;
    }

    // Remove unsupported choices and retry the independent ones. A typed
    // entry, for example, need not cost the operator both slot ends too.
    if let (Some(a), Some(b)) = (p.links_mut(), now.links())
        && a.approach.typed_hole.is_some()
    {
        a.approach.typed_hole = b.approach.typed_hole;
        a.approach.predrilled = b.approach.predrilled;
    }
    match (&mut *p, now) {
        (OpParams::Trace { edge: Some(edge), .. }, OpParams::Trace { edge: b, .. }) => {
            edge.keep = b.as_ref().and_then(|e| e.keep);
        }
        (OpParams::Pocket { corner_relief: a, .. }, OpParams::Pocket { corner_relief: b, .. })
        | (OpParams::Offset2D { corner_relief: a, .. }, OpParams::Offset2D { corner_relief: b, .. })
        | (OpParams::Adaptive2D { corner_relief: a, .. }, OpParams::Adaptive2D { corner_relief: b, .. }) => a.overrides.clone_from(&b.overrides),
        (OpParams::WireContour(a), OpParams::WireContour(b)) => {
            if a.tabs.as_ref().is_some_and(|t| !t.at.is_empty()) {
                a.tabs.clone_from(&b.tabs);
            }
            if a.four_axis.as_ref().is_some_and(|f| !f.sync.is_empty()) {
                a.four_axis.clone_from(&b.four_axis);
            }
        }
        (OpParams::PlasmaProfile(a), OpParams::PlasmaProfile(b)) => a.tabs.clone_from(&b.tabs),
        (OpParams::LaserProfile(a), OpParams::LaserProfile(b)) => a.tabs.clone_from(&b.tabs),
        (OpParams::WaterjetProfile(a), OpParams::WaterjetProfile(b)) => a.tabs.clone_from(&b.tabs),
        _ => {}
    }
    if p.tilt().is_none() && !matches!(p, OpParams::SinkerBurn(_) | OpParams::SinkerSideBurn(_)) {
        let picks = p.path_picks_mut().map(std::mem::take);
        trial.clone_from(p);
        if carry_points(&mut trial, delta).is_ok() {
            *p = trial;
        } else {
            restore_shape(p, now);
        }
        if let (Some(from), Some(to)) = (picks, p.path_picks_mut()) {
            *to = move_picks(from, now.path_picks(), delta);
        }
    } else {
        // Indexed coordinates and electrode picks depend on the plane.
        if let Some(tilt) = p.tilt_slot() {
            *tilt = now.tilt();
        }
        if let Some(picks) = p.path_picks_mut() {
            *picks = now.path_picks();
        }
        restore_shape(p, now);
    }
    false
}

// A start with a height can follow a sideways turn even when the exit
// cannot. Keep or revert each list as a whole.
fn move_picks(from: PathPicks, fallback: PathPicks, delta: Location) -> PathPicks {
    let mut start = PathPicks { start: from.start, ..Default::default() };
    let mut exit = PathPicks { exit: from.exit, ..Default::default() };
    let mut tabs = PathPicks { tabs: from.tabs, ..Default::default() };
    PathPicks {
        start: if carry_picks(&mut start, delta).is_ok() { start.start } else { fallback.start },
        exit: if carry_picks(&mut exit, delta).is_ok() { exit.exit } else { fallback.exit },
        tabs: if carry_picks(&mut tabs, delta).is_ok() { tabs.tabs } else { fallback.tabs },
    }
}

// Use the document's geometry but retain feeds and other page numbers.
fn restore_shape(p: &mut OpParams, now: &OpParams) {
    match (p, now) {
        (OpParams::Circular { center, .. }, OpParams::Circular { center: n, .. }) => *center = *n,
        (OpParams::Slot { a, b, .. }, OpParams::Slot { a: x, b: y, .. })
        | (OpParams::TrochoidalSlot { a, b, .. }, OpParams::TrochoidalSlot { a: x, b: y, .. }) => (*a, *b) = (*x, *y),
        (OpParams::SlotUndercut(a), OpParams::SlotUndercut(b)) => (a.a, a.b, a.bulge) = (b.a, b.b, b.bulge),
        (OpParams::PlasmaProfile(a), OpParams::PlasmaProfile(b)) => a.rules.actions.clone_from(&b.rules.actions),
        (OpParams::LaserProfile(a), OpParams::LaserProfile(b)) => a.rules.actions.clone_from(&b.rules.actions),
        (OpParams::WaterjetProfile(a), OpParams::WaterjetProfile(b)) => a.rules.actions.clone_from(&b.rules.actions),
        (OpParams::Probe { target, .. }, OpParams::Probe { target: n, .. }) => target.clone_from(n),
        (OpParams::SinkerBurn(a), OpParams::SinkerBurn(b))
        | (OpParams::SinkerSideBurn(crate::operation::SinkerSideBurnOp { burn: a, .. }),
           OpParams::SinkerSideBurn(crate::operation::SinkerSideBurnOp { burn: b, .. })) => {
            (a.x, a.y) = (b.x, b.y);
            a.cavity_outline.clone_from(&b.cavity_outline);
        }
        _ => {}
    }
}
