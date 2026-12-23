//! Flow v1 design 2.4 (a page never scrolls at the default sizes) on the
//! Setup page: at 1366x768 with Stock and Workholding opened, a vise and
//! parallels placed, the vise row's controls stand inside the visible page
//! (the group opened first folds when both do not fit).
//! Provenance: our own page law; no vendor material.

use egui::accesskit::Role;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{AccessoryPlacement, CreateSetup, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::*;
use crate::setup_groups::HomeGroup;
use crate::state::{FixtureLibDialog, SetupPage};

type H = Harness<'static, ShellUi>;

/// The owner's job: a 64 x 53.72 x 29 stock in a 125 mm vise on 5 mm of
/// parallels, the Setup page open with Stock, then Workholding.
fn setup_page() -> H {
    setup_page_of(53.72)
}

/// The same with a stock `dy` deep between the jaws.
fn setup_page_of(dy: f64) -> H {
    held_page(dy, true)
}

/// The same, on parallels or on the floor of the vise.
fn held_page(dy: f64, raised: bool) -> H {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    st.history.execute(&st.world, CreateSetup::new(&st.world, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(-32.0, -26.86, -7.0), ..Default::default() };
    let stock = SetStock::new(&st.world, StockShape::Box { dx: 64.0, dy, dz: 29.0 }, at).expect("stock");
    st.history.execute(&st.world, stock);
    st.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    st.drain_actions();
    let Some(FixtureLibDialog::Vise(d)) = &st.fixture_lib else { panic!("the vise dialog") };
    let place = super::super::fixture_vise_dialog::place_command(d);
    st.pending.push_back(place);
    st.drain_actions();
    if raised {
        let vise = camcraft_app::fixture::tagged(&st.world, Some("Setup1")).into_iter().next().map(|(n, _)| n).expect("the vise");
        let params = Accessory::default_of("parallels").expect("parallels");
        let placement = AccessoryPlacement::UnderStockInVise { vise, above: 5.0 };
        st.pending.push_back(CommandKind::InsertAccessory { setup: Some("Setup1".into()), params, placement });
    }
    st.drain_actions();
    st.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Settings);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).with_pixels_per_point(1.0).build_ui_state(frame, sh);
    h.run_steps(3);
    for g in [HomeGroup::Stock, HomeGroup::Workholding] {
        h.state_mut().state.setup_groups.set_open(g, true);
        h.run_steps(3);
    }
    h
}

#[test]
fn the_vise_row_stands_inside_the_page_with_stock_and_workholding_opened() {
    let h = setup_page();
    let card = h.state().dock.rect_of(&Tab::Properties).expect("the Properties card");
    let above = h.get_by_role_and_label(Role::SpinButton, super::super::vise_card::ABOVE).rect();
    assert!(card.contains_rect(above), "Above the jaws at {above:?} is outside the page {card:?}");
    let menu = h.query_all_by(|n| n.label().is_some_and(|l| l.ends_with(super::super::fixture_rows::ITEM_MENU) && l.starts_with("Vise"))).next().expect("the vise's menu").rect();
    assert!(card.contains_rect(menu), "the vise's menu at {menu:?} is outside the page {card:?}");
}

/// Walk of the join: a page that is only looked at changes nothing. The field
/// shows 0.01 mm steps; a stock whose size is not on such a step (a cylinder
/// round a part) made the row write its own rounding back as a typed opening.
#[test]
fn a_shown_opening_that_is_rounded_is_no_typed_value() {
    let mut h = setup_page_of(53.7253);
    let done = h.state().state.history.done_len();
    h.run_steps(5);
    let st = &h.state().state;
    assert_eq!(st.history.done_len(), done, "no undo step from a look: {}", *st.status);
    let vise = camcraft_app::fixture::tagged(&st.world, Some("Setup1")).into_iter().find_map(|(_, e)| camcraft_app::fixture::def_of(&st.world, &e)?.vise).expect("the vise");
    assert!((vise.opening - 53.7253).abs() < 1e-6, "the jaws stay on the stock: {}", vise.opening);
    assert!(!st.status.contains("jaws open"), "{}", *st.status);
}

/// Walk of the join: a stock that lies between the jaws was told as "Grips
/// 29 mm" with a green mark, and the first Face hit the vise.
#[test]
fn a_stock_below_the_jaw_tops_is_named_in_the_grip_line() {
    let told = |h: &H, words: &str| h.query_by_label_contains(words).is_some();
    let low = held_page(53.72, false);
    assert!(told(&low, "below the top of the jaws") && !told(&low, "Grips"), "the line says it");
    let raised = setup_page();
    assert!(told(&raised, "Grips") && !told(&raised, "below the top of the jaws"), "on parallels it grips");
}

/// The same law on an operation page: a Drill at 1366x768 with its Tool
/// group (and Cutting data) open; opening Heights folds the group opened
/// first, and Heights' fields stand inside the card.
#[test]
fn opening_heights_on_a_drill_keeps_its_fields_inside_the_card() {
    use camcraft_app::commands::{AddTool, CreateOperation};
    use camcraft_app::operation::{self, KindInfo, SrcRef};
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    for (name, tool) in camcraft_app::tools::catalog() {
        st.history.execute(&st.world, AddTool::new(&st.world, name, tool).expect("tool"));
    }
    let drill = KindInfo::ALL.iter().position(|k| k.label == "Drill").expect("drill kind");
    let op = CreateOperation::new(&st.world, "Op", "DR-0600", SrcRef::Entity("hole_on_pocket_wall".into()), operation::seed_params(drill)).expect("operation");
    st.history.execute(&st.world, op);
    st.pending.push_back(CommandKind::Select(Some("Op".into())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation("Op".into());
    st.sync_ops_ui();
    st.properties_shown = true;
    st.panels_open.properties = true;
    let kind = st.op_ui.params.kind();
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).with_pixels_per_point(1.0).build_ui_state(frame, sh);
    h.run_steps(3);
    for sec in [super::super::op_tabs::SEC_FEEDS, super::super::op_tabs::SEC_HEIGHTS] {
        h.state_mut().state.op_groups.set_open(kind, sec, true);
        h.run_steps(4);
    }
    let card = h.state().dock.rect_of(&Tab::Properties).expect("the Properties card");
    let offsets: Vec<egui::Rect> = h.query_all_by_role_and_label(Role::SpinButton, "Offset").map(|n| n.rect()).collect();
    assert!(!offsets.is_empty(), "the Heights rows are drawn");
    for r in offsets.iter().take(1) {
        assert!(card.contains_rect(*r), "Heights' first Offset at {r:?} is outside the card {card:?}");
    }
}
