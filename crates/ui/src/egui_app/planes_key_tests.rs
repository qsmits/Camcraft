//! Flow slice 52c: the Planes key of a wire cut lists the upper guide when
//! the machine states it, the part's top and its bottom, in the work
//! offset's Z, under "PLANES · G54".
//! Gate map: covers ui::egui_app::heights_key (planes_key).
//! Provenance: our own tests over the synthetic wire fixture; no vendor
//! material.

use crate::egui_app::wire_page::tests::wire_page;
use crate::state::CommandKind;

use super::super::{frame_name, rows, title_of};
use super::{PART_BOTTOM, PART_TOP, UPPER_GUIDE};

const FIXTURE: &str = include_str!("../../../app/tests/edm/wire-iso-fixture.mch");

#[test]
fn planes_key_lists_upper_guide_part_top_part_bottom_in_g54() {
    let mut h = wire_page();
    // The work offset on the stock top: the page's rows claim G54.
    h.state_mut().pending.push_back(CommandKind::SetWcs { pos: [0.0, 0.0, 20.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    h.state_mut().drain_actions();
    h.run_steps(3);
    let st = h.state();
    let got = rows(st);
    let names: Vec<&str> = got.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, [UPPER_GUIDE, PART_TOP, PART_BOTTOM], "{got:?}");
    assert!(got.iter().all(|r| r.value.starts_with("Z ")), "every value is a Z: {got:?}");
    // The fixture states the upper guide at machine Z 25 over the work offset.
    assert_eq!(got.first().map(|r| r.value.as_str()), Some("Z +25.000 mm"), "{got:?}");
    let frame = frame_name(st);
    assert_eq!(frame.as_deref(), Some("G54"));
    assert_eq!(title_of(st, frame.as_deref()), "PLANES \u{b7} G54");
}

#[test]
fn planes_key_has_no_upper_guide_when_the_machine_states_none() {
    let mut h = wire_page();
    let mut machine = camcraft_app::machine::parse_mch(FIXTURE).expect("fixture");
    if let Some(edm) = machine.edm.as_mut() {
        edm.upper_guide_z = None;
        edm.lower_guide_z = None;
    }
    h.state_mut().pending.push_back(CommandKind::EditMachineApply { path: "wire-test.mch".into(), machine: Box::new(machine) });
    h.state_mut().drain_actions();
    h.run_steps(3);
    let got = rows(h.state());
    let names: Vec<&str> = got.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, [PART_TOP, PART_BOTTOM], "{got:?}");
}
