//! #3183: the start hole pick of a wire EDM setup, by clicks in the view. A
//! click on a hole's edge states the hole's centre, a click on a flat face the
//! clicked point, each one undo step; a second click there is refused; what
//! lights is what the click takes; Esc ends the pick.
//! Gate map: covers ui::start_hole_pick, ui::setup_wire_edit, ui::feature_click, ui::egui_app::wire_setup_rows.
//! Provenance: our own tests over a synthetic wire machine and a public test
//! part; no vendor material.

use camcraft_app::operation::{self, SrcRef};
use camcraft_app::{setup, setup_start_holes as store};

use super::*;
use crate::interact;
use crate::start_hole_pick::{self, PICK, STOP};

type H = Harness<'static, ShellUi>;

/// The camera looks down on `at`; the click lands where it draws.
fn click_at(h: &mut H, at: [f64; 3]) {
    let st = &mut h.state_mut().state;
    st.cam = crate::viewport::Camera::frame(at, 80.0).toward([0.02, -0.05, 1.0]);
    let ([x0, y0], [x1, y1]) = st.viewport_rect;
    let uv = interact::project_uv(&st.cam.mvp(f64::from((x1 - x0) / (y1 - y0).max(1.0))), at).expect("in view");
    let p = [x0 + uv[0] * (x1 - x0), y0 + uv[1] * (y1 - y0)];
    let lit = start_hole_pick::hover(st, p);
    interact::pick_at(st, p, interact::Mods::default());
    if let Some(lit) = lit {
        let taken = st.hover.as_ref().expect("the click lights what it takes");
        assert_eq!((&lit.entity, &lit.feature), (&taken.entity, &taken.feature));
    }
    st.drain_actions();
    h.run_steps(3);
}

fn stored(h: &H) -> Vec<[f64; 2]> {
    let w = &h.state().state.world;
    store::of(w, &setup::active(w).unwrap_or_default()).into_iter().map(|s| s.at).collect()
}

#[test]
fn a_click_states_the_centre_of_a_hole_or_a_point_of_a_face() {
    let _g = snapshot_guard();
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 900.0)).with_pixels_per_point(1.0).build_ui_state(frame, ShellUi::blank());
    h.run_steps(3);
    let machine = camcraft_app::machine::parse_mch(include_str!("../../../../app/tests/edm/wire-iso-fixture.mch")).expect("the fixture");
    let part = super::guide_projects::workspace_root().join("testdata/models/Milling-test.step");
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::ImportFile(part));
    st.settle();
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    st.pending.push_back(CommandKind::EditMachineApply { path: "wire-test.mch".into(), machine: Box::new(machine) });
    st.drain_actions();
    crate::actions::target(st, UiTarget::Stock);
    h.run_steps(5);
    let w = &h.state().state.world;
    let ctx = setup::active(w);
    let holes = operation::holes_of(w, ctx.as_deref(), &SrcRef::Entity("Milling-test".into())).expect("the part reads");
    let hole = *holes.iter().find(|h| h.is_usable()).expect("the part has a bore");
    let b = camcraft_app::stock_fit::part_bounds(w, ctx.as_deref()).expect("bounds");
    h.get_by_label(PICK).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(PICK).click();
    h.run_steps(5);
    assert!(start_hole_pick::collecting(&h.state().state), "the button arms the view: {}", h.state().state.status);
    let steps = h.state().state.history.done_len();
    let rim = [hole.xy.x + hole.radius, hole.xy.y, hole.entry_z];
    click_at(&mut h, rim);
    let got = stored(&h);
    assert_eq!(got.len(), 1, "one start hole: {}", h.state().state.status);
    assert!((got[0][0] - hole.xy.x).hypot(got[0][1] - hole.xy.y) < 1e-6, "the centre, not the click: {got:?}");
    click_at(&mut h, rim);
    assert_eq!(stored(&h).len(), 1);
    assert!(h.state().state.status.contains("start hole 1 is already there"), "{}", h.state().state.status);
    let flat = [b.min.x + 0.15 * (b.max.x - b.min.x), b.min.y + 0.15 * (b.max.y - b.min.y), b.max.z];
    click_at(&mut h, flat);
    let got = stored(&h);
    assert_eq!(got.len(), 2, "a flat face gives a point: {}", h.state().state.status);
    assert!((got[1][0] - flat[0]).hypot(got[1][1] - flat[1]) < 0.5, "the clicked point: {got:?}");
    assert_eq!(h.state().state.history.done_len(), steps + 2, "one undo step for each");
    assert!(h.query_by_label("2 \u{b7} set by hand").is_some());
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert_eq!(stored(&h).len(), 1);
    assert!(h.query_by_label(STOP).is_some(), "the pick stays for the next hole");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().state.stock_ui.hole_pick, "Esc ends it");
}
