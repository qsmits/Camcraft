//! #897: spot to a stated mouth diameter - the depth is the point's cone,
//! a hole too shallow for it is refused, and a plain Spot keeps its 2 mm.

use super::tests::drill_tool;
use super::*;
use crate::cl::CycleKind;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::tools::{Tool, ToolKind};

fn hole(floor: f64) -> Hole {
    Hole { xy: Point2::new(10.0, 10.0), radius: 3.0, entry_z: 10.0, floor_z: floor, through: false, stepped: false }
}

fn spot_tool(angle: f64) -> Tool {
    Tool { kind: ToolKind::SpotDrill, tip_angle: angle, flute_len: 12.0, ..drill_tool(8.0) }
}

fn params<'a>(tool: &'a Tool, holes: &'a [Hole], cycle: CycleChoice) -> CycleParams<'a> {
    CycleParams {
        material_top: &[],
        through_clear: crate::drilling::THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
        clearance_z: 15.0,
        r_z: 10.0,
        hop_z: None,
        bottom_z: None,
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        tool,
        holes,
    }
}

#[test]
fn the_choice_stores_whole_micrometres_and_refuses_nonsense() {
    assert_eq!(CycleChoice::spot_to(6.35), Ok(CycleChoice::SpotTo { mouth_um: 6350 }));
    assert_eq!(CycleChoice::spot_to(6.35).ok().and_then(|c| c.spot_mouth()), Some(6.35));
    assert_eq!(CycleChoice::Spot.spot_mouth(), None);
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 0.0001, 501.0] {
        assert!(CycleChoice::spot_to(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_90_degree_spot_to_6_mm_cuts_3_mm_deep() {
    let tool = spot_tool(90.0);
    let hs = [hole(2.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::spot_to(6.0).unwrap())).unwrap();
    assert_eq!(t.cycles[0].kind, CycleKind::Spot);
    assert!((t.cycles[0].bottom_z - 7.0).abs() < 1e-9, "10 - 6 / 2 / tan(45) = 7: {}", t.cycles[0].bottom_z);
}

#[test]
fn the_depth_follows_the_point_angle() {
    let hs = [hole(2.0)];
    let deep = spot_tool(60.0);
    let t = drill(&params(&deep, &hs, CycleChoice::spot_to(4.0).unwrap())).unwrap();
    assert!((t.cycles[0].bottom_z - (10.0 - 2.0 * 3.0_f64.sqrt())).abs() < 1e-9, "{}", t.cycles[0].bottom_z);
    let flat = spot_tool(120.0);
    let t = drill(&params(&flat, &hs, CycleChoice::spot_to(4.0).unwrap())).unwrap();
    assert!((t.cycles[0].bottom_z - (10.0 - 2.0 / 3.0_f64.sqrt())).abs() < 1e-9, "{}", t.cycles[0].bottom_z);
}

#[test]
fn a_hole_too_shallow_for_the_mouth_is_refused_not_shortened() {
    let tool = spot_tool(90.0);
    let hs = [hole(8.0)];
    let e = drill(&params(&tool, &hs, CycleChoice::spot_to(6.0).unwrap())).unwrap_err();
    assert!(e.to_string().contains("to its floor"), "{e}");
}

#[test]
fn a_mouth_wider_than_the_tool_or_a_zero_mouth_is_refused() {
    let tool = spot_tool(90.0);
    let hs = [hole(2.0)];
    let e = drill(&params(&tool, &hs, CycleChoice::spot_to(9.0).unwrap())).unwrap_err();
    assert!(e.to_string().contains("wider"), "{e}");
    let e = drill(&params(&tool, &hs, CycleChoice::SpotTo { mouth_um: 0 })).unwrap_err();
    assert!(e.to_string().contains("no diameter"), "{e}");
}

/// A D8 center drill, pilot D2 x 3, 60 degree cone: it plunges 3 + 3 / tan(30) = 8.196 mm
/// before its full diameter enters the material.
fn centre() -> Tool {
    Tool { kind: ToolKind::CenterDrill, tip_angle: 60.0, tip_diameter: 2.0, width: 3.0, flute_len: 12.0, ..drill_tool(8.0) }
}

#[test]
fn a_center_drill_spots_inside_its_pilot_and_cone() {
    let (tool, hs) = (centre(), [hole(0.0)]);
    let t = drill(&params(&tool, &hs, CycleChoice::Spot)).unwrap();
    assert!((t.cycles[0].bottom_z - 8.0).abs() < 1e-9, "the plain spot keeps its 2 mm: {}", t.cycles[0].bottom_z);
    // Spot to D6: the pilot, then the cone from D2 out to D6.
    let t = drill(&params(&tool, &hs, CycleChoice::spot_to(6.0).unwrap())).unwrap();
    let want = 10.0 - (3.0 + 2.0 / 30.0_f64.to_radians().tan());
    assert!((t.cycles[0].bottom_z - want).abs() < 1e-9, "{} vs {want}", t.cycles[0].bottom_z);
    assert!(t.cycles[0].kind == CycleKind::Spot);
}

#[test]
fn a_center_drill_deeper_than_its_cone_step_is_refused_by_name() {
    let (tool, hs) = (centre(), [hole(0.0)]);
    let cone = 3.0 + 3.0 / 30.0_f64.to_radians().tan();
    let mut p = params(&tool, &hs, CycleChoice::Spot);
    p.bottom_z = Some(10.0 - cone + 1e-3);
    assert!(drill(&p).is_ok(), "just inside the cone step");
    // Past the cone step by a hair, by a little, and to the hole's floor: the pilot is no depth gauge.
    for bottom in [10.0 - cone - 1e-3, 10.0 - cone - 0.5, 10.0 - 9.5, 0.0] {
        p.bottom_z = Some(bottom);
        let e = drill(&p).unwrap_err();
        assert!(e.to_string().contains("spots no deeper than its cone step"), "to {bottom}: {e}");
    }
}

#[test]
fn a_center_drill_only_spots_it_is_refused_every_cycle_to_the_floor() {
    let (tool, hs) = (centre(), [hole(0.0)]);
    for cycle in [CycleChoice::Auto, CycleChoice::Drill, CycleChoice::Peck, CycleChoice::Deep, CycleChoice::Bore, CycleChoice::Ream] {
        let e = drill(&params(&tool, &hs, cycle)).unwrap_err();
        assert!(e.to_string().contains("a center drill only spots"), "{cycle:?}: {e}");
    }
}

#[test]
fn a_center_drill_with_no_pilot_or_no_cone_never_spots() {
    let hs = [hole(0.0)];
    for t in [
        Tool { width: 0.0, ..centre() },
        Tool { tip_diameter: 0.0, ..centre() },
        Tool { tip_diameter: 8.0, ..centre() },
        Tool { tip_angle: 0.0, ..centre() },
        Tool { tip_angle: 180.0, ..centre() },
        Tool { tip_angle: f64::NAN, ..centre() },
        Tool { width: 12.0, ..centre() },
    ] {
        for c in [CycleChoice::Spot, CycleChoice::spot_to(4.0).unwrap()] {
            assert!(drill(&params(&t, &hs, c)).is_err(), "{t:?} {c:?}");
        }
    }
}

#[test]
fn a_plain_spot_keeps_its_two_millimetres_and_a_stated_bottom_beside_a_mouth_is_refused() {
    let tool = spot_tool(90.0);
    let hs = [hole(2.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::Spot)).unwrap();
    assert!((t.cycles[0].bottom_z - 8.0).abs() < 1e-9);
    let mut p = params(&tool, &hs, CycleChoice::spot_to(6.0).unwrap());
    p.bottom_z = Some(5.0);
    let e = drill(&p).unwrap_err();
    assert!(e.to_string().contains("remove the stated bottom"), "{e}");
}

#[test]
fn a_spot_drill_only_spots_it_is_refused_a_drill_cycle_to_the_floor() {
    // A 4 mm flute and a 20 mm deep hole: Auto would drill it to the floor with a rigid point.
    let tool = Tool { flute_len: 4.0, ..spot_tool(90.0) };
    let deep = [Hole { floor_z: -10.0, ..hole(0.0) }];
    for cycle in [CycleChoice::Auto, CycleChoice::Drill, CycleChoice::Peck, CycleChoice::Deep, CycleChoice::Bore] {
        let e = drill(&params(&tool, &deep, cycle)).unwrap_err();
        assert!(e.to_string().contains("a spot drill only spots"), "{cycle:?}: {e}");
    }
    // The spot cycles are its cuts.
    assert!(drill(&params(&tool, &deep, CycleChoice::Spot)).is_ok());
    assert!(drill(&params(&tool, &deep, CycleChoice::spot_to(3.0).unwrap())).is_ok());
    // A twist drill keeps every cycle.
    let twist = drill_tool(4.0);
    assert!(drill(&params(&twist, &deep, CycleChoice::Auto)).is_ok());
}

fn radial_hole() -> CrossHole {
    CrossHole { origin: Point3::new(15.0, 0.0, 10.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 2.0, entry_d: 0.0, floor_d: -10.0, through: false }
}

fn xparams<'a>(tool: &'a Tool, holes: &'a [CrossHole], cycle: CycleChoice) -> CrossParams<'a> {
    CrossParams {
        clearance_d: 2.0,
        r_d: 1.0,
        hop_d: None,
        bottom_d: None,
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 500.0,
        plunge_feed: 100.0,
        stock_r: 15.0,
        stock_z_max: None,
        tool,
        holes,
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
    }
}

#[test]
fn a_radial_hole_refuses_a_spot_to_a_diameter_and_a_spot_drill_off_the_spot_cycle() {
    let tool = spot_tool(90.0);
    let hs = [radial_hole()];
    let e = cross_drill(&xparams(&tool, &hs, CycleChoice::spot_to(3.0).unwrap())).unwrap_err();
    assert!(e.to_string().contains("spotting to a diameter"), "{e}");
    let e = cross_drill(&xparams(&tool, &hs, CycleChoice::Auto)).unwrap_err();
    assert!(e.to_string().contains("a spot drill only spots"), "{e}");
    assert!(cross_drill(&xparams(&tool, &hs, CycleChoice::Spot)).is_ok());
}

#[test]
fn a_spot_to_adds_no_drill_point_to_a_through_exit_run() {
    let drill_t = drill_tool(6.0);
    let run = |c| through_tip_run(&drill_t, c, 1.0, BreakThroughFrom::FullDiameter).expect("run");
    assert!(run(CycleChoice::Drill) > 1.0, "a drill's exit run adds its point");
    for c in [CycleChoice::Spot, CycleChoice::spot_to(3.0).unwrap(), CycleChoice::Tap, CycleChoice::Ream] {
        assert_eq!(run(c), 1.0, "{c:?} adds no point");
    }
}

#[test]
fn spot_to_with_a_flat_bottom_at_180_is_refused_by_name() {
    let hs = [hole(2.0)];
    for angle in [180.0, 180.0 - 1e-10] {
        let flat = Tool { tip_angle: angle, flute_len: 12.0, ..drill_tool(8.0) };
        let e = drill(&params(&flat, &hs, CycleChoice::spot_to(4.0).unwrap())).unwrap_err();
        assert!(e.to_string().contains("flat-bottom"), "drill at {angle}: {e}");
        let e = drill(&params(&spot_tool(angle), &hs, CycleChoice::spot_to(4.0).unwrap())).unwrap_err();
        assert!(e.to_string().contains("flat-bottom"), "spot drill at {angle}: {e}");
    }
}
