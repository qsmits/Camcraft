//! Tests of [`super::RoundBar`] (#9335). Provenance: our own synthetic bars.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::geo2d::{Loop, Region};
use crate::geometry::{cube, cylinder, quat_from_axis_angle, quat_mul, transform_point};
use crate::stock_sim::Dexel;
use crate::verify::{Mode, ToolGeom, VerifyContext, acquit_traverses_by_solids, verify};

/// The mesh of a bar 120 mm long that leaves the origin of its axis at (5, -3, 40),
/// turned by `spin` about its axis, laid by `lean` degrees from upright, and then
/// turned by `yaw` about Z.
fn mesh(r: f64, spin: f64, lean: f64, yaw: f64) -> Vec<Triangle> {
    let turn = |axis: u8, deg: f64| quat_from_axis_angle(axis.into(), deg.to_radians());
    let rot = quat_mul(turn(2, yaw), quat_mul(turn(1, lean), turn(2, spin)));
    let p = |q: Point3| transform_point(q, Point3::new(5.0, -3.0, 40.0), rot);
    cylinder(2.0 * r, 120.0, 32).facets.iter().map(|t| Triangle::new(p(t.a), p(t.b), p(t.c))).collect()
}

fn tool(r: f64) -> ToolGeom {
    ToolGeom { radius: r, nose_radius: 0.0, flute_len: 400.0, shank_radius: r, shank_len: 30.0, holder_radius: r, holder_len: 30.0 }
}

#[test]
fn a_bar_is_found_in_each_place_and_another_mesh_is_none() {
    for (spin, lean, yaw) in [(0.0, 90.0, 0.0), (5.625, 90.0, 33.0), (2.0, 30.0, 200.0), (0.0, 0.0, 0.0)] {
        let bar = RoundBar::of(&mesh(50.0, spin, lean, yaw)).expect("a bar");
        assert!((bar.radius - 50.0).abs() < 1e-9 && (bar.length - 120.0).abs() < 1e-9, "{bar:?}");
        assert_eq!(bar.is_upright(), lean == 0.0);
    }
    assert_eq!(RoundBar::of(&cube(Point3::ZERO, Point3::new(9.0, 9.0, 9.0)).facets), None, "a box");
    assert_eq!(RoundBar::of(&cylinder(20.0, 30.0, 8).facets), None, "a prism of 8 sides");
    assert_eq!(RoundBar::of(&[]), None);
    let mut dented = mesh(50.0, 0.0, 90.0, 0.0);
    dented[0].a.x += 0.5;
    assert_eq!(RoundBar::of(&dented), None, "a point off the round");
}

/// The height over a point, by a search down a vertical line for the metal.
#[test]
fn the_top_over_a_point_is_that_of_the_round() {
    for (lean, yaw) in [(90.0, 0.0), (90.0, 33.0), (60.0, 120.0), (30.0, 250.0)] {
        let bar = RoundBar::of(&mesh(50.0, 3.0, lean, yaw)).expect("a bar");
        let holds = |p: Point3| {
            let t = (p - bar.start).dot(bar.axis);
            let off = p - along(bar.start, bar.axis, t);
            (0.0..=bar.length).contains(&t) && off.dot(off) < bar.radius * bar.radius
        };
        let mut seen = 0;
        for k in 0..256 {
            let q = Point2::new(5.0 + f64::from(k % 16) * 21.3 - 160.0, -3.0 + f64::from(k / 16) * 21.9 - 165.0);
            let found = (0..12_500).map(|i| bar.top() + 1.0 - f64::from(i) * 0.02).find(|z| holds(Point3::new(q.x, q.y, *z)));
            match (found, bar.top_at(q)) {
                (Some(z), Some(top)) => assert!((top - z).abs() <= 0.021, "lean {lean}, yaw {yaw}, {q:?}: {top}, not {z}"),
                (None, None) => {}
                (None, Some(_)) | (Some(_), None) => panic!("lean {lean}, yaw {yaw}, {q:?}: {found:?}"),
            }
            seen += usize::from(found.is_some());
        }
        assert!(seen > 20, "lean {lean}, yaw {yaw}: {seen} points in the bar");
    }
}

/// A rapid along, across and down beside the bar, at each yaw, 0.02 mm in it and
/// just clear, with a narrow and a wide cutter. The outline that the law reads is
/// empty here, so the bar alone holds the tool.
#[test]
fn a_contact_is_found_at_each_yaw() {
    let empty = Region::default();
    for (r, yaw) in [3.0, 25.0].into_iter().flat_map(|r| (0..16).map(move |k| (r, f64::from(k) * 22.5 + 1.3))) {
        let bar = RoundBar::of(&mesh(50.0, 5.625, 90.0, yaw)).expect("a bar");
        let tool = tool(r);
        let cx = VerifyContext { region: &empty, stock: Some(&empty), tool: &tool, stock_top_z: 89.0, clearance_z: 120.0, gouge_tol: 0.01, z_tol: 1e-6, round_bar: Some(bar), ..VerifyContext::default() };
        let (s, c) = yaw.to_radians().sin_cos();
        // `t` along the bar, `w` across it.
        let at = |t: f64, w: f64, z: f64| Point3::new(5.0 + c * t - s * w, -3.0 + s * t + c * w, z);
        let held = |from: Point3, to: Point3| {
            let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, from, to, None)], ..Toolpath::default() };
            verify(&path, &cx).contains(&Warning::RapidInStock { at: 0 })
        };
        for side in [-1.0, 1.0] {
            for (deep, stands) in [(0.02, true), (-0.001, false)] {
                let what = format!("cutter {r}, yaw {yaw}, side {side}, {deep} mm in it");
                let w = side * (50.0 + r - deep);
                assert_eq!(held(at(-60.0, w, 35.0), at(170.0, w, 35.0)), stands, "along: {what}");
                assert_eq!(held(at(60.0, w, 100.0), at(60.0, w, 35.0)), stands, "down: {what}");
                // At 30 mm over the axis the round is 40 mm wide.
                let high = side * (40.0 + r - deep);
                assert_eq!(held(at(-60.0, high, 70.0), at(170.0, high, 70.0)), stands, "along, high: {what}");
                let up = 90.0 - deep;
                assert_eq!(held(at(60.0, -side * 80.0, up), at(60.0, side * 80.0, up)), stands, "across the top: {what}");
            }
        }
    }
}

/// The cuts before a rapid open the bar for it as they open each stock.
#[test]
fn a_rapid_in_its_own_channel_is_clear() {
    let empty = Region::default();
    let bar = RoundBar::of(&mesh(50.0, 0.0, 90.0, 0.0)).expect("a bar");
    let tool = tool(3.0);
    let cx = VerifyContext { region: &empty, stock: Some(&empty), tool: &tool, stock_top_z: 90.0, clearance_z: 120.0, gouge_tol: 0.01, z_tol: 1e-6, round_bar: Some(bar), ..VerifyContext::default() };
    let (a, b) = (Point3::new(-10.0, 49.9, 35.0), Point3::new(140.0, 49.9, 35.0));
    let rapid = Move::new(MoveKind::Rapid, b, a, None);
    let run = |moves: Vec<Move>| verify(&Toolpath { moves, ..Toolpath::default() }, &cx).iter().any(|w| matches!(w, Warning::RapidInStock { .. }));
    assert!(run(vec![rapid]), "in the bar");
    assert!(!run(vec![Move::new(MoveKind::Feed, a, b, Some(500.0)), rapid]), "in its own channel");
}

/// The solid is closed, holds the bar, and is not far out of it.
#[test]
fn the_solid_holds_the_bar() {
    for (lean, yaw) in [(90.0, 0.0), (90.0, 33.0), (40.0, 100.0)] {
        let bar = RoundBar::of(&mesh(150.0, 0.0, lean, yaw)).expect("a bar");
        let solid = bar.solid();
        for t in &solid {
            for (p, q) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
                let mid = Point3::new((p.x + q.x) * 0.5, (p.y + q.y) * 0.5, (p.z + q.z) * 0.5);
                let off = |p: Point3| {
                    let d = p - along(bar.start, bar.axis, (p - bar.start).dot(bar.axis));
                    d.dot(d).sqrt()
                };
                if off(p) > 1.0 && off(q) > 1.0 {
                    assert!((150.0 - 1e-6..150.004).contains(&off(mid)), "lean {lean}: {}", off(mid));
                }
            }
        }
        // The re-read takes a closed shell only: over the bar it clears, in it it holds.
        let tool = tool(3.0);
        let over = Point3::new(bar.start.x + 60.0 * bar.axis.x, bar.start.y + 60.0 * bar.axis.y, 0.0);
        let held = |z: f64| {
            let to = Point3::new(over.x - bar.axis.y * 20.0, over.y + bar.axis.x * 20.0, z);
            let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, Point3::new(over.x, over.y, z), to, None)], ..Toolpath::default() };
            let mut warns = vec![Warning::RapidInStock { at: 0 }];
            acquit_traverses_by_solids(&path, Mode::Boundary, &[&solid], &tool, (0.0, 1e-6, 0.0), &mut warns);
            !warns.is_empty()
        };
        assert!(held(bar.start.z), "lean {lean}: in the bar");
        assert!(!held(bar.top() + 0.01), "lean {lean}: over the bar");
    }
}

/// A dive re-read on the grid of the cuts ahead: held where they left the bar
/// uncut, under the axis and over it, and clear in a wide channel or a bore.
#[test]
fn the_cuts_ahead_clear_a_dive_only_where_they_cut() {
    // The grid has its axis at Z0, along +X from X0.
    let bar = RoundBar { start: Point3::ZERO, axis: Point3::new(1.0, 0.0, 0.0), length: 120.0, radius: 50.0 };
    let held = |y: f64, z: f64, cut: Option<(f64, f64)>| {
        let mut grid = Dexel::laid_cylinder(100.0, 120.0, true, 0.4).expect("grid");
        if let Some((half, r)) = cut {
            grid.cut_chord(Point3::new(60.0 - half, y, -60.0), Point3::new(60.0 + half, y, -60.0), r);
        }
        let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, Point3::new(60.0, y, 80.0), Point3::new(60.0, y, z), None)], ..Toolpath::default() };
        let mut warns = vec![Warning::RapidInStock { at: 0 }];
        bar.acquit_by_prior(&path, &Columns::of_grid(&grid), 3.0, 1e-6, &mut warns);
        !warns.is_empty()
    };
    for side in [-1.0, 1.0] {
        for (z, half) in [(-5.0, 50.0), (0.0, 50.0), (30.0, 40.0), (48.0, 14.0)] {
            for deep in [0.02, 0.1, 0.3] {
                let y = side * (half + 3.0 - deep);
                assert!(held(y, z, None), "Z{z}, {deep} mm in it, uncut");
                assert!(!held(y, z, Some((20.0, 4.2))), "Z{z}, {deep} mm in it, in a wide channel");
            }
        }
        assert!(!held(side * 20.0, 10.0, Some((0.0, 3.0))), "down a bore of the tool's radius");
    }
    // A wide channel that is open at the end of the bar clears a dive there too.
    let mut grid = Dexel::laid_cylinder(100.0, 120.0, true, 0.4).expect("grid");
    grid.cut_chord(Point3::new(-20.0, 20.0, -60.0), Point3::new(20.0, 20.0, -60.0), 4.2);
    for x in [-2.75, 0.2] {
        let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, Point3::new(x, 20.0, 80.0), Point3::new(x, 20.0, 10.0), None)], ..Toolpath::default() };
        let mut warns = vec![Warning::RapidInStock { at: 0 }];
        bar.acquit_by_prior(&path, &Columns::of_grid(&grid), 3.0, 1e-6, &mut warns);
        assert!(warns.is_empty(), "X{x}, in a wide channel at the end");
    }
}

/// No dive into an uncut bar is cleared, at each place along it: past an end face,
/// on it, one cell in from it, and in the middle. The metal under the tool is the
/// exact round at the point of the disc that is nearest to the axis. The second
/// length ends in a part of a cell.
#[test]
fn an_uncut_bar_clears_no_dive_at_its_ends() {
    no_dive_is_cleared_in_an_uncut_bar(120.0);
    no_dive_is_cleared_in_an_uncut_bar(120.15);
}

fn no_dive_is_cleared_in_an_uncut_bar(length: f64) {
    let bar = RoundBar { start: Point3::ZERO, axis: Point3::new(1.0, 0.0, 0.0), length, radius: 50.0 };
    let grid = Dexel::laid_cylinder(100.0, length, true, 0.4).expect("grid");
    let prior = Columns::of_grid(&grid);
    let r = 3.0;
    let mut seen = 0;
    for past in [2.95, 2.75, 2.5, 2.0, 1.0, 0.1, 0.0, -0.1, -0.5, -0.6, -3.0, -60.0] {
        // How far the disc goes to the side where it meets the end face.
        let reach = if past > 0.0 { f64::sqrt(r * r - past * past) } else { r };
        for (x, k) in [-past, length + past].into_iter().flat_map(|x| (-52..=52).map(move |k| (x, k))) {
            let y = f64::from(k);
            let near = (y.abs() - reach).max(0.0);
            if near >= 50.0 {
                continue;
            }
            let top = f64::sqrt(2500.0 - near * near);
            for deep in [0.05, 0.2, 0.42, 1.0, 2.1, 5.0] {
                let z = top - deep;
                let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, Point3::new(x, y, 80.0), Point3::new(x, y, z), None)], ..Toolpath::default() };
                let mut warns = vec![Warning::RapidInStock { at: 0 }];
                bar.acquit_by_prior(&path, &prior, r, 1e-6, &mut warns);
                assert!(!warns.is_empty(), "{length} mm long: cleared at X{x} Y{y} Z{z}, {deep} mm in it");
                seen += 1;
            }
        }
    }
    assert!(seen > 10_000, "{seen} dives");
}

/// A round loop is not what the law needs: with the outline of the bar in the
/// context, the verdict over and beside it is that of the bar too.
#[test]
fn the_outline_and_the_bar_agree() {
    let rect = Region::new(vec![Loop::new([(5.0, -52.7), (125.0, -52.7), (125.0, 46.7), (5.0, 46.7)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop")]).expect("region");
    let bar = RoundBar::of(&mesh(50.0, 0.0, 90.0, 0.0)).expect("a bar");
    let tool = tool(3.0);
    let held = |y: f64, round_bar: Option<RoundBar>| {
        let cx = VerifyContext { region: &rect, stock: Some(&rect), analytic_stock: true, tool: &tool, stock_top_z: 90.0, clearance_z: 120.0, gouge_tol: 0.01, z_tol: 1e-6, round_bar, ..VerifyContext::default() };
        let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, Point3::new(-10.0, y, 35.0), Point3::new(140.0, y, 35.0), None)], ..Toolpath::default() };
        verify(&path, &cx).contains(&Warning::RapidInStock { at: 0 })
    };
    assert!(!held(49.9, None), "the outline alone does not reach the tool");
    assert!(held(49.9, Some(bar)), "0.1 mm in the bar");
    assert!(!held(50.05, Some(bar)), "0.05 mm beside it");
}

/// #9400: the rims are on the true round, and a bar in another frame is the bar
/// of the mesh in that frame.
#[test]
fn the_rims_reach_the_true_top_in_each_frame() {
    for (spin, lean, yaw) in [(0.0, 90.0, 0.0), (5.625, 90.0, 30.0), (5.625, 0.0, 0.0), (3.0, 40.0, 70.0)] {
        let facets = mesh(150.0, spin, lean, yaw);
        let bar = RoundBar::of(&facets).expect("a bar");
        let high = bar.rims().iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
        assert!((bar.top() - high).abs() < 5e-4 && high <= bar.top() + 1e-9, "{high} of {}", bar.top());
        // A quarter turn about X, then a shift.
        let to = |p: Point3| Point3::new(p.x + 1.0, 2.0 - p.z, p.y + 3.0);
        let turned: Vec<Triangle> = facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect();
        let want = RoundBar::of(&turned).expect("a bar").top();
        assert!((bar.moved(to).top() - want).abs() < 1e-6, "{} of {want}", bar.moved(to).top());
    }
}

/// #9404: the box holds each point of the two rims, and is no larger.
#[test]
fn the_box_is_the_one_of_the_true_round() {
    for (spin, lean, yaw) in [(0.0, 90.0, 0.0), (5.625, 90.0, 0.0), (5.625, 90.0, 30.0), (5.625, 0.0, 0.0), (3.0, 40.0, 70.0)] {
        let bar = RoundBar::of(&mesh(150.0, spin, lean, yaw)).expect("a bar");
        let (b, rims) = (bar.bounds(), bar.rims());
        let ends = |of: fn(&Point3) -> f64| rims.iter().map(of).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        for ((lo, hi), min, max) in [(ends(|p| p.x), b.min.x, b.max.x), (ends(|p| p.y), b.min.y, b.max.y), (ends(|p| p.z), b.min.z, b.max.z)] {
            assert!(min <= lo + 1e-9 && lo - min < 5e-4 && max >= hi - 1e-9 && max - hi < 5e-4, "{spin} {lean} {yaw}: {min}..{max} of {lo}..{hi}");
        }
        assert!((b.max.z - bar.top()).abs() < 1e-9, "{spin} {lean} {yaw}: {} of {}", b.max.z, bar.top());
    }
}
