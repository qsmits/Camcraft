//! Flow slice 12d pins: a new operation takes its numbers from its tool,
//! never the fixed 1200 / 300 / 3.0 / 5.0, and a tool change moves only
//! the numbers that still are the old tool's proposal. Provenance: our own
//! pins over `tool_seed`.

use super::*;
use crate::operation::{seed_for_tool, seed_params, KindInfo, OpType};
use crate::tools::catalog;
use camcraft_tools::cutting_rows::CuttingRow;

fn mill(d: f64, flute: f64, feed: f64) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool");
    Tool { diameter: d, flute_len: flute, feed, cutting: Vec::new(), ..base }
}

/// The numbers of `p` after `tool` took the place of `old`, in a document
/// that remembers no origin. `true` when anything moved.
fn follow_tool(p: &mut OpParams, old: &Tool, tool: &Tool, material: Option<WorkMaterial>) -> bool {
    let at = |t: &Tool| crate::cutting_law::At { tool: t.clone(), material, document: material, typed_rpm: None, suggested: None, raised: None };
    let next = crate::cutting_law::settle(p, Default::default(), Some(&at(old)), &at(tool)).params;
    let moved = next != *p;
    *p = next;
    moved
}

fn seeded(kind: OpType, tool: &Tool) -> OpParams {
    let mut p = seed_params(kind as usize);
    seed_from_tool(&mut p, tool, None);
    p
}

#[test]
fn a_pocket_clears_at_half_the_diameter_with_the_tools_feed() {
    let p = seeded(OpType::Pocket, &mill(10.0, 22.0, 3000.0));
    let OpParams::Pocket { feed, plunge_feed, stepover, stepdown, helix_radius, .. } = p else { panic!("pocket") };
    assert_eq!((feed, plunge_feed, stepover, stepdown, helix_radius), (3000.0, 750.0, 5.0, 5.0, 2.0));
}

#[test]
fn a_contour_cuts_half_a_diameter_deep_at_most_the_flute_with_an_arc_lead() {
    let OpParams::Contour { stepdown, lead, .. } = seeded(OpType::Contour, &mill(10.0, 22.0, 3000.0)) else { panic!("contour") };
    assert_eq!((stepdown, lead), (5.0, Lead::Arc { radius: 5.0 }));
    let OpParams::Contour { stepdown, .. } = seeded(OpType::Contour, &mill(10.0, 4.0, 3000.0)) else { panic!("contour") };
    assert_eq!(stepdown, 4.0);
}

#[test]
fn a_held_side_load_takes_one_diameter_and_full_width_kinds_half() {
    let t = mill(12.0, 30.0, 2400.0);
    let OpParams::Adaptive2D { stepdown, stepover, .. } = seeded(OpType::Adaptive2D, &t) else { panic!("adaptive") };
    assert_eq!((stepdown, stepover), (12.0, 2.4), "deep and narrow");
    let OpParams::Adaptive2D { stepdown, stepover, .. } = seeded(OpType::Adaptive2D, &mill(12.0, 8.0, 2400.0)) else { panic!("adaptive") };
    assert_eq!((stepdown, stepover), (8.0, 2.4), "at most the flute");
    let OpParams::TrochoidalSlot { stepdown, .. } = seeded(OpType::TrochoidalSlot, &t) else { panic!("trochoid") };
    assert_eq!(stepdown, 12.0);
    let OpParams::Slot { stepdown, .. } = seeded(OpType::Slot, &t) else { panic!("slot") };
    assert_eq!(stepdown, 6.0);
    let OpParams::Offset2D { stepdown, stepover, .. } = seeded(OpType::Offset2D, &t) else { panic!("offset") };
    assert_eq!((stepdown, stepover), (6.0, 6.0));
}

#[test]
fn a_twist_drill_pecks_one_diameter_and_a_tap_keeps_no_peck() {
    let drill = Tool { kind: ToolKind::Drill, ..mill(8.0, 40.0, 200.0) };
    let OpParams::Drill { peck, .. } = seeded(OpType::Drill, &drill) else { panic!("drill") };
    assert_eq!(peck, 8.0);
    let tap = Tool { kind: ToolKind::Tap, ..mill(8.0, 40.0, 200.0) };
    assert_eq!(seeded(OpType::Drill, &tap), seed_params(OpType::Drill as usize));
}

#[test]
fn face_is_not_seeded_here() {
    assert_eq!(seeded(OpType::Face, &mill(10.0, 22.0, 3000.0)), seed_params(OpType::Face as usize));
}

#[test]
fn a_tool_without_a_usable_diameter_moves_nothing() {
    for d in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        for kind in 0..KindInfo::ALL.len() {
            let mut p = seed_params(kind);
            seed_from_tool(&mut p, &mill(d, 22.0, 3000.0), None);
            assert_eq!(p, seed_params(kind), "kind {kind}, diameter {d}");
        }
    }
}

#[test]
fn a_row_that_names_the_material_gives_the_feed() {
    let mut t = mill(10.0, 22.0, 3000.0);
    let m = crate::tools::WorkMaterial::ALL.first().copied().expect("a material");
    t.cutting = vec![CuttingRow::plain(Some(m), 9000.0, 1800.0)];
    let mut p = seed_params(OpType::Pocket as usize);
    seed_from_tool(&mut p, &t, Some(m));
    assert_eq!(crate::cutting::feed_of(&p), Some(1800.0));
    let mut q = seed_params(OpType::Pocket as usize);
    seed_from_tool(&mut q, &t, None);
    assert_eq!(crate::cutting::feed_of(&q), Some(3000.0));
}

/// A row of the tool that states a step or a stepover wins over the share.
#[test]
fn a_row_wins_over_the_share_of_the_diameter() {
    let world = crate::world::new_world();
    let row = CuttingRow { stepdown: Some(3.0), stepover: Some(1.25), ..CuttingRow::plain(None, 9000.0, 1800.0) };
    let t = Tool { cutting: vec![row], ..mill(10.0, 22.0, 3000.0) };
    let mut c = seed_params(OpType::Contour as usize);
    seed_for_tool(&world, &mut c, &t);
    assert!(matches!(c, OpParams::Contour { stepdown, .. } if stepdown == 3.0), "{c:?}");
    let mut a = seed_params(OpType::Adaptive2D as usize);
    seed_for_tool(&world, &mut a, &t);
    assert!(matches!(a, OpParams::Adaptive2D { stepdown, stepover, .. } if (stepdown, stepover) == (3.0, 1.25)), "{a:?}");
}

#[test]
fn no_new_milling_operation_keeps_the_fixed_feed() {
    let world = crate::world::new_world();
    let tool = mill(10.0, 22.0, 3000.0);
    for kind in 0..KindInfo::ALL.len() {
        let mut p = seed_params(kind);
        if matches!(p, OpParams::Face { .. } | OpParams::Drill { .. } | OpParams::Thread { .. }) {
            continue;
        }
        if crate::cutting::feed_of(&p).is_none() {
            continue;
        }
        seed_for_tool(&world, &mut p, &tool);
        assert_eq!(crate::cutting::feed_of(&p), Some(3000.0), "kind {kind}");
    }
}

#[test]
fn a_tool_change_moves_the_proposed_numbers_and_keeps_the_typed_ones() {
    let (d10, d12) = (mill(10.0, 22.0, 3000.0), mill(12.0, 26.0, 2400.0));
    let mut p = seeded(OpType::Pocket, &d10);
    if let OpParams::Pocket { stepdown, .. } = &mut p {
        *stepdown = 4.0; // typed
    }
    assert!(follow_tool(&mut p, &d10, &d12, None));
    let OpParams::Pocket { feed, plunge_feed, stepover, stepdown, helix_radius, .. } = p else { panic!("pocket") };
    assert_eq!((feed, plunge_feed, stepover, stepdown, helix_radius), (2400.0, 600.0, 6.0, 4.0, 2.4));

    let mut c = seeded(OpType::Contour, &d10);
    assert!(follow_tool(&mut c, &d10, &d12, None));
    let OpParams::Contour { lead, stepdown, .. } = c else { panic!("contour") };
    assert_eq!((lead, stepdown), (Lead::Arc { radius: 6.0 }, 6.0));

    let mut a = seeded(OpType::Adaptive2D, &d10);
    assert!(follow_tool(&mut a, &d10, &d12, None));
    let OpParams::Adaptive2D { stepover, stepdown, .. } = a else { panic!("adaptive") };
    assert_eq!((stepover, stepdown), (2.4, 12.0));
    if let OpParams::Adaptive2D { stepover, .. } = &mut a {
        *stepover = 1.5; // typed
    }
    assert!(follow_tool(&mut a, &d12, &d10, None));
    let OpParams::Adaptive2D { stepover, stepdown, .. } = a else { panic!("adaptive") };
    assert_eq!((stepover, stepdown), (1.5, 10.0));
}

#[test]
fn a_tool_change_on_a_saved_operation_with_old_numbers_moves_nothing() {
    // The fixed seeds of every earlier file are no tool's proposal.
    let mut p = seed_params(OpType::Pocket as usize);
    let before = p.clone();
    assert!(!follow_tool(&mut p, &mill(8.0, 22.0, 3000.0), &mill(12.0, 26.0, 2400.0), None));
    assert_eq!(p, before);
}

/// A new 3D Finish Waterline generates with the tool it gets: a flat end mill
/// takes 5 % of its diameter, a ball-nose its cusp rule ("Auto"); a tool
/// change moves the proposed step and keeps a typed one.
#[test]
fn a_waterline_takes_its_step_from_a_flat_end_mill_and_keeps_auto_for_a_ball() {
    let step = |p: &OpParams| match p {
        OpParams::Finish3D { stepdown, .. } => *stepdown,
        _ => panic!("3D Finish"),
    };
    let flat = mill(10.0, 22.0, 3000.0);
    let ball = Tool { kind: ToolKind::BallNose, corner_r: 5.0, ..flat.clone() };
    // The whole seed chain: it gives the flat end mill the Waterline pattern.
    let made = |t: &Tool| {
        let mut p = seed_params(OpType::Finish3D as usize);
        seed_for_tool(&crate::world::new_world(), &mut p, t);
        p
    };
    let mut p = made(&flat);
    assert_eq!(step(&p), Some(0.5));
    assert!(follow_tool(&mut p, &flat, &ball, None));
    assert_eq!(step(&p), None, "a ball spaces its levels by the cusp height");
    assert!(follow_tool(&mut p, &ball, &mill(12.0, 26.0, 2400.0), None));
    assert_eq!(step(&p), Some(0.6));
    if let OpParams::Finish3D { stepdown, .. } = &mut p {
        *stepdown = Some(0.25); // typed
    }
    follow_tool(&mut p, &mill(12.0, 26.0, 2400.0), &flat, None);
    assert_eq!(step(&p), Some(0.25), "a typed step stays");
    assert_eq!(step(&made(&ball)), None);
}
