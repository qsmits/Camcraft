//! Provenance: analytic small closed pockets with curved walls (#7126) and this project's verify law (b).
//! Gate map (#7126): covers camcraft_motion::machining2d (pocket, pocket_emit ring arc fit, arc_side) with sim::verify.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{pocket, PocketParams, PocketStrategy};
use camcraft_motion::verify::{verify, Mode, ToolGeom, VerifyContext};

/// A 1/16 in end mill, as in the issue.
const D: f64 = 1.5875;

/// The chord excess of a meshed letter wall: more than half of the
/// verifier's 0.01 mm allowance, so the law keeps only 0.0025 mm.
const MESH_EXCESS: f64 = 0.0075;

/// A "D" (the lower counter of a raised "B"): the straight stem wall on
/// the left, a half-ellipse on the right, `w` x `h` mm.
fn counter(w: f64, h: f64) -> Region {
    let (a, b) = (w * 0.5, h * 0.5);
    let mut pts = vec![Point2::new(0.0, 0.0)];
    for i in 0..=96 {
        let t = (-90.0 + 180.0 * f64::from(i) / 96.0).to_radians();
        pts.push(Point2::new(a + a * t.cos(), b + b * t.sin()));
    }
    pts.push(Point2::new(0.0, h));
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

fn ellipse(w: f64, h: f64) -> Region {
    let pts = (0..256)
        .map(|i| {
            let t = (360.0 * f64::from(i) / 256.0).to_radians();
            Point2::new(w * 0.5 * t.cos(), h * 0.5 * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

fn params(strategy: PocketStrategy, leave: f64) -> PocketParams {
    PocketParams {
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        tool_diameter: D,
        stepover: D * 0.4,
        stock_to_leave: leave,
        clearance_z: 5.0,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -2.03,
        stepdown: 0.508,
        feed: 400.0,
        plunge_feed: 80.0,
        climb: true,
        strategy,
        entry: Entry3D::Plunge,
        helix_radius: 0.3,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
    }
}

fn seg_dist(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let s = dx * dx + dy * dy;
    let t = if s > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / s).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

/// How far the cutter centre comes inside one radius of the wall, read
/// on 0.2 um chords of every feed below the top.
fn overcut(region: &Region, path: &camcraft_motion::cl::Toolpath) -> f64 {
    let pts = region.loops()[0].points();
    let mut nearest = f64::INFINITY;
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < -0.1) {
        for (a, b) in m.chords(0.0002) {
            for q in [a, b] {
                for i in 0..pts.len() {
                    nearest = nearest.min(seg_dist(q, pts[i], pts[(i + 1) % pts.len()]));
                }
            }
        }
    }
    D * 0.5 - nearest
}

fn context<'a>(region: &'a Region, tool: &'a ToolGeom) -> VerifyContext<'a> {
    VerifyContext {
        region,
        stock: None,
        model: None,
        tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: 0.0,
        clearance_z: 5.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        model_excess: MESH_EXCESS,
        ..Default::default()
    }
}

// #7126: at stock to leave 0 the arc-fitted finish ring of a small curved
// pocket bowed up to 4 um into the wall (the two-sided fit's half of the
// tolerance), and on a meshed wall the verify held each level as "cuts
// past the finish surface". The ring arcs now pass their vertices on the
// cutter-centre area's side only: the ring touches the wall and the
// verify is silent.
#[test]
fn ring_arcs_in_a_small_curved_pocket_touch_the_wall_without_a_finding() {
    let r = D * 0.5;
    let tool = ToolGeom { radius: r, nose_radius: 0.0, flute_len: 10.0, shank_radius: r, shank_len: 20.0, holder_radius: 10.0, holder_len: 30.0 };
    for (name, region) in [("counter 3.3 x 2.1", counter(3.3, 2.1)), ("ellipse 3.0 x 2.4", ellipse(3.0, 2.4))] {
        for strategy in [PocketStrategy::OffsetRings, PocketStrategy::Waterline] {
            let path = pocket(&region, &params(strategy, 0.0)).expect("the pocket must generate");
            assert!(path.moves.iter().any(|m| m.arc.is_some()), "{name} {strategy:?}: the rings must still post arcs");
            let deep = overcut(&region, &path);
            assert!(deep <= 0.001, "{name} {strategy:?}: the ring cuts {deep:.5} mm past the wall");
            let found = verify(&path, &context(&region, &tool));
            assert!(found.is_empty(), "{name} {strategy:?}: {found:?}");
        }
    }
}
