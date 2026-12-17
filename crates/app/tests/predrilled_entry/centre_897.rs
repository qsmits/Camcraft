//! #897: what a later operation may count on after a center drill. A center drill's body is wider than
//! its pilot, so the pilot and the cone are all that it surely cut: a later rapid or plunge must see the
//! stock around the pilot as standing. A spot drill is credited its point cone, as before.
//!
//! Gate map: covers app::rest (ahead), app::operation (drill_top R plane law, predrilled_entry).
//! A module of the `predrilled_entry` binary: it shares that file's block, tools and pocket.
//! Provenance: our own fixtures and cone trigonometry; no vendor material consulted.

use super::*;
use camcraft_app::tools::ToolKind;

/// A 6 mm hole tool named `name`: a center drill (pilot 1 x 3, 60 degrees) or a 90 degree spot drill.
fn add_spotter(world: &World, h: &mut History, name: &str, kind: ToolKind) {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
    t.kind = kind;
    if kind == ToolKind::CenterDrill {
        (t.tip_angle, t.tip_diameter, t.width, t.flute_len) = (60.0, 1.0, 3.0, 14.0);
    } else {
        (t.tip_angle, t.flute_len) = (90.0, 12.0);
    }
    h.execute(world, AddTool::new(world, name, t).expect("tool"));
}

/// One spot at the pocket's centre down to `bottom`, in a 6.2 mm hole of the block.
fn spot(bottom: f64) -> OpParams {
    let mut p = drill(6.0, 3.1);
    if let OpParams::Drill { cycle, bottom_z, .. } = &mut p {
        *cycle = CycleChoice::Spot;
        *bottom_z = Some(Height::fixed(bottom));
    }
    p
}

/// A D4 drill at the centre whose R plane (Top of Part) stands at `r_plane`.
fn drill_at(r_plane: f64) -> OpParams {
    let mut p = drill(10.0, 2.0);
    if let OpParams::Drill { top_z, .. } = &mut p {
        *top_z = Height::fixed(r_plane);
    }
    p
}

/// Spot with `kind` to `bottom`, then a D4 drill with R plane `r_plane`: the generate refusal, if any.
fn drill_after_spot(kind: ToolKind, bottom: f64, r_plane: f64) -> Result<(), String> {
    let (world, mut h) = world();
    add_spotter(&world, &mut h, "SP", kind);
    create(&world, &mut h, "S1", "SP", spot(bottom));
    generate(&world, &mut h, "S1");
    create(&world, &mut h, "D2", "DR-0400", drill_at(r_plane));
    GenerateOperation::new(&world, "D2").map(|g| h.execute(&world, g)).map_err(|e| e.to_string())
}

/// Spot with `kind` to `bottom`, then the pocket with pre-drilled entry: its path.
fn pocket_after_spot(kind: ToolKind, bottom: f64) -> Toolpath {
    let (world, mut h) = world();
    add_spotter(&world, &mut h, "SP", kind);
    create(&world, &mut h, "S1", "SP", spot(bottom));
    generate(&world, &mut h, "S1");
    create(&world, &mut h, "P1", "EM-0400-2FL", pocket(true));
    generate(&world, &mut h, "P1")
}

#[test]
fn case_a_a_drill_after_a_center_drill_gets_no_rapid_below_the_standing_stock() {
    // Spot to Z13 with a D6 body: the pilot and cone cut little of the stock around the axis, which stands
    // to Z20 out at the D4 drill's edge. A rapid to R15 would drive into it.
    for r in [15.0, 19.5] {
        let why = drill_after_spot(ToolKind::CenterDrill, 13.0, r).expect_err("the rapid crosses standing stock");
        assert!(why.contains("cross uncut stock"), "R {r}: {why}");
    }
}

#[test]
fn case_a_control_a_spot_drill_and_a_countersink_are_credited_their_cone() {
    // A 90 degree spot to Z17 leaves the stock under the D4 disk standing to Z19 at most (17 + 2).
    for kind in [ToolKind::SpotDrill, ToolKind::Countersink] {
        assert_eq!(drill_after_spot(kind, 17.0, 19.5), Ok(()), "{kind:?}");
        assert!(drill_after_spot(kind, 17.0, 18.0).is_err(), "{kind:?}: the cone stands to Z19 at the disk's edge");
    }
}

#[test]
fn case_b_the_pre_drilled_entry_after_a_center_drill_keeps_its_helix() {
    let t = pocket_after_spot(ToolKind::CenterDrill, 13.0);
    assert!(centre_plunges(&t).is_empty(), "plunged down a hole that no operation proved: {:?}", t.notes);
    assert!(helix_moves(&t) > 0, "{:?}", t.notes);
    assert!(noted(&t, "the asked entry stands"), "{:?}", t.notes);
}

#[test]
fn case_b_control_a_spot_drill_and_a_countersink_leave_the_entry_as_asked_too() {
    for kind in [ToolKind::SpotDrill, ToolKind::Countersink] {
        let t = pocket_after_spot(kind, 17.0);
        assert!(centre_plunges(&t).is_empty(), "{kind:?}: {:?}", t.notes);
        assert!(helix_moves(&t) > 0, "{kind:?}: {:?}", t.notes);
    }
}
