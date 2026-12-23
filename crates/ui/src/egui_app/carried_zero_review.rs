//! A saved zero stays where it was placed. Provenance: raw-stock review, 1–4 and 8.

use super::*;
use super::super::issues_card::{draw_row, rows::{Fix, Level}, setup_refusals};
use camcraft_app::{commands::EditOperationParams, project};
use super::super::op_page::groups::Check;
use crate::interact::{self, Mods};

fn review(s: &State) -> Option<String> {
    let mut rows = Vec::new();
    setup_refusals::collect(s, &mut rows);
    let mut zeros = rows.iter().filter(|r| r.fix == Fix::SetWorkZero("Setup2".into()));
    let row = zeros.next()?;
    assert_eq!(row.level, Level::Review);
    assert!(!row.say.stops);
    assert!(zeros.next().is_none());
    Some(format!("{} {}", row.cause, row.subtitle()))
}

fn reopened(text: &str) -> State {
    let mut s = State::new();
    project::open(&s.world, text).unwrap();
    s.doc_version += 1;
    s
}

#[test]
fn an_old_raw_corner_is_for_review_but_a_typed_point_is_not() {
    let mut s = block(false, true);
    let args = json!({"origin":[0., 0., 20.]});
    assert_eq!(mcp_zero(&mut s, args)["isError"], false);
    assert!(review(&s).is_none());
    let saved = project::save_text(&s.world).unwrap();
    assert!(review(&reopened(&saved)).is_none());
    let mut old: Value = serde_json::from_str(&saved).unwrap();
    let removed = old["entities"].as_array_mut().unwrap().iter_mut()
        .any(|entity| entity.as_object_mut().unwrap().remove("zero_source").is_some());
    assert!(removed);
    let old = reopened(&old.to_string());
    let why = review(&old).expect("a former corner");
    assert!(why.contains("5.000") && why.contains("2.000") && why.contains("Setup1"), "{why}");
    check_post(&old, [0., 0., 20.], "L X+25 Y+25 Z-10 R0 F120");
    let mut h = Harness::builder().with_size(egui::vec2(900., 400.)).build_ui_state(|ui, st: &mut State| {
        let mut rows = Vec::new();
        setup_refusals::collect(st, &mut rows);
        let row = rows.iter().find(|r| r.fix == Fix::SetWorkZero("Setup2".into())).unwrap();
        draw_row(ui, st, row, &mut None);
    }, old);
    h.run();
    assert!(h.query_by_label("Set work zero").is_some());
    assert!(h.query_by_label(Fix::KeepModelOrigin("Setup2".into()).label()).is_none());
}

fn change_top(s: &mut State, generate: bool) {
    let (w, h) = (&s.world, &mut s.history);
    h.execute(w, ActivateSetup::new(w, Some("Setup1")).unwrap());
    h.execute(w, EditOperationParams::new(w, "Top", face(19.)).unwrap());
    if generate {
        h.execute(w, GenerateOperation::new(w, "Top").unwrap());
        h.execute(w, GenerateOperation::new(w, "Sides").unwrap());
    }
    h.execute(w, ActivateSetup::new(w, SECOND).unwrap());
    s.doc_version += 1;
}

#[test]
fn a_new_top_calls_for_review_without_moving_a_saved_stock_zero() {
    let mut s = block(false, true);
    assert_eq!(mcp_zero(&mut s, corner())["isError"], false);
    assert!(review(&s).is_none());
    let mut s = reopened(&project::save_text(&s.world).unwrap());
    assert!(review(&s).is_none());
    change_top(&mut s, true);
    let why = review(&s).expect("the stock changed");
    assert!(why.contains("1.000") && why.contains("Setup1"), "{why}");
    check_top(&s, false);
    assert_eq!(mcp_zero(&mut s, json!({"origin":[5., 5., 18.]}))["isError"], false);
    assert!(review(&s).is_none());
    assert!(s.history.undo(&s.world));
    assert_eq!(review(&s), Some(why));
    assert!(s.history.redo(&s.world));
    assert!(review(&s).is_none());
}

/// The group "Work zero" has no tick while the row asks to check the zero.
#[test]
fn a_zero_that_asks_for_review_has_no_tick_on_the_page() {
    let mut s = block(false, true);
    // An offset of its own: a shared one takes the tick away too.
    let own = camcraft_app::commands::SetSetupWorkOffset::new(&s.world, "Setup2", Some(1)).unwrap();
    s.history.execute(&s.world, own);
    assert_eq!(mcp_zero(&mut s, corner())["isError"], false);
    let tick = |s: &State| super::super::setup_home::checklist::work_zero(s, SECOND).0;
    assert_eq!((review(&s), tick(&s)), (None, Check::Set));
    change_top(&mut s, true);
    assert!(review(&s).is_some());
    assert_eq!(tick(&s), Check::Issue);
}

#[test]
fn stale_stock_has_no_grid_or_box_points_but_accepts_typed_coordinates() {
    let mut s = block(false, true);
    change_top(&mut s, false);
    assert!(interact::anchor_points(&s).is_empty());
    assert!(held_stock::reference(&s.world, SECOND).is_err());
    let why = place_setup_origin(&s.world, "Setup2", &OriginAt::StockBox(BoxPoint::Corner)).unwrap_err();
    assert!(why.to_string().contains("Setup1"), "{why}");
    let failed = mcp_zero(&mut s, corner());
    assert_eq!(failed["isError"], true, "{failed}");
    assert!(failed.to_string().contains("Setup1"), "{failed}");
    assert_eq!(mcp_zero(&mut s, json!({"origin":[1., 2., 3.]}))["isError"], false);
    let mut h = super::super::wcs_page_tests::page(s);
    assert!(h.query_by_label("SW").is_none());
    assert!(h.query_by_label_contains("Setup1").is_some());
    assert_eq!(posting::wcs_context(&h.state().world, SECOND).1, [1., 2., 3.]);
    h.state_mut().wcs_ui.anchor_source = 1;
    h.run_steps(2);
    h.get_by_label("SW").click();
    h.run();
    check_top(h.state(), false);
    assert!(review(h.state()).is_none());
}

#[test]
fn a_marker_click_uses_the_machined_corner() {
    for flip in [false, true] {
        let mut s = block(flip, true);
        s.viewport_rect = ([0., 0.], [600., 600.]);
        s.cam = crate::viewport::Camera { target: [50., 30., 10.], yaw: 0.3, pitch: 0.9, dist: 180., ..Default::default() };
        s.wcs_ui.pick_anchor = true;
        let expected = [5., 5., if flip { 20. } else { 18. }];
        let uv = interact::project_uv(&s.cam.mvp(1.), expected).unwrap();
        let px = [uv[0] * 600., uv[1] * 600.];
        assert_eq!(interact::anchor_hit(&s, px, 1.).unwrap().0, 6);
        interact::pick_at(&mut s, px, Mods::default());
        s.drain_actions();
        check_top(&s, flip);
    }
}

#[test]
fn reading_the_page_keeps_the_document_and_history() {
    let s = block(false, true);
    let before = project::save_text(&s.world).unwrap();
    let ids = s.history.done_entry_ids();
    let mut h = super::super::wcs_page_tests::page(s);
    h.run_steps(3);
    assert_eq!(ids, h.state().history.done_entry_ids());
    assert_eq!(before, project::save_text(&h.state().world).unwrap());
}

#[test]
fn a_contour_with_rounded_corners_leaves_no_steel_at_the_box_corner() {
    use camcraft_app::geometry::{Mesh, Triangle, cylinder};
    // Spread four quarter circles of radius 5 apart to make a 90 x 50 plate.
    let spread = |p: Point3| {
        let side = |x: f64| if x.abs() < 1e-8 { 0. } else { x.signum() };
        Point3::new(50. + p.x + 40. * side(p.x), 30. + p.y + 20. * side(p.y), p.z)
    };
    let ring = cylinder(10., 18., 64);
    let plate = Mesh::from_facets(ring.facets.iter().map(|t| Triangle::new(spread(t.a), spread(t.b), spread(t.c))).collect());
    let mut h = super::super::wcs_page_tests::page(machined(plate, false, true));
    let stock = held_stock::reference(&h.state().world, SECOND).unwrap().unwrap();
    assert!(!stock.touches([5., 5., 18.]));
    assert!(stock.touches([50., 30., 18.]));
    h.get_by_label("SW").click();
    h.run();
    let footer = super::super::wcs_footer::origin_text(h.state());
    let sheet = setup_sheet::render(&h.state().world, SECOND).unwrap();
    for words in [footer, sheet] {
        assert!(words.contains("no steel") && words.contains("Setup1"), "{words}");
        assert!(!words.contains("top of stock, front-left corner"), "{words}");
    }
    assert!(h.query_by_label_contains("no steel").is_some());
}

#[test]
fn a_part_point_stays_a_part_point_when_the_stock_changes() {
    let mut s = block(false, true);
    s.wcs_ui.anchor_source = 1;
    let mut h = super::super::wcs_page_tests::page(s);
    h.get_by_label("SW").click();
    h.run();
    check_top(h.state(), false);
    change_top(h.state_mut(), true);
    assert!(review(h.state()).is_none());
    check_top(h.state(), false);
}

#[test]
fn an_uncut_carry_needs_no_local_copy_of_the_block() {
    let mut s = State::new();
    let (w, h) = (&s.world, &mut s.history);
    let at = Location { pos: Point3::new(50., 30., 0.), ..Default::default() };
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 100., dy: 60., dz: 20. }, at).unwrap());
    h.execute(w, CreateSetup::new(w, Some("Setup1"), None).unwrap());
    h.execute(w, CreateSetup::new(w, SECOND, None).unwrap());
    h.execute(w, SetSetupStockSource::new(w, "Setup2", StockSource::FromPrevious).unwrap());
    assert!(camcraft_app::setup::stock_entity(w, SECOND).is_none());
    let (cmd, loc) = SetWcsOrigin::placed(w, "Setup2", &OriginAt::StockBox(BoxPoint::Centre)).unwrap();
    assert_eq!(loc.pos, Point3::new(50., 30., 10.));
    h.execute(w, cmd);
    assert_eq!(posting::wcs_context(w, SECOND).1, [50., 30., 10.]);
    assert_eq!(mcp_zero(&mut s, corner())["isError"], false);
    check_post(&s, [0., 0., 20.], "L X+25 Y+25 Z-10 R0 F120");
}

#[test]
fn the_square_contour_keeps_steel_at_its_corners() {
    for flip in [false, true] {
        let s = block(flip, true);
        let stock = held_stock::reference(&s.world, SECOND).unwrap().unwrap();
        let bottom = if flip { 2. } else { 0. };
        assert!(stock.touches([5., 5., 18. + bottom]));
        assert!(stock.touches([5., 5., bottom]));
        assert!(!stock.touches([0., 0., 20.]));
    }
}
