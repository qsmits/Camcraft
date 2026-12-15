//! #7035: zigzag 3D Pocket around two islands with a narrow channel
//! between them. The rows split at the islands and the planner enters
//! the far parts again. No two feed moves may cross in XY at one depth,
//! and the verifier must not block the path for a crossing.
//!
//! Provenance: our own regression for #7035 over `machining3d::pocket3d`
//! and `verify::crossed_pairs`; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::load::DEFAULT_OPTIMAL_LOAD;
use camcraft_motion::machining2d::{PassStart, PocketStrategy};
use camcraft_motion::machining3d::{Pocket3DParams, pocket3d};
use camcraft_motion::verify::crossed_pairs;

fn cuboid(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([lo[0], hi[0]][i & 1], [lo[1], hi[1]][(i >> 1) & 1], [lo[2], hi[2]][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)]
        .into_iter()
        .flatten()
        .collect()
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let l = Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]);
    Region::new(vec![l.expect("loop")]).expect("region")
}

/// A floor plate, a left island to `h_left` and a right island to
/// `h_right`, with a channel of width `channel` between them.
fn model(channel: f64, h_left: f64, h_right: f64) -> Vec<Triangle> {
    let mut f = cuboid([-40.0, -30.0, -5.0], [40.0, 30.0, 0.0]);
    f.extend(cuboid([-22.0, -14.0, 0.0], [-channel / 2.0, 14.0, h_left]));
    f.extend(cuboid([channel / 2.0, -10.0, 0.0], [20.0, 16.0, h_right]));
    f
}

/// A wedge over `x0..x1, y0..y1` that rises from Z 0 at `x0` to `h`
/// at `x1`, outward normals.
fn wedge(x0: f64, y0: f64, x1: f64, y1: f64, h: f64) -> Vec<Triangle> {
    let (a, b, c, d) = (Point3::new(x0, y0, 0.0), Point3::new(x1, y0, 0.0), Point3::new(x1, y1, 0.0), Point3::new(x0, y1, 0.0));
    let (e, f) = (Point3::new(x1, y0, h), Point3::new(x1, y1, h));
    vec![
        Triangle::new(a, d, c),
        Triangle::new(a, c, b),
        Triangle::new(b, c, f),
        Triangle::new(b, f, e),
        Triangle::new(a, e, f),
        Triangle::new(a, f, d),
        Triangle::new(a, b, e),
        Triangle::new(d, f, c),
    ]
}

/// The floor plate and the left island of [`model`], with a wedge in
/// place of the right island.
fn wedge_model(channel: f64, h_left: f64) -> Vec<Triangle> {
    let mut f = cuboid([-40.0, -30.0, -5.0], [40.0, 30.0, 0.0]);
    f.extend(cuboid([-22.0, -14.0, 0.0], [-channel / 2.0, 14.0, h_left]));
    f.extend(wedge(channel / 2.0, -10.0, 20.0, 16.0, 12.0));
    f
}

fn params(strategy: PocketStrategy, stepover: f64, stl: f64) -> Pocket3DParams {
    Pocket3DParams {
        links: Links::ROUGH3D,
        tool_diameter: 6.0,
        stepover,
        stock_to_leave: stl,
        clearance_z: 25.0,
        top_z: 12.0,
        bottom_z: 0.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy,
        retract_z: Some(15.0),
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
        pass_start: PassStart::Auto,
    }
}

fn describe(t: &Toolpath, i: usize) -> String {
    let m = &t.moves[i];
    format!("#{i} {:?} ({:.3},{:.3},{:.3})->({:.3},{:.3},{:.3})", m.kind, m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z)
}

#[test]
fn zigzag_islands_channel_has_no_same_depth_feed_crossings() {
    use camcraft_motion::links::Link;
    use camcraft_motion::machining3d::pocket3d_offset;
    let mut bad = Vec::new();
    let mut runs = 0;
    let mut lifts = 0;
    for strategy in [PocketStrategy::Zigzag, PocketStrategy::Auto] {
        for entry in [Entry3D::Helix, Entry3D::Ramp] {
            for shell in [false, true] {
                for channel in [7.0, 9.5] {
                    for shape in 0..3 {
                        for stepdown in [2.0, 1.3, 0.7] {
                            let mut p = params(strategy, 2.4, 0.5);
                            p.entry = entry;
                            p.stepdown = stepdown;
                            p.links.level = Link::KeepDown;
                            let m = match shape {
                                0 => model(channel, 20.0, 20.0),
                                1 => wedge_model(channel, 20.0),
                                _ => wedge_model(channel, 7.0),
                            };
                            let fp = rect(-35.0, -25.0, 35.0, 25.0);
                            let res = if shell { pocket3d_offset(&m, &fp, &p) } else { pocket3d(&m, &fp, &p) };
                            let case = format!("{strategy:?} {entry:?} shell{shell} c{channel} shape{shape} sd{stepdown}");
                            let t = match res {
                                Ok(t) => t,
                                Err(e) => {
                                    bad.push(format!("{case}: refused {e:?}"));
                                    continue;
                                }
                            };
                            runs += 1;
                            lifts += usize::from(t.notes.iter().any(|n| n.contains("instead of the keep-down")));
                            let crossed = crossed_pairs(&t, 0.01);
                            if let Some(&[a, b]) = crossed.first() {
                                let last = t.moves.len() - 1;
                                let ctx: Vec<String> = (a.saturating_sub(3)..=(a + 2).min(last))
                                    .chain(b.saturating_sub(3)..=(b + 2).min(last))
                                    .map(|i| describe(&t, i))
                                    .collect();
                                bad.push(format!("{case}: {} pairs, first {a}/{b}\n  {}\n  notes {:?}", crossed.len(), ctx.join("\n  "), t.notes));
                            }
                        }
                    }
                }
            }
        }
    }
    eprintln!("runs {runs}, runs with keep-down lifts {lifts}");
    assert!(runs > 0);
    assert!(bad.is_empty(), "{} of {runs} cases cross:\n{}", bad.len(), bad.join("\n"));
}
