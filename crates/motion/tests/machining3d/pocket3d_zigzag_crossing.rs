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
    let mut bad = Vec::new();
    let mut runs = 0;
    for strategy in [PocketStrategy::Zigzag, PocketStrategy::Auto] {
        for channel in [7.0, 8.0, 9.5, 11.0, 13.0] {
            for (h_left, h_right) in [(20.0, 20.0), (20.0, 7.0), (5.0, 20.0)] {
                for stl in [0.0, 0.3, 0.8] {
                    for stepover in [2.4, 3.6] {
                        let p = params(strategy, stepover, stl);
                        let t = match pocket3d(&model(channel, h_left, h_right), &rect(-35.0, -25.0, 35.0, 25.0), &p) {
                            Ok(t) => t,
                            Err(e) => {
                                bad.push(format!("{strategy:?} c{channel} h{h_left}/{h_right} stl{stl} so{stepover}: refused {e:?}"));
                                continue;
                            }
                        };
                        runs += 1;
                        let feeds = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).count();
                        assert!(feeds > 10, "the case cuts ({feeds} feeds)");
                        let crossed = crossed_pairs(&t, 0.01);
                        if let Some(&[a, b]) = crossed.first() {
                            let ctx: Vec<String> = (a.saturating_sub(2)..=(a + 2).min(t.moves.len() - 1))
                                .chain(b.saturating_sub(2)..=(b + 2).min(t.moves.len() - 1))
                                .map(|i| describe(&t, i))
                                .collect();
                            bad.push(format!(
                                "{strategy:?} c{channel} h{h_left}/{h_right} stl{stl} so{stepover}: {} pairs, first {a}/{b}\n  {}\n  notes {:?}",
                                crossed.len(),
                                ctx.join("\n  "),
                                t.notes
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(runs > 0);
    assert!(bad.is_empty(), "{} of {runs} cases cross:\n{}", bad.len(), bad.join("\n"));
}
