//! Steel that stands inside a stock which no operation cut yet (`seat_check`). The
//! gate reads a cut stock that is taken over (`fixture_carried`, #321). An uncut
//! one is not in its chain, so here the same scan reads it.
//! Provenance: our own design over the scan of `fixture_carried`.

use flecs_ecs::prelude::World;

use super::{Finding, Level, Scene, Steel, finding};
use crate::model;
use crate::stock_sim::{SCAN_WORK_BUDGET, ScanWork};

/// The fixtures that stand inside the uncut stock of `s`, past a touch. A vise, a
/// chuck, the blocks of a mod vise and the end of a shank holder are judged by
/// their own rule already, and what has
/// a hold in `out` is not named twice.
pub(super) fn steel_inside(world: &World, s: &Scene, out: &mut Vec<Finding>) {
    if s.held.cut() {
        return;
    }
    let mut more = Vec::new();
    for t in &s.tagged {
        let jaws = t.def.vise.is_some() || t.def.mod_jaw.is_some() || t.def.accessory.as_ref().is_some_and(|a| crate::accessory::chuck::is_chuck(a) || crate::accessory::shank::of(a).is_some());
        if jaws || out.iter().any(|f| f.level == Level::Hold && f.setup == s.setup && f.fixture == t.name) {
            continue;
        }
        if let Some(what) = found_in(world, s, t) {
            more.push(finding(&t.name, &s.setup, &s.held.from, Level::Hold, "fixture_in_the_stock", what));
        }
    }
    out.extend(more);
}

/// What holds when fixture `t` stands in the stock.
fn found_in(world: &World, s: &Scene, t: &Steel) -> Option<String> {
    let (a, b, held) = (t.solid?, s.all, &s.held);
    let shared = |p: f64, q: f64, r: f64, v: f64| q.min(v) - p.max(r) > held.tol;
    // Most fixtures only touch the box of the stock: no scan.
    let near = shared(a.min.x, a.max.x, b.min.x, b.max.x) && shared(a.min.y, a.max.y, b.min.y, b.max.y) && shared(a.min.z, a.max.z, b.min.z, b.max.z);
    let e = near.then(|| model::find_by_name(world, &t.name)).flatten()?;
    let mut work = ScanWork::new(SCAN_WORK_BUDGET);
    let depth = crate::fixture_carried::fixture_depth(world, &t.name, &e, held.body(), &mut work);
    let stock = held.stock();
    if work.spent() {
        return Some(format!("whether it stands inside {stock} is not known: the check spent its work budget. Simplify its mesh"));
    }
    depth.filter(|d| *d > held.tol).map(|d| format!("it stands {d:.3} mm inside {stock}: move it, or change the stock"))
}
