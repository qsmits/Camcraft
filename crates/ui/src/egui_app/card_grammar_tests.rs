//! The card grammar on its first two cards (ui/card-layout/GRAMMAR.md, owner
//! 22 Dec): the Workholding group with a built-in vise, and the Drill's Tool
//! and Cutting data groups. Every field starts at one x (R1); a value that a
//! field sets has no button (G7); one row for one concept (R3); a typed
//! value is the user's and goes back to automatic; one button at the group
//! foot (G6).
//! Gate map: covers ui::egui_app::layout::grammar, vise_card, fixture_rows,
//! fixtures_page, op_page::drill_card.
//! Provenance: our own tests; no vendor material.

use egui::Vec2;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use camcraft_app::commands::{AddTool, CreateOperation, SetStock};
use camcraft_app::operation::{self, KindInfo, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, FixtureLibDialog, State, UiTarget};

/// The drill card's spindle row (`op_page::drill_card::SPINDLE`).
const SPINDLE: &str = "Spindle speed";

/// A 60 x 40 x 20 stock in a fitted built-in vise, its Workholding group drawn.
fn vise_card() -> Harness<'static, State> {
    let mut state = State::new();
    state.fixture_lib_dir = Some(std::env::temp_dir().join(format!("camcraft-empty-parallels-{}", std::process::id())));
    let cmd = SetStock::new(&state.world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 }, Location::default());
    state.history.execute(&state.world, cmd.expect("stock"));
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    state.drain_actions();
    let Some(FixtureLibDialog::Vise(d)) = &state.fixture_lib else { panic!("the vise dialog") };
    let place = super::fixture_vise_dialog::place_command(d);
    state.pending.push_back(place);
    state.drain_actions();
    let mut h = Harness::builder().with_size(Vec2::new(300.0, 700.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            super::fixtures_page::fixtures_section(ui, st, None);
        },
        state,
    );
    h.run();
    h
}

/// The left edge of the control of the row labelled `label`.
fn field_x(h: &Harness<'static, State>, role: Role, label: &str) -> f32 {
    h.get_by_role_and_label(role, label).rect().left()
}

/// Type `text` into the field labelled `label` and press Enter.
fn type_into(h: &mut Harness<'static, State>, label: &str, text: &str) {
    super::grammar_test_util::type_into(h, label, text);
}

#[test]
fn the_vise_rows_start_at_one_x_and_have_no_buttons_that_repeat_a_field() {
    let h = vise_card();
    let opening = field_x(&h, Role::SpinButton, super::vise_card::JAW_OPENING);
    let above = field_x(&h, Role::SpinButton, super::vise_card::ABOVE);
    assert!((opening - above).abs() < 0.5, "one field column (R1): {opening} {above}");
    for gone in ["Set opening", "Open to stock", "Raise on parallels", "Turn the part 90°", "Place\u{2026}", "Unmark"] {
        assert!(h.query_by_label(gone).is_none(), "{gone} is no button of the card (G6, G7)");
    }
    assert!(h.query_by_label(super::fixture_rows::POSITION).is_some(), "the position is one row (R8)");
    assert_eq!(h.query_all_by_label(super::fixtures_page::ADD).count(), 1, "one button at the group foot");
    assert!(h.query_by_label_contains("Grips").is_some(), "the status line at the foot (G5)");
}

#[test]
fn a_typed_opening_is_the_users_and_a_height_above_the_jaws_raises_the_stock() {
    let mut h = vise_card();
    type_into(&mut h, super::vise_card::JAW_OPENING, "45");
    let opening = |st: &State| {
        camcraft_app::fixture::tagged(&st.world, None).iter().find_map(|(_, e)| camcraft_app::fixture::def_of(&st.world, e)?.vise).map(|v| v.opening)
    };
    assert_eq!(opening(h.state()), Some(45.0), "the typed opening lands (one SetVise)");
    assert!(h.query_by_label_contains("typed").is_some(), "the result line says it is typed");
    type_into(&mut h, super::vise_card::ABOVE, "5");
    let jaws = camcraft_app::vise_jaws::jaw_top_z(&h.state().world, None).expect("a vise");
    let top = camcraft_app::model::stock_world_aabb_for(&h.state().world, None).expect("stock").max.z;
    assert!((top - jaws - 5.0).abs() < 1e-6, "the stock top stands 5 mm over the jaws: {top} {jaws}");
    // Compact (the default): the short form "16 mm parallels" in the field.
    assert!(h.query_by_label_contains("mm parallels").is_some(), "the parallels are the row's result");
    // The field stays editable over the parallels: a new height refits them.
    type_into(&mut h, super::vise_card::ABOVE, "8");
    let jaws = camcraft_app::vise_jaws::jaw_top_z(&h.state().world, None).expect("a vise");
    let top = camcraft_app::model::stock_world_aabb_for(&h.state().world, None).expect("stock").max.z;
    assert!((top - jaws - 8.0).abs() < 1e-6, "the stock top stands 8 mm over the jaws: {top} {jaws}");
    let pairs = camcraft_app::fixture::tagged(&h.state().world, None)
        .iter()
        .filter(|(_, e)| camcraft_app::fixture::def_of(&h.state().world, e).and_then(|d| d.accessory).is_some())
        .count();
    assert_eq!(pairs, 1, "one pair of parallels, refitted");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world), "one undo step");
    let jaws = camcraft_app::vise_jaws::jaw_top_z(&st.world, None).expect("a vise");
    let top = camcraft_app::model::stock_world_aabb_for(&st.world, None).expect("stock").max.z;
    assert!((top - jaws - 5.0).abs() < 1e-6, "undo goes back to 5 mm: {top} {jaws}");
}

/// Card grammar C3: in a grammar card a length shows three decimals.
#[test]
fn a_length_in_a_grammar_card_shows_three_decimals() {
    let h = vise_card();
    let value = h.get_by_role_and_label(Role::SpinButton, super::vise_card::JAW_OPENING).value().unwrap_or_default();
    assert_eq!(value, "40.000 mm", "the opening with three decimals");
}

/// A Drill on the public part with a drill of the catalog, its page open on Tool.
fn drill_card() -> Harness<'static, State> {
    let mut st = State::new();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    for (name, tool) in camcraft_app::tools::catalog() {
        st.history.execute(&st.world, AddTool::new(&st.world, name, tool).expect("tool"));
    }
    let drill = KindInfo::ALL.iter().position(|k| k.label == "Drill").expect("drill kind");
    let tool = operation::tool_gate::fitting_tools(&st.world, &KindInfo::ALL[drill]).into_iter().find(|t| t == "DR-0600").expect("DR-0600");
    let params = operation::seed_params(drill);
    let op = CreateOperation::new(&st.world, "Op", &tool, SrcRef::Entity("hole_on_pocket_wall".into()), params).expect("operation");
    st.history.execute(&st.world, op);
    st.pending.push_back(CommandKind::Select(Some("Op".into())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation("Op".into());
    st.sync_ops_ui();
    st.op_tab = super::op_tabs::SEC_FEEDS;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = super::dialog_tests::page(st);
    h.run();
    h
}

#[test]
fn the_drill_tool_card_has_one_spindle_row_and_one_field_column() {
    let h = drill_card();
    assert_eq!(h.query_all_by_role_and_label(Role::SpinButton, SPINDLE).count(), 1, "one spindle speed field");
    assert!(h.query_by_label("Operation spindle speed").is_none(), "one row for one concept (R3)");
    assert!(h.query_by_label("Surface speed (Vc)").is_none(), "the surface speed is a result line");
    assert!(h.query_by_label_contains("Vc ").is_some(), "the result line under the spindle speed");
    let spindle = field_x(&h, Role::SpinButton, SPINDLE);
    let feed = field_x(&h, Role::SpinButton, "Feed");
    assert!((spindle - feed).abs() < 0.5, "one field column (R1): {spindle} {feed}");
    assert!(h.query_by_label("Open the Stock page").is_none(), "the material is read-only with a link (R7)");
}

#[test]
fn a_typed_spindle_speed_is_this_operations_own() {
    let mut h = drill_card();
    type_into(&mut h, SPINDLE, "2500");
    assert_eq!(h.state().op_ui.spindle_rpm, Some(2500.0), "the page draft holds the operation's own speed");
    // Compact shows "Vc …" in the field; Comfortable's line says where it comes from.
    assert!(h.query_by_label_contains("Vc ").is_some(), "the surface speed stands in the field");
    super::layout::grammar::set_compact(false);
    h.run_steps(3);
    let said = h.query_by_label_contains("typed for this operation").is_some();
    super::layout::grammar::set_compact(true);
    assert!(said, "the result line says so");
    assert!(matches!(h.state().op_ui.params, OpParams::Drill { .. }));
}

/// The controls a card shows, by role and name.
fn controls<S>(h: &Harness<'static, S>) -> std::collections::BTreeSet<String> {
    use egui_kittest::kittest::NodeT;
    let roles = [Role::SpinButton, Role::Button, Role::ComboBox, Role::CheckBox, Role::Link, Role::TextInput];
    h.root()
        .children_recursive()
        .filter(|n| roles.contains(&n.accesskit_node().role()) && !n.accesskit_node().is_hidden())
        .map(|n| format!("{:?} {}", n.accesskit_node().role(), n.accesskit_node().label().unwrap_or_default()))
        .collect()
}

/// Owner request 22 Dec evening, coordinator review: a density never
/// removes a control - Compact and Comfortable show the same controls on
/// the Workholding card and the Drill's Tool and Cutting data cards.
#[test]
fn both_densities_show_the_same_controls() {
    use super::layout::grammar::set_compact;
    let mut vise = vise_card();
    let mut drill = drill_card();
    set_compact(true);
    vise.run_steps(3);
    drill.run_steps(3);
    let (v_compact, d_compact) = (controls(&vise), controls(&drill));
    set_compact(false);
    vise.run_steps(3);
    drill.run_steps(3);
    let (v_comfy, d_comfy) = (controls(&vise), controls(&drill));
    set_compact(true);
    assert!(v_compact.contains(&format!("{:?} {}", Role::SpinButton, super::vise_card::ABOVE)), "{v_compact:?}");
    assert_eq!(v_compact, v_comfy, "the Workholding card");
    // The Drill's Advanced fold held only Plunge feed; that is now the one
    // Feed row (the F its cycle posts, coordinator check 23 Dec).
    assert!(d_compact.iter().any(|c| c == &format!("{:?} {}", Role::SpinButton, "Feed")), "{d_compact:?}");
    assert_eq!(d_compact, d_comfy, "the Drill's Tool and Cutting data cards");
}

/// D17: the T number of the card is the one that the program has: the number
/// of the tool on the machine of the operation's setup.
#[test]
fn the_drill_card_shows_the_number_on_the_machine_of_its_setup() {
    let mut h = drill_card();
    let own = |h: &Harness<'static, State>| {
        let w = &h.state().world;
        camcraft_app::model::find_by_name(w, "DR-0600").and_then(|e| camcraft_app::model::tool_number_of(w, &e)).expect("a number")
    };
    let own = own(&h);
    assert!(h.query_by_label_contains(&format!("T{own} \u{b7}")).is_some(), "its own number");
    let st = h.state_mut();
    let set = camcraft_app::commands::SetToolNumberOn::new(&st.world, "DR-0600", "", Some(777)).expect("T777 without a machine");
    st.history.execute(&st.world, set);
    st.doc_version += 1;
    h.run();
    assert!(h.query_by_label_contains("T777 \u{b7}").is_some(), "the number that the program has");
    assert!(h.query_by_label_contains(&format!("T{own} \u{b7}")).is_none());
}

#[test]
fn bench_parallels_fit_the_narrow_properties_card() {
    use super::issues_card::seat_rows::preview_reads;
    let mut h = vise_card();
    let count = preview_reads(h.state());
    assert!(count > 0);
    h.run_steps(4);
    assert_eq!(preview_reads(h.state()), count, "a still frame never walks the job again");
    let choice = h.get_by_role_and_label(Role::ComboBox, "Parallels").rect();
    assert!(choice.left() >= 0. && choice.right() <= 300., "dropdown spills: {choice:?}");
    type_into(&mut h, super::vise_card::ABOVE, "4");
    assert!(preview_reads(h.state()) > count, "the new seat invalidates the preview");
    for label in ["28 mm: 3.000 above the jaws", "30 mm: 5.000 above the jaws"] {
        let r = h.get_by_label(label).rect();
        assert!(r.left() >= 0. && r.right() <= 300., "suggestion spills: {r:?}");
    }
}
