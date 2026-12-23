//! Flow slice 51a: the Setup home on a wire EDM machine (flow v2 3.3): the
//! stock words of a plate, the start holes counted from the operations'
//! Start picks, the wire and the machine file's conditions in Tools, and a
//! milling setup that keeps its own words.
//! Gate map: covers ui::egui_app::setup_home (wire), ui::egui_app::stock_page,
//! ui::egui_app::edm_conditions_table.
//! Provenance: our own tests over a built-in wire machine; no vendor material.

use camcraft_app::geo2d::Point2;
use camcraft_app::machine::Kind;
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::path_picks::PathPick;

use super::*;
use crate::egui_app::op_page::groups::Check;
use crate::egui_app::setup_home::wire;
use crate::state::SetupPage;

pub(super) type H = Harness<'static, ShellUi>;

/// The built-in wire machine of the slice's mockup.
const SODICK: &str = "Sodick AQ600L";

/// A new document on the built-in Sodick, its Setup home with every group
/// open, at `size`.
pub(super) fn wire_home(size: Vec2) -> H {
    let mut sh = ShellUi::blank();
    sh.state.session_prefs.library.default_machine = Some(camcraft_app::posting::builtin_path(SODICK));
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).build_ui_state(frame, sh);
    h.run_steps(3);
    h.state_mut().state.run(CommandKind::NewDocument);
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    st.setup_groups.all = true;
    let name = camcraft_app::setup::active(&st.world).unwrap_or_default();
    crate::actions::target(st, UiTarget::SetupNode(name, SetupPage::Settings));
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(camcraft_app::setup_mount::kind_of_setup(&st.world, ctx(&h).as_deref()), Kind::WireEdm, "{}", *st.status);
    to_top(&mut h);
    h
}

/// The page opens at Workholding while nothing holds the plate (walk 4):
/// scroll back to the Machine group, where a user reads from.
pub(super) fn to_top(h: &mut H) {
    if let Some(n) = h.query_all_by_label("Machine group").next() {
        n.scroll_to_me();
    }
    h.run_steps(3);
}

pub(super) fn ctx(h: &H) -> Option<String> {
    camcraft_app::setup::active(&h.state().state.world)
}

pub(super) fn has(h: &H, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

/// The Setup home of the active setup again.
pub(super) fn home_again(h: &mut H) {
    let st = &mut h.state_mut().state;
    let name = camcraft_app::setup::active(&st.world).unwrap_or_default();
    crate::actions::target(st, UiTarget::SetupNode(name, SetupPage::Settings));
    h.run_steps(3);
    to_top(h);
}

/// A plate of 120 x 80 x 20 typed in the Stock group's draft, which the page
/// commits as the stock's one command.
fn plate(h: &mut H) {
    let st = &mut h.state_mut().state;
    st.sync_setup_ui();
    (st.stock_ui.shape, st.stock_ui.fixed) = (0, true);
    (st.stock_ui.dx, st.stock_ui.dy, st.stock_ui.dz) = (120.0, 80.0, 20.0);
    st.stock_ui.edit = Some(crate::state::StockEdit::Pose);
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    let st = &h.state().state;
    assert!(camcraft_app::setup::stock_entity(&st.world, ctx(h).as_deref()).is_some(), "a plate: {}", *st.status);
}

/// A wire tool and a Wire Contour that uses it (on a plate); the
/// operation's name. The Setup home is shown again after it.
pub(super) fn add_wire_contour(h: &mut H) -> String {
    if camcraft_app::setup::stock_entity(&h.state().state.world, ctx(h).as_deref()).is_none() {
        plate(h);
    }
    let st = &mut h.state_mut().state;
    if model::find_by_name(&st.world, "EDM-W025").is_none() {
        st.pending.push_back(CommandKind::AddTool { name: "EDM-W025".into(), tool: camcraft_app::wire_tools::wire_tool(0.25) });
        st.drain_actions();
    }
    let kind = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Wire Contour").expect("wire kind");
    crate::actions::add_operation(st, kind);
    st.drain_actions();
    let name = st.selected_operation().unwrap_or_else(|| panic!("a Wire Contour: {}", *st.status));
    home_again(h);
    name
}

/// Set the Start pick of the operation `name` through its command.
fn start_at(h: &mut H, name: &str, x: f64, y: f64) {
    let st = &mut h.state_mut().state;
    let op = model::find_by_name(&st.world, name).and_then(|e| model::operation_of(&st.world, &e)).expect("operation");
    let OpParams::WireContour(mut w) = op.params else { panic!("a wire operation") };
    w.picks.start = vec![PathPick::xy(Point2::new(x, y))];
    st.pending.push_back(CommandKind::EditOperationParams { name: name.to_owned(), params: OpParams::WireContour(w) });
    st.drain_actions();
    h.run_steps(3);
}

/// The stock rows of a wire setup speak of a plate: Plate · Round · Solid
/// over the same shapes, and its height is the Thickness.
#[test]
fn wire_setup_home_has_plate_round_solid_and_thickness() {
    let h = wire_home(Vec2::new(1366.0, 1400.0));
    for label in ["Plate", "Round", "Solid", "Length X", "Width Y", "Thickness", wire::START_HOLES] {
        assert!(has(&h, label), "a wire setup shows {label:?}");
    }
    for label in ["Box", "Cylinder", "From model", "Height (Z)", "Length (X)", "Quick op", "Profiles"] {
        assert!(!has(&h, label), "a wire setup has no {label:?}");
    }
    assert!(has(&h, "Position and rotation"), "the plate's Advanced keeps its place and turn");
    assert!(h.query_all_by_label(&wire::holes_words(0, &[], h.state().state.units())).next().is_some(), "no operation asks for a start hole yet");
}

/// The Tools group lists the machine file's conditions with the offset a
/// cut rides: wire radius + gap, 0.165 = 0.125 + 0.040 for the rough C001.
#[test]
fn wire_tools_group_lists_conditions_with_offset_wire_radius_plus_gap() {
    let mut h = wire_home(Vec2::new(1366.0, 1400.0));
    let st = &h.state().state;
    assert_eq!(wire::tools_fact(st, ctx(&h).as_deref()), (Check::None, "3 conditions".to_owned()), "no wire yet is no hole");
    for label in ["C001", "C002", "C903", "0.165", "0.145", "0.135", "Rough", "Skim", "Finish"] {
        assert!(has(&h, label), "the conditions table shows {label:?}");
    }
    assert!(has(&h, crate::egui_app::edm_conditions_table::SOURCE), "the table says where its rows come from");
    add_wire_contour(&mut h);
    let st = &h.state().state;
    assert_eq!(wire::tools_fact(st, ctx(&h).as_deref()), (Check::Set, "EDM-W025 \u{b7} 3 conditions".to_owned()));
    let shown = |h: &H, v: &str| h.query_all_by(|n| n.value().as_deref() == Some(v)).next().is_some();
    assert!(shown(&h, "EDM-W025"), "the Wire row names the wire");
    assert!(has(&h, "= \u{d8} 0.250 \u{b7} brass"), "with its diameter and material");
    assert!(h.state().state.pending.is_empty(), "the group only reads");
}

/// The start holes are the operations' Start picks: one each, a shared
/// point once, and an undo takes one back.
#[test]
fn wire_start_holes_count_follows_the_operations_start_picks() {
    let mut h = wire_home(Vec2::new(1366.0, 1400.0));
    let first = add_wire_contour(&mut h);
    let count = |h: &H| wire::start_holes(&h.state().state, ctx(h).as_deref());
    assert_eq!(count(&h), 0, "a Wire Contour without a Start pick asks for no hole");
    start_at(&mut h, &first, 10.0, 20.0);
    assert_eq!(count(&h), 1);
    let second = add_wire_contour(&mut h);
    start_at(&mut h, &second, 10.0, 20.0);
    assert_eq!(count(&h), 1, "two operations that thread in one hole share it");
    start_at(&mut h, &second, 60.0, 40.0);
    assert_eq!(count(&h), 2);
    assert!(has(&h, &wire::holes_words(2, &[], h.state().state.units())), "the row reads the count");
    let st = &h.state().state;
    assert_eq!(wire::stock_fact(st, ctx(&h).as_deref()), (Check::Set, "plate 120 \u{d7} 80 \u{d7} 20 \u{b7} 2 start holes".to_owned()));
    assert!(has(&h, "= 120 \u{d7} 80 \u{d7} 20 mm"), "the result line of the plate");
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    h.run_steps(3);
    assert_eq!(count(&h), 1, "undo takes the second hole back");
}

/// Q3: around the model a plate is one row, Thickness: the stock's height,
/// the room on top only. A plate thinner than the part is refused by name.
#[test]
fn a_plate_around_the_model_takes_its_thickness_on_top() {
    let mut h = wire_home(Vec2::new(1366.0, 1400.0));
    let part = super::guide_projects::workspace_root().join("testdata/models/filleted_block.step");
    h.state_mut().state.pending.push_back(CommandKind::ImportFile(part));
    h.state_mut().state.settle();
    h.run_steps(3);
    home_again(&mut h);
    {
        let st = &mut h.state_mut().state;
        st.sync_setup_ui();
        (st.stock_ui.shape, st.stock_ui.fixed) = (0, false);
        st.stock_ui.edit = Some(crate::state::StockEdit::Fit);
    }
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    let height = |h: &H| {
        let st = &h.state().state;
        match camcraft_app::setup::stock_entity(&st.world, ctx(h).as_deref()).and_then(|e| model::stock_def_of(&st.world, &e)) {
            Some(camcraft_app::stock::StockShape::Box { dz, .. }) => dz,
            other => panic!("a plate around the model: {other:?} {}", *st.status),
        }
    };
    let part_h = camcraft_app::stock_fit::part_bounds(&h.state().state.world, ctx(&h).as_deref()).map_or(0.0, |b| b.max.z - b.min.z);
    assert!(part_h > 1.0, "the part has a height: {part_h}");
    // Flow slice 52g: the Thickness and the room on the sides; no Add top.
    assert!(has(&h, "Thickness") && has(&h, "Add sides") && !has(&h, "Add top"), "around the model a plate is its Thickness and its sides");
    let bottom = h.state().state.stock_ui.fit_sides[4];
    let thick = part_h + bottom + 6.0;
    crate::egui_app::grammar_test_util::type_into(&mut h, "Thickness", &format!("{thick}"));
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    assert!((height(&h) - thick).abs() < 1e-6, "the plate is {thick} thick: {}", height(&h));
    let s = &h.state().state.stock_ui;
    assert!((s.fit_sides[5] - 6.0).abs() < 1e-6 && (s.fit_sides[4] - bottom).abs() < 1e-12, "the room goes on top only: {:?}", s.fit_sides);
    crate::egui_app::grammar_test_util::type_into(&mut h, "Thickness", "1");
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    assert!((height(&h) - thick).abs() < 1e-6, "a plate thinner than the part is not taken");
    assert!(h.state().state.status.starts_with("The plate must be at least"), "and refused by name: {}", *h.state().state.status);
}

/// A milling setup keeps its own words: Box · Cylinder · From model, and
/// no start holes.
#[test]
fn mill_setup_home_keeps_box_cylinder_from_model() {
    let mut h = super::page_layout::page(UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    h.state_mut().state.setup_groups.all = true;
    h.run_steps(3);
    assert_eq!(camcraft_app::setup_mount::kind_of_setup(&h.state().state.world, Some("Setup1")), Kind::Mill);
    for label in ["Box", "Cylinder", "From model", "Quick op"] {
        assert!(has(&h, label), "a milling setup shows {label:?}");
    }
    for label in ["Plate", "Round", "Solid", wire::START_HOLES, crate::egui_app::edm_conditions_table::SOURCE] {
        assert!(!has(&h, label), "a milling setup has no {label:?}");
    }
    let titles = |k: Kind| crate::egui_app::setup_home::groups_for(k).iter().map(|g| g.title).collect::<Vec<_>>();
    assert_eq!(titles(Kind::WireEdm), titles(Kind::Mill), "the five places stay the same");
}
