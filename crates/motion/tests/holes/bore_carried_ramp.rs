//! #2301: a bore-side contour (`Side::Inside`) cuts only its ring, never
//! the core inside it. A substituted axial dive on a later level that
//! lands off the cut path (along the first pass, a wall margin inward)
//! has its footprint over the uncut core, which stands at the top of the
//! material - not at the plane above. The rapid down to that dive must
//! stop the plunge height over the material's top there, never inside
//! the core (verify's RapidInStock).
//!
//! Gate map (#2301): covers camcraft_motion::machining2d (contour_bore,
//! descent_dive), camcraft_motion::verify.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::Point3;
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

fn round(r: f64) -> Region {
    let pts = (0..256)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / 256.0;
            Point2::new(r * t.cos(), r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

fn bore(entry: Entry3D, stepdown: f64, links: Links) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        retract_z: 15.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Linear { length: 2.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.5,
        blend_turns: false, blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn seg_dist(p: Point2, a: Point3, b: Point3) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

fn check(t: &Toolpath, region: &Region, stock_top_z: f64) -> Vec<Warning> {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 20.0, holder_len: 60.0 };
    let cx = VerifyContext {
        region,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z,
        clearance_z: 25.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    verify(t, &cx)
}

/// The issue's case: carried stock 5 mm over Top Z (#1559), a linear
/// lead and a Ramp entry whose chord is blocked on the later levels, for
/// the planar and the retract level link. #8368: those dives now land at
/// the lead-in's start, on the path, so this pins that verify finds no
/// fault and the first level stays at Top Z; the core-top branch itself
/// is pinned by `a_bore_dive_rapid_stops_over_the_material_at_its_point`.
#[test]
fn the_bore_dive_under_carried_stock_passes_verify() {
    const CARRIED: f64 = 5.0;
    let hole = round(10.0);
    let mut bad = Vec::new();
    for (ln, links) in [("planar", Links::PLANAR), ("retract", Links { level: Link::Retract, ..Links::PLANAR })] {
        let mut links = links;
        links.approach.material_top = Some(CARRIED);
        links.approach.stock_top = Some(CARRIED);
        let t = contour(&hole, &bore(Entry3D::Ramp, 2.0, links)).expect("bore contour");
        assert!(t.notes.iter().any(|n| n.contains("axial dive")), "{ln}: the case takes no substituted dive: {:?}", t.notes);
        let w = check(&t, &hole, CARRIED);
        if !w.is_empty() {
            bad.push(format!("{ln}: verify {w:?} notes {:?}", t.notes));
        }
        let first = t.moves.iter().find(|m| m.kind == MoveKind::Feed && (m.to.z - m.from.z).abs() <= 1e-9).map(|m| m.to.z);
        if first != Some(0.0) {
            bad.push(format!("{ln}: first level {first:?}, not Top Z 0"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The other half of the law: every level's dive starts the plunge height
/// over the plane above - no feed through the air an earlier dive left.
/// #8368: the dives land at the lead-in's start, where the carried band's
/// ramp ended at Z 0 (the room's point, 0.65 mm off it, reaches over the
/// core that no ring cut), so the plunges start at Z 2, Z 0 and Z -2.
#[test]
fn the_later_bore_dives_start_over_the_plane_above() {
    let hole = round(10.0);
    let mut links = Links::PLANAR;
    links.approach.material_top = Some(5.0);
    links.approach.stock_top = Some(5.0);
    let h = links.approach.plunge_height;
    let t = contour(&hole, &bore(Entry3D::Ramp, 2.0, links)).expect("bore contour");
    let starts: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.from.z).collect();
    assert_eq!(starts, vec![0.0 + h, -2.0 + h, -4.0 + h], "plunge starts; notes {:?}", t.notes);
}

/// #2301's start-Z law for a dive that stands off the path: a Ramp entry,
/// a Plunge transition and no lead, so the Plunge arm dives at the floor's
/// room, over the core that no ring cut. A dive's rapid stops the plunge
/// height over the material standing at its XY - the carried top where no
/// earlier cut reached, else the floor the deepest earlier cut there left -
/// never inside it (Z 0 + h over the core was #2301's fault), and verify
/// finds no fault. This pins only where the rapid stops. How deep the
/// Plunge arm then cuts into the core (carried + stepdown on the first
/// lower level) is pre-existing behaviour on main and is NOT blessed by
/// this pin; it is tracked in #8444.
#[test]
fn a_bore_dive_rapid_stops_over_the_material_at_its_point() {
    const CARRIED: f64 = 5.0;
    const R: f64 = 3.0;
    let hole = round(10.0);
    for (ln, level) in [("planar", Link::Clearance), ("retract", Link::Retract)] {
        let mut links = Links { level, transition: Some(Entry3D::Plunge), ..Links::PLANAR };
        links.approach.material_top = Some(CARRIED);
        links.approach.stock_top = Some(CARRIED);
        let h = links.approach.plunge_height;
        let mut p = bore(Entry3D::Ramp, 2.0, links);
        p.lead = Lead::None;
        let t = contour(&hole, &p).expect("bore contour");
        assert!(t.moves.iter().any(|m| m.kind == MoveKind::Plunge), "{ln}: the case takes no plunge; notes {:?}", t.notes);
        for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Plunge) {
            let xy = Point2::new(m.to.x, m.to.y);
            // The material top at the dive's XY: the carried top, lowered
            // to the lowest Z of any earlier cut whose chords pass within
            // the tool's radius (less a margin) of it.
            let top = t.moves[..i]
                .iter()
                .filter(|q| q.kind != MoveKind::Rapid)
                .filter(|q| q.segments3(0.01).iter().any(|(a, b)| seg_dist(xy, *a, *b) <= R - 0.05))
                .map(|q| q.from.z.min(q.to.z))
                .fold(CARRIED, f64::min);
            assert!(
                (m.from.z - (top + h)).abs() < 1e-9,
                "{ln}: the plunge at {xy:?} starts at Z {}, not {} over the material; notes {:?}",
                m.from.z,
                top + h,
                t.notes
            );
        }
        let w = check(&t, &hole, CARRIED);
        assert!(w.is_empty(), "{ln}: verify {w:?}");
    }
}
