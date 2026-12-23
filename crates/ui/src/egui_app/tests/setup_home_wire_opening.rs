//! Flow slice 52h: a start hole in a modeled opening, by click and typed. A
//! click in the empty opening, on its wall or on its edge gives one start
//! hole in it; a click that hits no opening and no flat face says what to
//! click; a hole without room is refused with both diameters; the row takes a
//! typed X and Y as one undo step, under the same law.
//! Gate map: covers ui::start_hole_pick, ui::setup_wire_edit,
//! ui::egui_app::setup_home (wire_rows).
//! Provenance: our own tests over a built-in wire machine and our own part.

use camcraft_app::commands::ImportModel;
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::setup_start_holes as store;

use super::setup_home_wire::{H, ctx, has, home_again, wire_home};
use super::setup_home_wire_acts::around;
use super::*;
use crate::egui_app::grammar_test_util::type_into;
use crate::egui_app::setup_home::wire_rows::{ADD_HOLE, HOLE_X, HOLE_Y};

const TOP: f64 = 12.0;

/// A plate of 100 x 80 x 12 with an L opening: two arms 10 wide, 30 long.
fn plate() -> Mesh {
    let ring = |pts: &[(f64, f64)]| Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
    let ell = [(0.0, 0.0), (30.0, 0.0), (30.0, 10.0), (10.0, 10.0), (10.0, 30.0), (0.0, 30.0)];
    let area = Region::new(vec![ring(&[(-50.0, -40.0), (50.0, -40.0), (50.0, 40.0), (-50.0, 40.0)]), ring(&ell)]).expect("plate");
    let at = |p: Point2, z: f64| Point3::new(p.x, p.y, z);
    let mut f = Vec::new();
    for [a, b, c] in area.triangles().expect("faces") {
        f.push(Triangle::new(at(a, TOP), at(b, TOP), at(c, TOP)));
        f.push(Triangle::new(at(a, 0.0), at(c, 0.0), at(b, 0.0)));
    }
    for l in area.loops() {
        let p = l.points();
        for (i, a) in p.iter().enumerate() {
            let b = p[(i + 1) % p.len()];
            f.push(Triangle::new(at(*a, 0.0), at(b, 0.0), at(b, TOP)));
            f.push(Triangle::new(at(*a, 0.0), at(b, TOP), at(*a, TOP)));
        }
    }
    Mesh::from_facets(f)
}

/// The wire Setup home with the plate and its stock.
fn home() -> H {
    let mut h = wire_home(Vec2::new(1366.0, 1100.0));
    h.state_mut().state.execute_edit(ImportModel::from_mesh("die", plate()));
    h.run_steps(3);
    home_again(&mut h);
    around(&mut h);
    h
}

fn pick(h: &mut H) {
    h.get_by_label("Pick start holes").click();
    h.run_steps(2);
    assert!(crate::start_hole_pick::collecting(&h.state().state));
}

/// A view click at `at`, seen from the direction `from`.
fn click(h: &mut H, at: [f64; 3], from: [f64; 3]) {
    let st = &mut h.state_mut().state;
    st.cam = crate::viewport::Camera::frame(at, 120.0).toward(from);
    let ([x0, y0], [x1, y1]) = st.viewport_rect;
    let aspect = f64::from((x1 - x0) / (y1 - y0).max(1.0));
    let uv = crate::interact::project_uv(&st.cam.mvp(aspect), at).expect("in view");
    crate::interact::pick_at(st, [x0 + uv[0] * (x1 - x0), y0 + uv[1] * (y1 - y0)], crate::interact::Mods::default());
    st.drain_actions();
    h.run_steps(3);
}

const ABOVE: [f64; 3] = [0.02, -0.05, 1.0];

fn stored(h: &H) -> Vec<[f64; 2]> {
    store::of(&h.state().state.world, &ctx(h).unwrap_or_default()).into_iter().map(|s| s.at).collect()
}

fn undo(h: &mut H) {
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    st.doc_version += 1;
    h.run_steps(2);
}

#[test]
fn a_click_in_the_opening_on_its_wall_or_its_edge_gives_the_hole() {
    let mut h = home();
    pick(&mut h);
    // The circle in the corner of the L: r = 10 * sqrt(2) / (1 + sqrt(2)).
    let r = 10.0 * 2f64.sqrt() / (1.0 + 2f64.sqrt());
    for (what, at, from) in [
        ("the empty opening", [25.0, 5.0, TOP], ABOVE),
        ("its wall", [5.0, 30.0, 6.0], [0.0, -1.0, 1.0]),
        ("its edge", [20.0, 0.0, TOP], ABOVE),
    ] {
        click(&mut h, at, from);
        let got = stored(&h);
        assert_eq!(got.len(), 1, "{what}: {}", *h.state().state.status);
        assert!((got[0][0] - r).abs() < 0.1 && (got[0][1] - r).abs() < 0.1, "{what}: the most room, not the click: {got:?}");
        assert!(h.state().state.status.contains("from the wall of the opening"), "{what}: {}", *h.state().state.status);
        let marks = |h: &H| crate::start_hole_pick::marks(&h.state().state, 1.0).len();
        assert_eq!(marks(&h), 4, "{what}: one diamond in the view");
        undo(&mut h);
        assert!(stored(&h).is_empty(), "{what}: one undo step");
        assert_eq!(marks(&h), 0, "{what}: its mark goes with it");
    }
    // The flat face away from the opening keeps its point.
    click(&mut h, [-30.0, -20.0, TOP], ABOVE);
    let got = stored(&h);
    assert!(got.len() == 1 && (got[0][0] + 30.0).abs() < 0.5 && (got[0][1] + 20.0).abs() < 0.5, "{got:?} {}", *h.state().state.status);
}

#[test]
fn a_click_on_no_opening_and_a_hole_without_room_are_refused_by_name() {
    let mut h = home();
    pick(&mut h);
    click(&mut h, [0.0, -40.0, 6.0], [0.0, -1.0, 0.2]);
    let said = h.state().state.status.to_string();
    assert!(stored(&h).is_empty() && said.starts_with("no start hole") && said.contains("click in an opening through the part"), "{said}");
    h.state_mut().state.stock_ui.hole_d = 14.0;
    click(&mut h, [25.0, 5.0, TOP], ABOVE);
    let said = h.state().state.status.to_string();
    assert!(stored(&h).is_empty() && said.contains("\u{d8} 14.000 mm does not fit") && said.contains("there is room for \u{d8} 11."), "{said}");
}

#[test]
fn a_typed_place_is_one_undo_step_under_the_same_law() {
    let mut h = home();
    let steps = h.state().state.history.done_len();
    type_into(&mut h, HOLE_X, "5");
    // Enter goes on to Y, with its value selected.
    h.query_all_by(|n| n.is_focused()).next().expect("Y has the focus").type_text("22");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let xy = h.state().state.stock_ui.hole_xy;
    assert_eq!(xy, [5.0, 22.0], "{HOLE_Y} follows {HOLE_X}");
    assert_eq!(h.state().state.history.done_len(), steps, "typing stores nothing");
    h.get_by_label(ADD_HOLE).click();
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(2);
    assert_eq!(stored(&h), [[5.0, 22.0]], "{}", *h.state().state.status);
    assert_eq!(h.state().state.history.done_len(), steps + 1, "one step");
    assert!(has(&h, "1 \u{b7} set by hand"), "the row counts it");
    undo(&mut h);
    assert!(stored(&h).is_empty());
    // 0.4 from the finished wall: refused, nothing stored.
    type_into(&mut h, HOLE_X, "0.4");
    h.get_by_label(ADD_HOLE).click();
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(2);
    assert!(stored(&h).is_empty());
    assert!(h.query_all_by_label_contains("too near the finished wall").next().is_some(), "the page says why: {}", *h.state().state.status);
}
