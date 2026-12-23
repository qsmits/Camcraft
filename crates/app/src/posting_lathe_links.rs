//! The rapid between two operations of a lathe program (#8351). Each
//! operation starts and ends in front of the bar, as moves of its own path
//! (`turning::ends`), and is judged there. What joins two of them is one
//! rapid that no path holds: from where one left the tool to where the next
//! one starts. It is judged here, at the post, because it exists only in
//! the program's order.
//!
//! - The next tool stands where the last one stopped, with its own touched-
//!   off point at that place.
//! - The control need not run the rapid as a straight line: X can arrive
//!   before Z. So the whole rectangle between the two points is read, with
//!   the tool's edge and a boring bar's body, against the steel as it
//!   stands now, turning steel revolved.
//! - Both ends stand in front of the stock, with the whole edge. One that
//!   does not is held: the rectangle could then hold bar.
//!
//! The turret's own swing at a tool change is not read: no machine file
//! states it. The program says so once ([`not_judged`]).
//!
//! Provenance: rapid positioning as ISO 6983 leaves it to the control
//! (G00 need not interpolate); our own design. No vendor material consulted.

use flecs_ecs::prelude::World;

use crate::geometry::Point3;
use crate::machine::Kind;
use crate::model;
use crate::operation::{self, Family, OpParams};
use crate::schema::Operation;
use crate::tools::Tool;

use super::{nose, program_ops};

/// Heights this near are one height (mm).
const EPS: f64 = 1e-6;

/// One lathe operation of the program: its name, itself, its tool, and the
/// two ends of its path.
struct End {
    name: String,
    op: Operation,
    tool: Tool,
    start: Point3,
    stop: Point3,
}

/// Does `params` turn the work under a tool that stands still?
fn turns(params: &OpParams) -> bool {
    params.kind().info().family() == Family::Turn || matches!(params, OpParams::Drill { cross, .. } if cross.is_empty())
}

/// The lathe operations of the program in order; `None` marks another kind
/// between them, after which the tool's place is not known here.
fn ends(world: &World) -> Vec<Option<End>> {
    let Ok(ops) = program_ops(world) else { return Vec::new() };
    let one = |name: String, e| {
        let op = model::operation_of(world, &e)?;
        let kind = crate::machine::kind(crate::machine::of_setup(world, op.setup.as_deref()).1.as_ref());
        if !(matches!(kind, Kind::Lathe) || kind == Kind::MillTurn && op.params.kind().info().family() == Family::Turn) || !turns(&op.params) {
            return None;
        }
        let tool = model::tool_of(world, &model::find_by_name(world, &op.tool)?)?;
        let path = model::toolpath_of(world, &e)?.path;
        Some(End { name, start: path.moves.first()?.to, stop: path.moves.last()?.to, op, tool })
    };
    ops.into_iter().map(|(name, e)| one(name, e)).collect()
}

/// The names of the rapids between two operations that strike steel, or
/// that do not stand in front of the stock.
pub(super) fn problems(world: &World) -> Vec<String> {
    let mut out = Vec::new();
    for w in ends(world).windows(2) {
        let [Some(a), Some(b)] = w else { continue };
        if let Some(why) = judge(world, a, b) {
            out.push(format!("{} to {}: {why}", a.name, b.name));
        }
    }
    out
}

fn judge(world: &World, a: &End, b: &End) -> Option<String> {
    let setup = b.op.setup.as_deref();
    let origin = super::wcs_context(world, setup).1;
    let (ra, rb) = (nose::tip_shift(&a.op.params, &a.tool), nose::tip_shift(&b.op.params, &b.tool));
    // The next tool's own point, with its touched-off point where the last
    // tool's stood.
    let from = shifted(a.stop, origin, (ra.0 - rb.0, ra.1 - rb.1));
    let unjudged = |e: String| format!("the rapid between them cannot be judged: {e}");
    let below = match (operation::edge_below(&a.tool), operation::edge_below(&b.tool)) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(e), _) | (_, Err(e)) => return Some(unjudged(e)),
    };
    if let Some(bar) = crate::setup_stock::effective_stock_aabb(world, setup) {
        let low = (a.stop.z - below.0).min(b.start.z - below.1);
        if low < bar.max.z - EPS {
            return Some(format!(
                "the rapid between them starts or ends at Z {low:.3}, beside a bar that ends at Z {:.3}, and could go through it - regenerate both operations",
                bar.max.z
            ));
        }
    }
    let (mut turning, mut fixed) = ((Vec::new(), Vec::new()), (Vec::new(), Vec::new()));
    crate::fixture::for_each_workholding_box(world, setup, |name, steel, stands| {
        let to = if stands { &mut fixed } else { &mut turning };
        to.0.push(steel);
        to.1.push(name.to_owned());
    });
    if turning.0.is_empty() && fixed.0.is_empty() {
        return None;
    }
    match operation::steel_between(world, &b.op, (from, b.start), &b.tool, (&turning.0, &fixed.0)) {
        Ok(None) => None,
        Ok(Some(n)) => {
            let name = turning.1.iter().chain(&fixed.1).nth(n).map_or("a fixture", String::as_str);
            Some(format!("on the rapid between them tool '{}' strikes a fixture ({name}) - move the fixture, or raise the clearance height of both", b.op.tool))
        }
        Err(e) => Some(unjudged(e)),
    }
}

/// `p` moved by `(dr, dz)`: away from the spindle through `origin`, and
/// along it. A point on the spindle goes out along +Y, the side that the
/// turning paths stand on.
fn shifted(p: Point3, origin: [f64; 3], (dr, dz): (f64, f64)) -> Point3 {
    let (x, y) = (p.x - origin[0], p.y - origin[1]);
    let r = x.hypot(y);
    let (ux, uy) = if r > EPS { (x / r, y / r) } else { (0.0, 1.0) };
    Point3::new(p.x + ux * dr, p.y + uy * dr, p.z + dz)
}

/// Once for a program with a tool change: what a turner must look at
/// himself.
pub(super) fn not_judged(world: &World) -> Option<String> {
    let changes = ends(world).windows(2).any(|w| matches!(w, [Some(a), Some(b)] if a.op.tool != b.op.tool));
    changes.then(|| {
        "the swing of the turret at a tool change is not checked: each tool changes in front of the bar, where the last cut left it - \
         make sure that the longest tool in the turret clears the part, the chuck and the tailstock there"
            .into()
    })
}
