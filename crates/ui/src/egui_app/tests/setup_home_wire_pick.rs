//! Flow slice 51c: Pick on the Start holes row of a wire setup. A click on
//! a hole's edge stores the hole's centre, a click on a flat face the
//! clicked point, each one undo step; the row counts them once with the
//! operations' own Start picks; Esc ends picking.
//! Gate map: covers ui::start_hole_pick, ui::setup_wire_edit,
//! ui::egui_app::setup_home (wire, wire_rows), ui::pick_collectors.
//! Provenance: our own tests over a built-in wire machine and a public test
//! part; no vendor material.

use camcraft_app::model;
use camcraft_app::operation::{self, OpParams, SrcRef};
use camcraft_app::setup_start_holes as store;

use super::setup_home_wire::{H, add_wire_contour, ctx, has, home_again, wire_home};
use super::setup_home_wire_acts::{around, import};
use super::*;
use crate::start_hole_pick;

/// A view click: the camera looks down on `at`; the click lands where it
/// draws.
fn click_at(h: &mut H, at: [f64; 3]) {
    let st = &mut h.state_mut().state;
    st.cam = crate::viewport::Camera::frame([at[0], at[1], at[2]], 80.0).toward([0.02, -0.05, 1.0]);
    let ([x0, y0], [x1, y1]) = st.viewport_rect;
    let aspect = f64::from((x1 - x0) / (y1 - y0).max(1.0));
    let uv = crate::interact::project_uv(&st.cam.mvp(aspect), at).expect("in view");
    let p = [x0 + uv[0] * (x1 - x0), y0 + uv[1] * (y1 - y0)];
    crate::interact::pick_at(st, p, crate::interact::Mods::default());
    st.drain_actions();
    h.run_steps(3);
}

fn stored(h: &H) -> Vec<[f64; 2]> {
    store::of(&h.state().state.world, &ctx(h).unwrap_or_default()).into_iter().map(|s| s.at).collect()
}

/// Pick on the Start holes row: a click on a hole's edge stores its centre,
/// a click on a flat face stores the point, each one undo step; the row
/// counts them with the operations' Start picks once; Esc ends picking.
#[test]
fn pick_stores_a_hole_centre_and_a_flat_point_and_esc_ends() {
    let mut h = wire_home(Vec2::new(1366.0, 900.0));
    import(&mut h, "testdata/models/Milling-test.step");
    around(&mut h);
    let w = &h.state().state.world;
    let holes = operation::holes_of(w, ctx(&h).as_deref(), &SrcRef::Entity("Milling-test".into())).expect("the part reads");
    let hole = *holes.iter().find(|h| h.is_usable()).expect("the part has a bore");
    let b = camcraft_app::stock_fit::part_bounds(w, ctx(&h).as_deref()).expect("bounds");
    h.get_by_label("Pick start holes").click();
    h.run_steps(2);
    assert!(start_hole_pick::collecting(&h.state().state), "Pick arms the view");
    click_at(&mut h, [hole.xy.x + hole.radius, hole.xy.y, hole.entry_z]);
    let got = stored(&h);
    assert_eq!(got.len(), 1, "one start hole: {}", *h.state().state.status);
    assert!((got[0][0] - hole.xy.x).abs() < 1e-6 && (got[0][1] - hole.xy.y).abs() < 1e-6, "the hole's centre, not the click: {got:?}");
    // A flat face: the top, away from the bore and the edges.
    // Flow slice 52h: with room for the hole and the kerf to each finished wall.
    let part = camcraft_app::start_hole_room::shape(&h.state().state.world, ctx(&h).as_deref(), "Milling-test").expect("the walls read");
    let share = |s: f64| [b.min.x + s * (b.max.x - b.min.x), b.min.y + s * (b.max.y - b.min.y), b.max.z];
    let flat = [0.15, 0.14, 0.16, 0.13, 0.17, 0.12, 0.18].map(share).into_iter().find(|p| part.room([p[0], p[1]]) >= 1.5).expect("a clear place");
    click_at(&mut h, flat);
    let got = stored(&h);
    assert_eq!(got.len(), 2, "a flat face gives a point: {}", *h.state().state.status);
    assert!((got[1][0] - flat[0]).abs() < 0.5 && (got[1][1] - flat[1]).abs() < 0.5, "the clicked point: {got:?}");
    let after_picks = h.state().state.history.done_len();
    // A Wire Contour threading in the first hole is not a third hole.
    let op = add_wire_contour(&mut h);
    let st = &mut h.state_mut().state;
    let mut p = match model::find_by_name(&st.world, &op).and_then(|e| model::operation_of(&st.world, &e)).map(|o| o.params) {
        Some(OpParams::WireContour(p)) => p,
        other => panic!("a wire operation: {other:?}"),
    };
    p.picks.start = vec![camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(hole.xy.x, hole.xy.y))];
    st.pending.push_back(CommandKind::EditOperationParams { name: op, params: OpParams::WireContour(p) });
    st.drain_actions();
    h.run_steps(3);
    assert_eq!(crate::egui_app::setup_home::wire::start_holes(&h.state().state, ctx(&h).as_deref()), 2, "no double count");
    // On the joined line the row is slice 50's: the stored holes and their source.
    let words = "2 \u{b7} set by hand";
    assert!(has(&h, words), "the row reads {words}");
    // Undo takes the last pick back.
    let st = &mut h.state_mut().state;
    // Undo back to the second pick (the contour's own steps first), then
    // that pick: one step.
    while st.history.done_len() > after_picks {
        assert!(st.history.undo(&st.world));
    }
    assert!(st.history.undo(&st.world));
    h.run_steps(3);
    assert_eq!(stored(&h).len(), 1, "one undo step for each pick");
    // Esc ends picking.
    home_again(&mut h);
    if !h.state().state.stock_ui.hole_pick {
        h.get_by_label("Pick start holes").click();
        h.run_steps(2);
    }
    assert!(h.state().state.stock_ui.hole_pick);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().state.stock_ui.hole_pick && !start_hole_pick::collecting(&h.state().state), "Esc ends picking");
}

