//! #7786: the refusals of the V2 2D Pocket that read the walls: the count of
//! outlines, an island, a sharp corner and the outline that Auto cuts in
//! rows. The toolpath laws are in the app
//! (`view_prefs/planner_compare_pocket.rs`).

use super::*;
use crate::geo2d::Loop as Ring;
use crate::links::Links;

fn params(strategy: PocketStrategy) -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn circle(x: f64, r: f64) -> Vec<Point2> {
    (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(x + r * a.cos(), r * a.sin())).collect()
}

fn square(s: f64) -> Vec<Point2> {
    vec![Point2::new(-s, -s), Point2::new(s, -s), Point2::new(s, s), Point2::new(-s, s)]
}

fn refusal(strategy: PocketStrategy, loops: Vec<Vec<Point2>>) -> String {
    let walls = Region::new(loops.into_iter().map(|l| Ring::new(l).expect("loop")).collect()).expect("region");
    match pocket_v2(&params(strategy), &walls, &CornerRelief::default()) {
        Ok(path) => panic!("refused by name, got {} moves", path.moves.len()),
        Err(e) => e.to_string(),
    }
}

#[test]
fn walls_that_the_rings_do_not_plan_are_refused_by_name() {
    let ring = PocketStrategy::Waterline;
    let two = refusal(ring, vec![circle(-20.0, 15.0), circle(20.0, 15.0)]);
    assert!(two.contains("V2 pocket plans one pocket outline at a time"), "{two}");
    let island = refusal(ring, vec![circle(0.0, 15.0), circle(0.0, 4.0)]);
    assert!(island.contains("V2 pocket does not plan islands yet"), "{island}");
    let sharp = refusal(ring, vec![square(15.0)]);
    assert!(sharp.contains("V2 pocket is refused"), "{sharp}");
    let auto = refusal(PocketStrategy::Auto, vec![square(15.0)]);
    assert!(auto.contains("Auto picks Zigzag"), "{auto}");
}

/// The two-level V2 pocket of a round wall with the links `links` and the
/// retract plane `retract`.
fn two_levels(links: Links, retract: Option<f64>) -> crate::cl::Toolpath {
    let walls = Region::new(vec![Ring::new(circle(0.0, 15.0)).expect("loop")]).expect("region");
    let p = PocketParams { bottom_z: -4.0, retract_z: retract, links, ..params(PocketStrategy::Waterline) };
    pocket_v2(&p, &walls, &CornerRelief::default()).expect("plans")
}

/// The moves between the first and the last flat cut.
fn between_cuts(path: &crate::cl::Toolpath) -> &[crate::cl::Move] {
    let flat = |m: &crate::cl::Move| m.kind == crate::cl::MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9;
    let first = path.moves.iter().position(flat).expect("a cut");
    let last = path.moves.iter().rposition(flat).expect("a cut");
    &path.moves[first..=last]
}

/// #7796: the clearance link crosses at the clearance plane; the retract
/// link at the retract plane (at the start of a helix that starts above
/// it); both plan the same cuts.
#[test]
fn the_clearance_and_retract_links_cross_at_their_planes() {
    use crate::cl::MoveKind;
    let clear = two_levels(Links::PLANAR, None);
    let top = |path: &crate::cl::Toolpath| between_cuts(path).iter().filter(|m| m.kind == MoveKind::Rapid).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
    assert!((top(&clear) - 10.0).abs() < 1e-9, "{}", top(&clear));
    let links = Links { level: crate::links::Link::Retract, pass: crate::links::Link::Retract, ..Links::PLANAR };
    let hop = two_levels(links, Some(3.0));
    assert!((top(&hop) - 3.0).abs() < 1e-9, "{}", top(&hop));
    let cuts = |path: &crate::cl::Toolpath| path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count();
    assert_eq!(cuts(&clear), cuts(&hop), "the same cuts");
    // A retract plane under the start of the helix crosses at that start.
    let low = two_levels(links, Some(0.1));
    assert!(top(&low) > 0.1 && top(&low) < 1.0, "{}", top(&low));
}

/// #7796: the keep-down link stays at depth on a line in the material that
/// the cuts of that level cleared, and between levels descends by the rest
/// of the next level's helix; a hop that the kernel lifted (it would cross
/// a ring not cut yet) lifts by name; a short stay-down limit lifts each.
#[test]
fn the_keep_down_link_is_proved_or_lifts_by_name() {
    use crate::cl::MoveKind;
    let links = Links { level: crate::links::Link::KeepDown, pass: crate::links::Link::KeepDown, ..Links::PLANAR };
    let down = two_levels(links, Some(3.0));
    let moves = between_cuts(&down);
    // The level link: a line at Z-2, then the helix on from Z-2.
    let k = moves.windows(2).position(|w| w[0].kind == MoveKind::Feed && w[0].arc.is_none() && (w[0].to.z + 2.0).abs() < 1e-9 && w[1].arc.is_some() && (w[1].from.z + 2.0).abs() < 1e-9 && w[1].to.z < -2.0);
    assert!(k.is_some(), "a line at Z-2 and the helix from there");
    for m in moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_none()) {
        assert!(m.from.x.hypot(m.from.y) <= 12.0 + 1e-3 && m.to.x.hypot(m.to.y) <= 12.0 + 1e-3, "in the pocket: {m:?}");
    }
    // Only the hops that are not proved lift, each with a note.
    let lifts = moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z > m.from.z).count();
    let notes = down.notes.iter().filter(|n| n.contains("keep-down link") && n.contains(crate::links::NOT_PROVED)).count();
    assert_eq!(lifts, notes, "{:?}", down.notes);
    let clear = two_levels(Links::PLANAR, Some(3.0));
    assert!(lifts < between_cuts(&clear).iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z > m.from.z).count(), "it stays down somewhere");

    let short = two_levels(Links { max_stay_down: 1e-3, ..links }, Some(3.0));
    assert!(between_cuts(&short).iter().all(|m| !(m.kind == MoveKind::Feed && m.arc.is_none() && m.from.z == m.to.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 0.5 && m.from.x.hypot(m.from.y) > 11.0 && m.to.x.hypot(m.to.y) < 11.0)));
    assert!(short.notes.iter().any(|n| n.contains("keep-down link") && n.contains(crate::links::TOO_LONG)), "{:?}", short.notes);
}

/// #7796: the V2 pocket enters each level by a helix: the Helix transition
/// plans, the others are refused by name.
#[test]
fn each_level_transition_but_the_helix_is_refused_by_name() {
    let walls = Region::new(vec![Ring::new(circle(0.0, 15.0)).expect("loop")]).expect("region");
    let with = |t: Entry3D| PocketParams { links: Links { transition: Some(t), ..Links::PLANAR }, ..params(PocketStrategy::Waterline) };
    assert!(pocket_v2(&with(Entry3D::Helix), &walls, &CornerRelief::default()).is_ok());
    for (t, want) in [(Entry3D::Plunge, "a plunge level transition"), (Entry3D::Ramp, "a ramp level transition")] {
        let e = pocket_v2(&with(t), &walls, &CornerRelief::default()).expect_err(want).to_string();
        assert!(e.contains(want) && e.contains("by a helix"), "{e}");
    }
}

/// #7796: a keep-down line over material that no cut of its level cleared
/// is never proved: it lifts to the retract plane by name. A cut of 5 mm,
/// then a hop of 25 mm to the next cut at the same depth.
#[test]
fn a_keep_down_line_over_uncut_material_lifts_by_name() {
    use crate::cl::{Move, MoveKind, Toolpath};
    use crate::geometry::Point3;
    let at = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let mv = |kind, from, to| Move { kind, from, to, feed: (kind != MoveKind::Rapid).then_some(600.0), arc: None, axis: None, rotary: None };
    let path = Toolpath {
        moves: vec![
            mv(MoveKind::Feed, at(0.0, -2.0), at(5.0, -2.0)),
            mv(MoveKind::Rapid, at(5.0, -2.0), at(5.0, 10.0)),
            mv(MoveKind::Rapid, at(5.0, 10.0), at(30.0, 10.0)),
            mv(MoveKind::Plunge, at(30.0, 10.0), at(30.0, -2.0)),
            mv(MoveKind::Feed, at(30.0, -2.0), at(35.0, -2.0)),
        ],
        ..Toolpath::default()
    };
    let p = PocketParams { retract_z: Some(3.0), links: Links { pass: crate::links::Link::KeepDown, ..Links::PLANAR }, ..params(PocketStrategy::Waterline) };
    let out = links::relink(path, &p).expect("relinks");
    assert!(out.notes.iter().any(|n| n.contains("keep-down link from (5.000, 0.000) at Z-2.000") && n.contains(crate::links::NOT_PROVED)), "{:?}", out.notes);
    assert!(out.moves.iter().all(|m| !(m.kind == MoveKind::Feed && m.from.x < 6.0 && m.to.x > 29.0)), "no line over the uncut material: {:?}", out.moves);
    assert!(out.moves.iter().any(|m| m.kind == MoveKind::Rapid && (m.to.z - 3.0).abs() < 1e-9), "the retract plane: {:?}", out.moves);
}


#[test]
fn probe_7952_round() {
    use crate::cl::MoveKind;
    use crate::links::Link;
    let round = |r: f64, n: i32| -> Vec<Point2> { (0..n).map(|i| f64::from(i) * std::f64::consts::TAU / f64::from(n)).map(|a| Point2::new(r * a.cos(), r * a.sin())).collect() };
    for (name, pts) in [("r25", round(25.0, 720)), ("r40", round(40.0, 1440))] {
        let walls = Region::new(vec![Ring::new(pts).expect("loop")]).expect("region");
        for (lname, link) in [("clearance", Link::Clearance), ("retract", Link::Retract), ("keepdown", Link::KeepDown)] {
            for stay in [0.0, 5.0] {
                let links = Links { level: link, pass: link, max_stay_down: stay, ..Links::PLANAR };
                let p = PocketParams { bottom_z: -20.0, retract_z: Some(2.0), links, ..params(PocketStrategy::Waterline) };
                let t0 = std::time::Instant::now();
                let r = pocket_v2(&p, &walls, &CornerRelief::default());
                let dt = t0.elapsed().as_secs_f64();
                match r {
                    Ok(path) => {
                        let low_rapid_xy = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6 && (m.from.z < 0.0 || m.to.z < 0.0)).count();
                        let rapid_down = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z - 1e-6 && m.to.z < 0.0).count();
                        let rmax = path.moves.iter().map(|m| m.to.x.hypot(m.to.y)).fold(0.0, f64::max);
                        println!("PROBE {name} {lname} stay={stay}: {dt:.2}s moves={} notes={} low_rapid_xy={low_rapid_xy} rapid_down_in_stock={rapid_down} rmax={rmax:.3} first_note={:?}", path.moves.len(), path.notes.len(), path.notes.iter().find(|n| n.contains("keep-down")));
                    }
                    Err(e) => println!("PROBE {name} {lname} stay={stay}: {dt:.2}s ERR {}", e.to_string().chars().take(160).collect::<String>()),
                }
            }
        }
    }
}
