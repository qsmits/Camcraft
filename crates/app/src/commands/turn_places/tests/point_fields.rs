//! Part turn 3. Every point reachable from OpParams needs a turn law.
//! Provenance: CamCraft's parameter types and rigid quarter-turn tests.

use super::*;
use crate::operation::KindInfo;
use crate::plasma::ActionPoint;

mod schema;

#[test]
fn every_operation_point_is_carried_refused_or_explicitly_independent() {
    let schema = schema::Schema::read();
    assert_eq!(schema.variants().count(), KindInfo::ALL.len());
    for variant in schema.variants() {
        let kind = KindInfo::ALL.iter().find(|row| variant.ident == format!("{:?}", row.ty)).unwrap().ty;
        for path in schema.points(variant) {
            prove_turn(kind, &path);
        }
    }
}

fn refused(mut p: OpParams, name: &str) {
    let why = carry_points(&mut p, quarter()).expect_err("this place needs a new choice");
    assert!(why.contains(name), "{why} should name {name}");
}

fn prove_turn(kind: OpType, path: &str) {
    let mut p = seed_params(kind.ordinal());
    assert_eq!(p.kind(), kind);
    let at = through().xy;
    match (kind, path) {
        // Axis ratios, the limits along a single axis, and dimensions
        // all use point-shaped arrays. They don't locate a place.
        (
            OpType::RotaryFlow | OpType::RotaryGuided | OpType::RotaryContour | OpType::RotaryParallel | OpType::RotaryOffset,
            "stated_axis",
        )
        | (OpType::RotaryGuided, "axial_window")
        | (OpType::Probe, "size") => {}
        (OpType::SinkerBurn, "x" | "y" | "cavity_x" | "cavity_y" | "cavity_outline")
        | (OpType::SinkerSideBurn, "burn.x" | "burn.y" | "burn.cavity_x" | "burn.cavity_y" | "burn.cavity_outline") => {
            refused(p, "electrode")
        }
        (OpType::Probe, "target") => refused(p, "probe"),
        (_, "tilt.origin") => {
            *p.tilt_slot().unwrap() = Some(Tilt { basis_version: 1, a_deg: -90.0, b_deg: 0.0, origin: [3.0, 4.0, 5.0] });
            refused(p, "tilted plane");
        }
        (_, "links.approach.typed_hole.x" | "links.approach.typed_hole.y") => {
            p.links_mut().unwrap().approach.typed_hole = Some(TypedHole { x: 3.0, y: 4.0, diameter: 10.0, bottom_z: -8.0, exists: true });
            refused(p, "typed entry");
        }
        (_, "corner_relief.overrides.at") => {
            match &mut p {
                OpParams::Pocket { corner_relief, .. }
                | OpParams::Offset2D { corner_relief, .. }
                | OpParams::Adaptive2D { corner_relief, .. } => {
                    corner_relief.overrides.push(CornerReliefOverride { at, choice: CornerReliefChoice::Dogbone });
                }
                _ => panic!("{kind:?}: missing corner relief rule"),
            }
            refused(p, "corner relief");
        }
        (OpType::Trace, "edge.keep") => {
            let OpParams::Trace { edge, .. } = &mut p else { unreachable!() };
            *edge = Some(EdgeFollow { keep: Some([[1.0, 2.0], [3.0, 4.0]]), ..Default::default() });
            refused(p, "edge");
        }
        (OpType::WireContour, "tabs.at" | "four_axis.sync.upper" | "four_axis.sync.lower") => {
            let OpParams::WireContour(w) = &mut p else { unreachable!() };
            if path == "tabs.at" {
                w.tabs = Some(WireTabs { at: vec![[3.0, 4.0]], ..Default::default() });
                refused(p, "wire tabs");
            } else {
                let mut pair = WireSyncPair { upper: None, lower: None };
                if path.ends_with("upper") {
                    pair.upper = Some([3.0, 4.0]);
                } else {
                    pair.lower = Some([3.0, 4.0]);
                }
                w.four_axis = Some(WireFourAxis { sync: vec![pair], ..Default::default() });
                refused(p, "matching points");
            }
        }
        (
            OpType::WaterjetProfile | OpType::LaserProfile | OpType::PlasmaProfile,
            "tabs.at" | "tabs.suppress" | "tabs.overrides.near" | "rules.actions.at",
        ) => {
            sheet(p, path);
        }
        (
            _,
            "picks.start.xy" | "picks.exit.xy" | "picks.tabs.xy" | "picks.path.start.xy" | "picks.path.exit.xy" | "picks.path.tabs.xy",
        )
        | (OpType::SinkerSideBurn, "burn.picks.start.xy" | "burn.picks.exit.xy" | "burn.picks.tabs.xy") => {
            let picks = p.path_picks_mut().unwrap();
            picks.start = vec![PathPick::xy(at)];
            picks.exit = vec![PathPick::xy(at)];
            picks.tabs = vec![PathPick::xy(at)];
            if matches!(kind, OpType::SinkerBurn | OpType::SinkerSideBurn) {
                refused(p, "electrode");
                return;
            }
            carry_points(&mut p, quarter()).unwrap();
            let after = p.path_picks();
            if kind == OpType::WireContour {
                // A wire start belongs to the setup's threading hole.
                assert_eq!(after.start[0].xy, at);
            } else {
                check(after.start[0].xy, 6.0, 1.0);
            }
            check(after.exit[0].xy, 6.0, 1.0);
            check(after.tabs[0].xy, 6.0, 1.0);
        }
        (_, "holes.xy") => {
            *axial(&mut p) = vec![through()];
            assert!(Recognised(vec![through()], vec![]).carry(&mut p, quarter()));
            check(axial(&mut p)[0].xy, 6.0, 1.0);
        }
        (OpType::Drill, "cross.origin" | "cross.dir") => {
            let (mut p, h) = radial_drill();
            assert!(Recognised(vec![], vec![h]).carry(&mut p, quarter()));
            let OpParams::Drill { cross, .. } = p else { unreachable!() };
            check(Point2::new(cross[0].origin.x, cross[0].origin.y), 7.0, -1.0);
            check(Point2::new(cross[0].dir.x, cross[0].dir.y), 0.0, -1.0);
        }
        (OpType::Circular, "center") | (OpType::Slot | OpType::TrochoidalSlot | OpType::SlotUndercut, "a" | "b") => {
            *centre_or_end(&mut p, path) = at;
            carry_points(&mut p, quarter()).unwrap();
            check(*centre_or_end(&mut p, path), 6.0, 1.0);
        }
        _ => panic!("{kind:?}.{path}: a point has no turn policy"),
    }
}

fn axial(p: &mut OpParams) -> &mut Vec<Hole> {
    match p {
        OpParams::Drill { holes, .. } | OpParams::Thread { holes, .. } | OpParams::Bore { holes, .. } => holes,
        _ => panic!("missing hole list rule"),
    }
}

fn centre_or_end<'a>(p: &'a mut OpParams, path: &str) -> &'a mut Point2 {
    let (a, b) = match p {
        OpParams::Circular { center, .. } => return center,
        OpParams::Slot { a, b, .. } | OpParams::TrochoidalSlot { a, b, .. } => (a, b),
        OpParams::SlotUndercut(s) => (&mut s.a, &mut s.b),
        _ => unreachable!(),
    };
    if path == "a" { a } else { b }
}

fn sheet_fields(p: &mut OpParams) -> (&mut Option<JetTabsOp>, &mut Vec<ActionPoint>) {
    match p {
        OpParams::WaterjetProfile(o) => (&mut o.tabs, &mut o.rules.actions),
        OpParams::LaserProfile(o) => (&mut o.tabs, &mut o.rules.actions),
        OpParams::PlasmaProfile(o) => (&mut o.tabs, &mut o.rules.actions),
        _ => unreachable!(),
    }
}

fn sheet(mut p: OpParams, path: &str) {
    let plasma = p.kind() == OpType::PlasmaProfile;
    let (tabs, actions) = sheet_fields(&mut p);
    if path == "rules.actions.at" {
        for at in [through().xy, Point2::new(-3.0, -4.0)] {
            actions.push(ActionPoint { at, length: 5.0, feed: 0.5, thc_lock: plasma, signal: plasma.then(|| "MARK".into()) });
        }
        let mut expected = actions.clone();
        let why = carry_points(&mut p.clone(), turn([90.0, 0.0, 0.0])).unwrap_err();
        assert!(why.contains("action"), "{why}");
        carry_points(&mut p, quarter()).unwrap();
        let (_, after) = sheet_fields(&mut p);
        check(after[0].at, 6.0, 1.0);
        check(after[1].at, 14.0, -5.0);
        for (old, new) in expected.iter_mut().zip(after.iter()) {
            old.at = new.at;
        }
        assert_eq!(*after, expected);
    } else {
        let mut t = JetTabsOp::default();
        match path {
            "tabs.at" => t.at.push([3.0, 4.0]),
            "tabs.suppress" => t.suppress.push([3.0, 4.0]),
            "tabs.overrides.near" => t.overrides.push(TabOverrideOp { near: [3.0, 4.0], auto: None }),
            _ => unreachable!(),
        }
        *tabs = Some(t);
        refused(p, "tab positions");
    }
}
