//! The table of the operation page for the kinds after the 2D Adaptive
//! (flow slices 17 and 18): one control for each field of the draft.
//! Gate map: covers ui::egui_app::op_page (table, summary).
//! Provenance: our own tests; no vendor material.

use camcraft_app::operation::{OpParams, OpType, seed_params};

use super::super::{ChangedField, GroupId, page_of};
use super::each_field_has_a_control;

/// The group and the label of the control of `path` on the page of `kind`.
fn at(kind: OpType, path: &str) -> Option<(GroupId, &'static str)> {
    page_of(kind).and_then(|p| p.control(ChangedField::Param(path))).map(|(g, c)| (g.id, c.label))
}

/// Flow slice 17: the fields of a 3D Finish, with no rest pattern.
#[test]
fn each_field_of_a_finish3d_has_a_control() {
    let OpParams::Finish3D {
        pattern: _,
        direction_angle: _,
        stepover: _,
        tolerance: _,
        chord_tolerance: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        ramp: _,
        min_step: _,
        ramp_angle: _,
        entry_ramp: _,
        steep_stepover: _,
        pencil_reference: _,
        fill_openings: _,
        gap_link: _,
        waterlines: _,
        stepdown: _,
        pass_start: _,
        holder_tilt: _,
        picks: _,
        boundary_pass: _,
        boundary_feed: _,
    } = seed_params(OpType::Finish3D.ordinal())
    else {
        panic!("the seed of a 3D Finish is a 3D Finish");
    };
    let names = [
        "pattern", "direction_angle", "stepover", "tolerance", "chord_tolerance", "clearance_z", "retract_z", "top_z", "bottom_z", "feed",
        "plunge_feed", "climb", "ramp", "min_step", "ramp_angle", "entry_ramp", "steep_stepover", "pencil_reference", "fill_openings",
        "gap_link", "waterlines", "stepdown", "pass_start", "holder_tilt", "picks", "boundary_pass", "boundary_feed",
    ];
    each_field_has_a_control(OpType::Finish3D, "finish3d", &names);
    let k = OpType::Finish3D;
    assert_eq!(at(k, "tolerance"), Some((GroupId::Passes, "Cusp height")), "the cusp height is a pass value");
    assert_eq!(at(k, "chord_tolerance"), Some((GroupId::Accuracy, "Tolerance")), "the chord fit is the page's Tolerance");
    assert_eq!(at(k, "pattern"), Some((GroupId::Passes, "Pattern")));
    assert_eq!(at(k, "picks.start"), Some((GroupId::Geometry, "Start")), "no Entry and exit group: the start sits on Geometry");
    let page = page_of(k).expect("the 3D Finish page");
    assert!(page.group(super::super::SEC_LEADS).is_none());
}
