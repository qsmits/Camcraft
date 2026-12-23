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
        spindle_rpm: None,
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

/// Flow slice 53c-2: a punch held by ONE tab with skims - the cut the
/// generic posts take back and forth - stays refused on the Agie job by
/// name. On this control one tab is the job's own separation cut and the
/// stop before it is the job's event, not a word in the path; 53c does
/// not build that route.
#[test]
fn the_agie_job_refuses_a_punch_on_one_tab_with_skims() {
    let world = crate::world::new_world();
    let mut o = op(true, true);
    if let OpParams::WireContour(w) = &mut o.params {
        w.side = WireSide::Punch;
        w.tabs = Some(WireTabs { count: Some(1), width: Some(1.0), at: vec![[0.0, -6.0]], cutoff_condition: "AGIE_QN2".into() });
    }
    let err = checked(&world, &o, "W", Some("plate")).err().expect("refused");
    assert!(err.contains("Disable taper, four-axis, tabs, burnout and requested skims"), "{err}");
}

/// One tab without skims is refused on the Agie job by name too: the
/// control's own separation cut holds the punch there.
#[test]
fn the_agie_job_refuses_a_single_tab_without_skims() {
    let world = crate::world::new_world();
    let mut o = op(true, false);
    if let OpParams::WireContour(w) = &mut o.params {
        w.tabs = Some(WireTabs { count: Some(1), width: Some(1.0), at: vec![[0.0, -6.0]], cutoff_condition: "AGIE_QN2".into() });
    }
    let err = checked(&world, &o, "W", Some("plate")).err().expect("refused");
    assert!(err.contains("Disable taper, four-axis, tabs, burnout and requested skims"), "{err}");
}
