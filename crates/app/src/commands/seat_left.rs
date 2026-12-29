//! What "Seat on the stock" leaves wrong or changed, in words (#8387). Words only: the
//! checks of the post hold what they held.
//!
//! - **A gap that is new, larger or over another fixture**, by its distance.
//! - **A vise that leaves its hole** in a plate, or the fixture that it stood on.
//! - **A fixture that goes up from the machine table.** The stack check reads the lowest
//!   fixture as standing, so nothing else says that the table is no longer under it.
//!
//! Provenance: our own design over the readings of `fixture_stack` and `plate::mount`.

use flecs_ecs::prelude::World;

use crate::fixture_stack::rests::{open_gaps, rests};
use crate::fixture_stack::{CONTACT_TOL, Gap};
use crate::held_stock::TOL;
use crate::{fixture, model};

pub(super) fn bolted_to(world: &World, name: &str) -> Option<String> {
    let e = model::find_by_name(world, name)?;
    fixture::def_of(world, &e)?.plate.mount.map(|m| m.plate)
}

/// What the step from `was` to `now` leaves in `setup`. `vise`: it seated a vise.
pub(super) fn words(was: &World, now: &World, setup: Option<&str>, vise: bool) -> Vec<String> {
    let mut out = unbolted(was, now, setup);
    if vise {
        let gaps = new_gaps(&open_gaps(was, setup), &open_gaps(now, setup));
        out.extend(off_its_base(was, now, setup, &gaps));
        out.extend(gaps.iter().map(NewGap::text));
        out.extend(off_the_table(was, now, setup));
    }
    out
}

/// A fixture, the one under it, and how far; `None` when that is not known.
struct NewGap {
    up: String,
    low: String,
    gap: Option<f64>,
}

impl NewGap {
    fn text(&self) -> String {
        match self.gap {
            Some(gap) => format!("'{}' then stands {gap:.3} mm over '{}'", self.up, self.low),
            None => format!("the gap between '{}' and '{}' is then not known", self.up, self.low),
        }
    }
}

/// Each gap of one fixture. A touch on a line or a slope measures nothing.
fn each(g: &Gap) -> Vec<NewGap> {
    let new = |low: &String, gap: Option<f64>| NewGap { up: g.fixture.clone(), low: low.clone(), gap: gap.filter(|gap| *gap > 0.0) };
    let first = g.word.gap.map(|gap| new(&g.word.over, Some(gap)));
    first.into_iter().chain(g.word.also.iter().map(|(low, gap)| new(low, Some(*gap)))).chain(g.word.unread.iter().map(|low| new(low, None))).collect()
}

/// The gaps of `now` that `was` does not have between the same two, at the same distance.
fn new_gaps(was: &[Gap], now: &[Gap]) -> Vec<NewGap> {
    let was: Vec<NewGap> = was.iter().flat_map(each).collect();
    let same = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() <= TOL,
        (a, b) => a.is_none() && b.is_none(),
    };
    now.iter().flat_map(each).filter(|n| !was.iter().any(|w| w.up == n.up && w.low == n.low && same(w.gap, n.gap))).collect()
}

/// Each fixture that was bolted to a plate, and is no longer.
fn unbolted(was: &World, now: &World, setup: Option<&str>) -> Vec<String> {
    let of = |(n, _): (String, _)| {
        let plate = bolted_to(was, &n)?;
        (bolted_to(now, &n).as_ref() != Some(&plate)).then(|| format!("'{n}' is no longer bolted to '{plate}'"))
    };
    fixture::tagged(was, setup).into_iter().filter_map(of).collect()
}

/// Each vise that stood on a fixture and does not now, where no gap in `gaps` and no
/// lost bolt says it: the stack check reads only what stands under the work.
fn off_its_base(was: &World, now: &World, setup: Option<&str>, gaps: &[NewGap]) -> Vec<String> {
    let vise = |n: &str| model::find_by_name(was, n).and_then(|e| fixture::def_of(was, &e)).is_some_and(|d| d.vise.is_some());
    let mut before = rests(was, setup).unwrap_or_default();
    before.retain(|(up, low)| vise(up) && bolted_to(was, up).as_ref() != Some(low) && !gaps.iter().any(|g| g.up == *up && g.low == *low));
    if before.is_empty() {
        return Vec::new();
    }
    let Some(after) = rests(now, setup) else {
        return vec!["the fixtures have too many faces to read if each vise still stands on its base".to_owned()];
    };
    before.iter().filter(|p| !after.contains(p)).map(|(up, low)| format!("'{up}' no longer stands on '{low}'")).collect()
}

/// Each fixture that ended at the top of the machine table or under it, and now over it.
fn off_the_table(was: &World, now: &World, setup: Option<&str>) -> Vec<String> {
    let Some(table) = fixture::table_box(was, setup) else { return Vec::new() };
    let body = |world: &World, n: &str| model::entity_world_aabb(world, &model::find_by_name(world, n)?);
    let of = |(n, _): (String, _)| {
        let (b, a) = (body(was, &n)?, body(now, &n)?);
        let gap = a.min.z - table.max.z;
        let on = b.min.x < table.max.x && b.max.x > table.min.x && b.min.y < table.max.y && b.max.y > table.min.y;
        (on && b.min.z - table.max.z <= CONTACT_TOL && gap > CONTACT_TOL).then(|| format!("'{n}' then stands {gap:.3} mm over the table"))
    };
    fixture::tagged(was, setup).into_iter().filter_map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture_stack::GapWord;

    fn gap(over: &str, gap: Option<f64>, also: &[(&str, f64)], unread: &[&str]) -> Gap {
        let also = also.iter().map(|(n, g)| ((*n).to_owned(), *g)).collect();
        let unread = unread.iter().map(|n| (*n).to_owned()).collect();
        Gap { fixture: "Vise".into(), word: GapWord { setup: String::new(), over: over.into(), gap, also, unread }, rests: Vec::new(), confirmed: false }
    }

    fn said(was: &Gap, now: &Gap) -> Vec<String> {
        new_gaps(std::slice::from_ref(was), std::slice::from_ref(now)).iter().map(NewGap::text).collect()
    }

    #[test]
    fn a_gap_is_new_by_its_distance_and_by_what_is_under_it() {
        let two = gap("A", Some(2.0), &[], &[]);
        assert!(said(&two, &two).is_empty());
        assert_eq!(said(&two, &gap("A", Some(4.0), &[], &[])), ["'Vise' then stands 4.000 mm over 'A'"]);
        assert_eq!(said(&two, &gap("B", Some(2.0), &[], &[])), ["'Vise' then stands 2.000 mm over 'B'"]);
        assert_eq!(said(&two, &gap("A", Some(2.0), &[("B", 3.0)], &[])), ["'Vise' then stands 3.000 mm over 'B'"]);
        let unknown = ["the gap between 'Vise' and 'A' is then not known"];
        assert_eq!(said(&two, &gap("A", None, &[], &["A"])), unknown);
        assert_eq!(said(&two, &gap("A", Some(0.0), &[], &[])), unknown);
    }
}
