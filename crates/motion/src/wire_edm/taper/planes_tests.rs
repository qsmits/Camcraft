//! The taper's section laws (#4762): a start hole or a lead that is
//! clear on the top plane and inside the product further down is refused
//! by name, on both sides and under both corner rules.
//!
//! The wire and gap below are SYNTHETIC - a plausible size, from no
//! machine's manual (#290 D4, D10).

use super::planes::{judge, Cut};
use super::{wire_contour_tapered, WireCorner, WireTaper};
use crate::geo2d::{Loop, Point2};
use crate::wire_edm::{WireParams, WireSide};

fn params(side: WireSide, start: (f64, f64)) -> WireParams {
    WireParams {
        wire_diameter: 0.25,
        gap: 0.04,
        condition: "C110".into(),
        side,
        start: Some(Point2::new(start.0, start.1)),
        plane_z: -12.0,
        tabs: None,
        stock: None,
        clearance: 1.0,
        sharp_corners: false,
        overlap: 0.0,
    }
}

fn taper(angle_deg: f64, corner: WireCorner) -> WireTaper {
    WireTaper { angle_deg, top_z: 0.0, max_deg: Some(15.0), machine: "M".into(), corner }
}

fn poly(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

/// A 40 x 20 rectangle centred on the origin, its corners of radius 2
/// drawn in 3-degree facets: a die's wire can cut each of them.
fn rounded() -> Loop {
    let (hx, hy, r) = (18.0, 8.0, 2.0);
    let mut pts = Vec::new();
    for (cx, cy, a0) in [(hx, hy, 0.0_f64), (-hx, hy, 90.0), (-hx, -hy, 180.0), (hx, -hy, 270.0)] {
        for s in 0..=30 {
            let t = (a0 + 3.0 * f64::from(s)).to_radians();
            pts.push((cx + r * t.cos(), cy + r * t.sin()));
        }
    }
    poly(&pts)
}

fn outcome(loops: &[Loop], p: &WireParams, t: &WireTaper) -> Result<(), String> {
    wire_contour_tapered(loops, &[], p, t).map(|_| ()).map_err(|e| e.to_string())
}

/// #4762, the issue's own cases: the start hole is clear of the top-plane
/// path, and on the programmed plane Z-12 it stands inside the product's
/// lower section (the lower finished edge of the punch is at x = -20.629).
#[test]
fn a_start_hole_inside_the_lower_section_is_refused_on_both_sides() {
    let loops = [rect(-20.0, -10.0, 20.0, 10.0)];
    let mut accepted = Vec::new();
    for (side, a, sx) in [(WireSide::Punch, 3.0, -20.4), (WireSide::Die, -3.0, -19.6)] {
        if outcome(&loops, &params(side, (sx, 0.0)), &taper(a, WireCorner::Mitre)).is_ok() {
            accepted.push(side);
        }
    }
    assert!(accepted.is_empty(), "a start hole inside the lower part section was accepted: {accepted:?}");
}

/// #4762: the refusal names the start hole, the plane and the side, under
/// the mitre and the cone corner rule. A die is cut on the rounded profile
/// (the sharp rectangle's corners are a different refusal).
#[test]
fn the_lower_plane_refusal_names_the_start_hole_and_the_plane() {
    let (sharp, round) = ([rect(-20.0, -10.0, 20.0, 10.0)], [rounded()]);
    for corner in [WireCorner::Mitre, WireCorner::Cone] {
        for (loops, side, a, sx) in [(&sharp, WireSide::Punch, 3.0, -20.4), (&round, WireSide::Die, -3.0, -19.6)] {
            let err = outcome(loops, &params(side, (sx, 0.0)), &taper(a, corner)).expect_err("refused");
            assert!(
                err.contains(&format!("the start hole at X{sx:.3} Y0.000")) && err.contains("Z-12.000") && err.contains(side.word()),
                "{corner:?} {side:?}: {err}"
            );
        }
    }
}

/// The controls: a start hole that is clear of the path on both planes
/// still cuts, on both sides and under both corner rules.
#[test]
fn a_start_hole_clear_on_both_planes_still_cuts() {
    let (sharp, round) = ([rect(-20.0, -10.0, 20.0, 10.0)], [rounded()]);
    for corner in [WireCorner::Mitre, WireCorner::Cone] {
        for (loops, side, a, sx) in [
            (&sharp, WireSide::Punch, 3.0, -20.8),
            (&sharp, WireSide::Punch, -3.0, -20.4),
            (&round, WireSide::Die, -3.0, -19.2),
            (&round, WireSide::Die, 3.0, -19.6),
        ] {
            let got = outcome(loops, &params(side, (sx, 0.0)), &taper(a, corner));
            assert!(got.is_ok(), "{corner:?} {side:?} {a} degrees from X{sx}: {got:?}");
        }
    }
}

/// #4762: a punch with a 0.8 mm neck, narrowed 3 degrees downward. The
/// start hole stands outside the path on each plane, and the lead to the
/// lower end of the neck's side crosses the lower path of the far side.
#[test]
fn a_lead_that_crosses_the_lower_wire_path_is_refused() {
    let neck = [poly(&[
        (-20.0, -10.0),
        (-10.0, -10.0),
        (-10.0, -0.4),
        (10.0, -0.4),
        (10.0, -10.0),
        (20.0, -10.0),
        (20.0, 10.0),
        (10.0, 10.0),
        (10.0, 0.4),
        (-10.0, 0.4),
        (-10.0, 10.0),
        (-20.0, 10.0),
    ])];
    let p = WireParams { sharp_corners: true, ..params(WireSide::Punch, (0.0, 5.0)) };
    let err = outcome(&neck, &p, &taper(-3.0, WireCorner::Mitre)).expect_err("refused");
    assert!(err.contains("the lead from the start hole at X0.000 Y5.000") && err.contains("crosses") && err.contains("Z-12.000"), "{err}");
    // The same lead on a neck that stays open on the lower plane cuts.
    let wide = [poly(&[
        (-20.0, -10.0),
        (-10.0, -10.0),
        (-10.0, -2.0),
        (10.0, -2.0),
        (10.0, -10.0),
        (20.0, -10.0),
        (20.0, 10.0),
        (10.0, 10.0),
        (10.0, 2.0),
        (-10.0, 2.0),
        (-10.0, 10.0),
        (-20.0, 10.0),
    ])];
    let got = outcome(&wide, &p, &taper(-3.0, WireCorner::Mitre));
    assert!(got.is_ok(), "{got:?}");
}

/// #4762: the sections between the two planes are judged too. A ruled
/// surface whose lower ring stands 20 mm along X from its top ring passes
/// over a start hole that is outside the ring on both planes.
#[test]
fn a_section_between_the_planes_is_judged() {
    let h = 12.0;
    let len = (20.0_f64 * 20.0 + h * h).sqrt();
    let pose = [-20.0 / len, 0.0, h / len];
    let lean: Vec<(Point2, [f64; 3])> =
        [(20.0, 5.0), (20.0, 0.0), (30.0, 0.0), (30.0, 10.0), (20.0, 10.0), (20.0, 5.0)].iter().map(|&(x, y)| (Point2::new(x, y), pose)).collect();
    let cut = |x: f64| Cut { lean: &lean, start: Point2::new(x, 5.0), side: WireSide::Punch, top_z: 0.0, height: h, angle_deg: 3.0 };
    // At X14 the start hole is outside the top ring (X0..10) and the lower
    // ring (X20..30); the section at Z-7.5 (X12.5..22.5) is the lowest one
    // that holds it.
    let err = judge(&cut(14.0)).expect_err("refused").to_string();
    assert!(err.contains("the start hole at X14.000 Y5.000") && err.contains("Z-7.500"), "{err}");
    // Past the lower ring the start hole is outside every section, and its
    // lead to the first point at (20, 5) crosses the side at X30.
    let err = judge(&cut(35.0)).expect_err("refused").to_string();
    assert!(err.contains("the lead from the start hole at X35.000 Y5.000") && err.contains("Z-12.000"), "{err}");
    // Before the top ring the start hole is outside every section, and its
    // lead meets the first point of each and crosses nothing.
    assert!(judge(&cut(-5.0)).is_ok());
}
