//! #8351 kernel laws: a nose ride cuts the way its tool points. Toward the
//! chuck it enters from the air in front of the free end, never feeds back
//! toward it, and its rapids stay outside the bar; toward the free end the
//! ride is the one it always was; a wall that falls away behind an edge
//! with no contact there is refused by name.
//!
//! Gate map (M4.4): covers camcraft_motion::turning (direction, ride, prof,
//! contour, bore). Provenance: our own revolved fixtures.
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::turning::profile::Frame;
use camcraft_motion::turning::{
    bore_in, chamfer_in, multi_pass_in, profile_finish_in, profile_rough_in, taper_in, BoreParams, ChamferParams,
    MultiPassParams, ProfileFinishParams, ProfileRoughParams, StockEnv, TaperParams, Way,
};

const NOSE: f64 = 0.8;
const TOL: f64 = 0.05;
const BAR_R: f64 = 22.0;
const BAR_TOP: f64 = 42.0;
const CHUCK: Way = Way::Chuck { both: false };
const NEUTRAL: Way = Way::Chuck { both: true };
const FREE: Way = Way::FreeEnd { both: false };

fn revolve(meridian: &[(f64, f64)]) -> Vec<Triangle> {
    let v = |j: usize, r: f64, z: f64| {
        let th = std::f64::consts::TAU * j as f64 / 32.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut t = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..32 {
            let (a, b, c, d) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                t.push(Triangle::new(a, d, c));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a, b, d));
            } else {
                t.extend([Triangle::new(a, b, d), Triangle::new(a, d, c)]);
            }
        }
    }
    t
}

/// Diameter 40 to Z 20, diameter 30 to the free end at Z 40.
fn step() -> Vec<Triangle> {
    revolve(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (15.0, 20.0), (15.0, 40.0), (0.0, 40.0)])
}

/// [`step`] with a neck of diameter 24 at Z 8 to 14, behind the shoulder.
fn neck() -> Vec<Triangle> {
    revolve(&[(0.0, 0.0), (20.0, 0.0), (20.0, 8.0), (12.0, 8.0), (12.0, 14.0), (20.0, 14.0), (20.0, 20.0), (15.0, 20.0), (15.0, 40.0), (0.0, 40.0)])
}

fn bar(part: &[Triangle], bottom: f64) -> Option<StockEnv> {
    let f = Frame::about(part).expect("axis");
    Some(StockEnv { r_out: BAR_R, clearance: 1.0, s_top: f.station_of(BAR_TOP), s_bot: f.station_of(bottom) })
}

fn rough(top: f64, bottom: f64) -> ProfileRoughParams {
    ProfileRoughParams {
        clearance_z: 67.0, top_z: top, bottom_z: bottom, stepdown: 0.5, stock_to_leave: 0.25,
        feed: 1200.0, plunge_feed: 300.0, nose_radius: NOSE, tolerance: TOL,
    }
}

fn finish(top: f64, bottom: f64) -> ProfileFinishParams {
    ProfileFinishParams { clearance_z: 67.0, top_z: top, bottom_z: bottom, feed: 1200.0, plunge_feed: 300.0, nose_radius: NOSE, tolerance: TOL }
}

fn rho(p: Point3) -> f64 {
    p.x.hypot(p.y)
}

/// The feed moves toward the free end and toward the chuck (mm).
fn feeds(t: &Toolpath) -> (f64, f64) {
    let dz = |m: &Move| m.to.z - m.from.z;
    let cuts = || t.moves.iter().filter(|m| m.kind == MoveKind::Feed);
    (cuts().map(|m| dz(m).max(0.0)).sum(), cuts().map(|m| (-dz(m)).max(0.0)).sum())
}

/// Every rapid keeps the nose outside the bar: past its radius all the way
/// (a straight move's least radius is at an end, or it is radial in front).
fn rapids_in_air(t: &Toolpath) {
    for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid) {
        let outside = rho(m.from).min(rho(m.to)) >= BAR_R + NOSE - 1e-9;
        let in_front = m.from.z.min(m.to.z) >= BAR_TOP + NOSE - 1e-9;
        assert!(outside || in_front, "rapid {i} enters the bar: {m:?}");
    }
}

fn all_outside(way: Way, stock: Option<StockEnv>, part: &[Triangle]) -> Vec<(&'static str, Toolpath)> {
    let multi = MultiPassParams {
        tolerance: TOL, clearance_z: 67.0, top_z: 40.0, bottom_z: 0.0, stepdown: 0.5, stock_to_leave: 0.25, passes: 3,
        feed: 1200.0, plunge_feed: 300.0, nose_radius: NOSE,
    };
    vec![
        ("rough", profile_rough_in(part, &rough(40.0, 0.0), stock, way).expect("rough")),
        ("finish", profile_finish_in(part, &finish(40.0, 0.0), stock, way).expect("finish")),
        ("multi-pass", multi_pass_in(part, &multi, stock, way).expect("multi-pass")),
    ]
}

#[test]
fn a_tool_toward_the_chuck_cuts_only_toward_it_from_in_front_of_the_bar() {
    let part = step();
    for (name, t) in all_outside(CHUCK, bar(&part, -2.0), &part) {
        let (up, down) = feeds(&t);
        assert!(up < 1e-9, "{name}: {up} mm of feed toward the free end");
        assert!(down > 39.0, "{name}: {down}");
        let first = t.moves[0];
        assert_eq!(first.kind, MoveKind::Rapid, "{name}");
        assert!(first.to.z >= BAR_TOP + NOSE, "{name}: the first rapid ends at Z {}", first.to.z);
        assert!(rho(first.to) >= BAR_R + NOSE, "{name}: the first rapid ends at radius {}", rho(first.to));
        rapids_in_air(&t);
        assert!(t.is_chained(), "{name}");
    }
}

#[test]
fn the_passes_go_from_the_outside_to_the_inside_and_leave_the_bar_before_they_return() {
    let part = step();
    let t = profile_rough_in(&part, &rough(40.0, 0.0), bar(&part, -2.0), CHUCK).expect("rough");
    // The radius each pass enters at: the feed after the rapid in front.
    let entries: Vec<f64> = t.moves.windows(2).filter(|w| w[0].kind == MoveKind::Rapid && w[1].kind == MoveKind::Feed).map(|w| rho(w[1].from)).collect();
    // 7 mm to the leave of 0.25 in steps of 0.5 at the most.
    assert_eq!(entries.len(), 14, "{entries:?}");
    assert!(entries.windows(2).all(|w| w[1] < w[0]), "{entries:?}");
    // The move that ends each pass goes straight out, at feed: the bar runs
    // on 2 mm behind it.
    for w in t.moves.windows(2).filter(|w| w[0].kind == MoveKind::Feed && w[1].kind == MoveKind::Rapid) {
        assert!((w[0].from.z - w[0].to.z).abs() < 1e-9 && rho(w[0].to) > rho(w[0].from), "{:?}", w[0]);
    }
}

#[test]
fn a_bar_that_ends_with_the_cut_is_left_at_rapid() {
    let part = step();
    let t = profile_finish_in(&part, &finish(40.0, 0.0), bar(&part, 0.0), CHUCK).expect("finish");
    let out = t.moves.iter().rposition(|m| m.kind == MoveKind::Feed).expect("a cut") + 1;
    assert!(rho(t.moves[out].to) > rho(t.moves[out].from) && (t.moves[out].to.z - t.moves[out].from.z).abs() < 1e-9);
}

#[test]
fn both_ways_cut_the_same_curve() {
    // The same points in the opposite order, so the surface is the same.
    let part = step();
    let points = |way| {
        let t = profile_finish_in(&part, &finish(40.0, 0.0), bar(&part, -2.0), way).expect("finish");
        let mut v: Vec<(i64, i64)> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z <= 40.0 && rho(m.to) < 21.0)
            .map(|m| ((m.to.z * 1e6).round() as i64, (rho(m.to) * 1e6).round() as i64)).collect();
        v.sort_unstable();
        v
    };
    assert_eq!(points(NEUTRAL), points(Way::FreeEnd { both: true }));
}

#[test]
fn a_neck_behind_a_shoulder_needs_a_neutral_tool() {
    let part = neck();
    for (way, word) in [(CHUCK, "toward the chuck"), (FREE, "toward the free end")] {
        for e in [
            profile_rough_in(&part, &rough(40.0, 0.0), bar(&part, -2.0), way).expect_err("a neck").to_string(),
            profile_finish_in(&part, &finish(40.0, 0.0), bar(&part, -2.0), way).expect_err("a neck").to_string(),
        ] {
            assert!(e.contains("smaller in radius") && e.contains(word) && e.contains("orientation 6"), "{e}");
        }
    }
    let t = profile_finish_in(&part, &finish(40.0, 0.0), bar(&part, -2.0), NEUTRAL).expect("a neutral tool follows it");
    assert!(feeds(&t).0 < 1e-9);
}

#[test]
fn a_window_behind_a_larger_part_is_refused_or_plunged_by_a_neutral_tool() {
    // The part's big end is at the free end: the window under it cannot be
    // reached along the bar.
    let part = revolve(&[(0.0, 0.0), (15.0, 0.0), (15.0, 20.0), (20.0, 20.0), (20.0, 40.0), (0.0, 40.0)]);
    let e = profile_finish_in(&part, &finish(15.0, 0.0), bar(&part, -2.0), CHUCK).expect_err("behind the big end").to_string();
    assert!(e.contains("cannot reach the cut from the free end") && e.contains("Z 15.000"), "{e}");
    let t = profile_finish_in(&part, &finish(15.0, 0.0), bar(&part, -2.0), NEUTRAL).expect("a neutral tool plunges");
    assert!((t.moves[0].to.z - 15.0).abs() < 1e-9 && rho(t.moves[0].to) >= BAR_R + NOSE);
    rapids_in_air(&t);
}

#[test]
fn a_window_that_ends_under_a_smaller_free_end_is_reached_along_the_bar() {
    let part = step();
    let t = profile_finish_in(&part, &finish(15.0, 0.0), bar(&part, -2.0), NEUTRAL).expect("a neutral tool plunges");
    assert!((t.moves[0].to.z - 15.0).abs() < 1e-9, "at the window's own top: {:?}", t.moves[0]);
    let t = profile_finish_in(&part, &finish(15.0, 0.0), bar(&part, -2.0), CHUCK).expect("the big end alone");
    assert!(t.moves[0].to.z >= BAR_TOP + NOSE);
    let lead = t.moves.iter().find(|m| m.kind == MoveKind::Feed).expect("a cut");
    assert!((rho(lead.from) - 20.8).abs() < 0.03 && (rho(lead.to) - 20.8).abs() < 0.03, "{lead:?}");
    rapids_in_air(&t);
}

#[test]
fn chamfer_and_taper_follow_the_tool_and_refuse_the_far_side() {
    // A chamfer at the free end grows toward the chuck; one at the chuck
    // end shrinks toward it.
    let part = revolve(&[(0.0, 0.0), (18.0, 0.0), (20.0, 2.0), (20.0, 38.0), (18.0, 40.0), (0.0, 40.0)]);
    let ch = |top, bottom| ChamferParams { tolerance: TOL, clearance_z: 67.0, top_z: top, bottom_z: bottom, angle_deg: 45.0, feed: 200.0, plunge_feed: 50.0, nose_radius: NOSE };
    let t = chamfer_in(&part, &ch(40.0, 38.0), bar(&part, -2.0), CHUCK).expect("the free end's chamfer");
    assert!(feeds(&t).0 < 1e-9);
    rapids_in_air(&t);
    let e = chamfer_in(&part, &ch(2.0, 0.0), bar(&part, -2.0), CHUCK).expect_err("the chuck end's chamfer").to_string();
    assert!(e.contains("toward the chuck"), "{e}");

    let cone = revolve(&[(0.0, 0.0), (20.0, 0.0), (16.0, 40.0), (0.0, 40.0)]);
    let tp = TaperParams { tolerance: TOL, clearance_z: 67.0, top_z: 40.0, bottom_z: 0.0, bottom_dia: 40.0, top_dia: 32.0, feed: 200.0, plunge_feed: 50.0, nose_radius: NOSE };
    let t = taper_in(&cone, &tp, bar(&cone, -2.0), CHUCK).expect("a cone that grows toward the chuck");
    assert!(feeds(&t).0 < 1e-9);
    rapids_in_air(&t);
    assert!(taper_in(&cone, &tp, bar(&cone, -2.0), FREE).is_err(), "the same cone falls away from a left-hand tool");
}

fn bored(meridian_hole: &[(f64, f64)]) -> Vec<Triangle> {
    let mut m = vec![(20.0, 0.0), (20.0, 40.0)];
    m.extend_from_slice(meridian_hole);
    m.push((20.0, 0.0));
    revolve(&m)
}

fn bore_params(top: f64, bottom: f64) -> BoreParams {
    BoreParams { tolerance: TOL, clearance_z: 67.0, top_z: top, bottom_z: bottom, feed: 120.0, plunge_feed: 40.0, nose_radius: 0.4, head_d: 10.0, shank_d: 10.0 }
}

#[test]
fn a_bar_toward_the_chuck_enters_at_the_mouth_and_leaves_centred() {
    // Radius 12 at the mouth, radius 9 at the chuck end.
    let part = bored(&[(12.0, 40.0), (9.0, 0.0)]);
    let front = Frame::about(&part).expect("axis").station_of(BAR_TOP);
    let t = bore_in(&part, &bore_params(40.0, 4.0), Some(front), CHUCK).expect("bore");
    let (up, down) = feeds(&t);
    assert!(up < 1e-9 && down > 36.0, "{up} up, {down} down");
    assert!(t.moves[0].to.z >= BAR_TOP + 0.4 && rho(t.moves[0].to) < 5.0, "the first rapid ends in front of the mouth, centred: {:?}", t.moves[0]);
    let n = t.moves.len();
    let (off, home) = (t.moves[n - 2], t.moves[n - 1]);
    assert!(off.kind == MoveKind::Rapid && rho(off.to) < rho(off.from) && (off.to.z - off.from.z).abs() < 1e-9, "off the wall first: {off:?}");
    assert!(home.kind == MoveKind::Rapid && (rho(home.to) - rho(home.from)).abs() < 1e-9 && home.to.z > BAR_TOP, "then out centred: {home:?}");
    assert!(t.is_chained());
}

#[test]
fn a_bore_that_opens_out_or_hides_behind_a_step_is_refused() {
    let cone = bored(&[(9.0, 40.0), (12.0, 0.0)]);
    let e = bore_in(&cone, &bore_params(40.0, 4.0), None, CHUCK).expect_err("opens toward the chuck").to_string();
    assert!(e.contains("larger in radius toward the chuck") && e.contains("orientation 4"), "{e}");
    let t = bore_in(&cone, &bore_params(40.0, 4.0), None, FREE).expect("a bar that cuts away from the chuck");
    assert!(feeds(&t).1 < 1e-9);
    // Radius 9 at the mouth, radius 12 behind a step at Z 20.
    let part = bored(&[(9.0, 40.0), (9.0, 20.0), (12.0, 20.0), (12.0, 0.0)]);
    let e = bore_in(&part, &bore_params(16.0, 4.0), None, CHUCK).expect_err("behind the step").to_string();
    assert!(e.contains("cannot reach the cut from the mouth"), "{e}");
}
