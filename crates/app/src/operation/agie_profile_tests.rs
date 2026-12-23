//! The Agie native job keeps refusing tabs with skims (flow slice 53b):
//! on an Agie the control runs the trims itself, so a die cut that the
//! generic posts now take with tabs and skims is still refused here by
//! name, before any geometry is read.
//! Provenance: our own test.

use super::checked;
use crate::operation::{Height, OpParams, SrcRef, WireContourOp, WireSide, WireSkim, WireTabs};

fn op(tabs: bool, skims: bool) -> crate::schema::Operation {
    let wire = WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(0.0),
        condition: "AGIE_QN2".into(),
        side: WireSide::Die,
        picks: crate::path_picks::PathPicks::default(),
        tabs: tabs.then(|| WireTabs { count: Some(2), width: Some(1.0), at: vec![[0.0, 6.0], [0.0, -6.0]], cutoff_condition: "AGIE_QN2".into() }),
        capture: true,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: crate::operation::DEFAULT_CLEARANCE,
        skims: if skims { vec![WireSkim { condition: "AGIE_QN2".into(), reverse: false }] } else { Vec::new() },
        sharp_corners: false,
    };
    crate::schema::Operation {
        tool: "wire".into(),
        src: SrcRef::Entity("plate".into()),
        params: OpParams::WireContour(wire),
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None, origins: Default::default(),
    }
}

#[test]
fn the_agie_job_still_refuses_tabs_with_skims_by_name() {
    let world = crate::world::new_world();
    for (tabs, skims) in [(true, true), (true, false), (false, true)] {
        let err = checked(&world, &op(tabs, skims), "W", Some("plate")).err().expect("refused");
        assert!(err.contains("Disable taper, four-axis, tabs, burnout and requested skims; the controller selects trim passes"), "{tabs} {skims}: {err}");
    }
}
