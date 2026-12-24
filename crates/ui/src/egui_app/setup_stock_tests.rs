//! #320 in the surface: the setup page's stock source. The first setup
//! shows no choice; a later one offers "As Setup1 leaves it" and "Its own
//! stock" (flow v2 4.3), a pick queues `SetSetupStockSource` (never a world
//! poke), Ctrl+Z / Ctrl+Y walk it, the size and the state of the stock that
//! comes in show once it is picked, and a carry the sim refuses is not
//! offered.
//! Provenance: our own page law; no vendor material consulted.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Vec2};
use egui_kittest::kittest::Queryable;
use crate::egui_app::test_harness::Harness;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, ImportModel, SetSetupMachine, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::CARRY_MACHINE_CHANGE_REFUSAL;

use crate::egui_app::issues_card::rows::{Fix, Level, collect};
use crate::carried_stock;
use crate::state::{SetupPage, State, UiTarget};

#[path = "setup_stock_reasons_tests.rs"]
mod reasons;

const TOOL: &str = "EM-0400-2FL";

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false, blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn add_face(state: &mut State, name: &str) {
    let op = CreateOperation::new(&state.world, name, TOOL, SrcRef::Stock, face(16.0)).expect("create");
    state.history.execute(&state.world, op);
    let gen_op = GenerateOperation::new(&state.world, name).expect("generate");
    state.history.execute(&state.world, gen_op);
}

/// A 60 x 60 x 16 part in a stock Z -2..18, Setup1 facing the top, and
/// Setup2 (from Setup1's datum, holding the part alike) facing too.
pub(crate) fn two_setups() -> State {
    let mut state = State::new();
    let w = &state.world;
    let part = ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0)));
    state.history.execute(w, part);
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    let stock = SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at).expect("stock");
    state.history.execute(w, stock);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    let add = AddTool::new(w, TOOL, tool).expect("add tool");
    state.history.execute(w, add);
    let s1 = CreateSetup::new(w, None, None).expect("Setup1");
    state.history.execute(w, s1);
    add_face(&mut state, "Face1");
    let s2 = CreateSetup::new(&state.world, None, Some("Setup1")).expect("Setup2");
    state.history.execute(&state.world, s2);
    add_face(&mut state, "Face2");
    state
}

fn frame(ui: &mut egui::Ui, st: &mut State) {
    super::panes::shortcuts(ui, st);
    st.drain_actions();
    super::setup_stock_pick::picker(ui, st, "Setup2");
}

fn key(h: &mut Harness<'static, State>, k: Key) {
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::COMMAND));
    h.input_mut().events.push(Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    h.run_steps(2);
}

pub(super) fn harness(state: State) -> Harness<'static, State> {
    Harness::builder().with_size(Vec2::new(900.0, 400.0)).build_ui_state(frame, state)
}

/// The choices of the "Stock" row, opened.
pub(super) fn choices(h: &mut Harness<'static, State>) -> Vec<String> {
    h.get_by_role_and_label(Role::ComboBox, "Stock").click();
    h.run_steps(4);
    [carried_stock::as_left("Setup1").as_str(), carried_stock::OWN]
        .into_iter()
        .filter(|c| h.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(*c)).next().is_some())
        .map(str::to_owned)
        .collect()
}

/// Pick `choice` in the "Stock" row.
fn choose(h: &mut Harness<'static, State>, choice: &str) {
    assert!(choices(h).iter().any(|c| c == choice), "{choice} is offered");
    h.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(choice)).next().expect("the choice").click();
    h.run_steps(4);
}

#[test]
fn the_first_setup_offers_no_choice() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(900.0, 300.0))
        .build_ui_state(|ui, st: &mut State| super::setup_stock_pick::picker(ui, st, "Setup1"), two_setups());
    h.run();
    assert!(h.query_all_by(|n| n.role() == Role::ComboBox).next().is_none(), "no choice");
    assert!(h.query_by_label_contains("leaves it").is_none());
    assert!(h.query_by_label_contains("no setup before it").is_some());
}

#[test]
fn picking_what_setup1_leaves_shows_the_incoming_stock_and_undoes() {
    let mut h = harness(two_setups());
    h.run();
    assert!(h.state().pending.is_empty(), "drawing the choice queues nothing");
    assert_eq!(setup_stock::effective(&h.state().world, "Setup2"), Some(StockSource::Own), "same hold: its own stock");
    assert!(h.query_by_label("Size").is_none() && h.query_by_label("State").is_none(), "no incoming stock for its own block");
    choose(&mut h, "As Setup1 leaves it");
    h.run();
    assert_eq!(setup_stock::stored(&h.state().world, "Setup2"), Some(StockSource::FromPrevious), "the drain lands the pick");
    assert_eq!(h.state().status, "Setup2 stock: As Setup1 leaves it");
    h.run();
    assert!(h.query_by_label("Not known yet").is_some(), "the pick moved Face2's inputs: the page says so rather than guess");
    assert!(h.query_by_label("Up to date with Setup1").is_some(), "Setup1 itself is current");
    let regen = GenerateOperation::new(&h.state().world, "Face2").expect("regenerate");
    let st = h.state_mut();
    st.history.execute(&st.world, regen);
    st.doc_version += 1;
    h.run();
    // Setup1 faced the block (Z -2..18) to 16: 60 x 60 x 18 reaches Setup2.
    let size = "60 \u{d7} 60 \u{d7} 18 mm";
    h.get_by_label(size).hover();
    h.run_steps(6);
    assert!(h.query_by_label_contains("Z -2.000 .. 16.000 mm").is_some(), "the incoming box");
    assert!(h.query_by_label_contains("Its volume: 64800.0").is_some(), "the incoming volume");
    key(&mut h, Key::Z); // the regeneration
    key(&mut h, Key::Z); // the pick
    assert_eq!(setup_stock::stored(&h.state().world, "Setup2"), None, "undo restores the unpicked default");
    key(&mut h, Key::Y);
    assert_eq!(setup_stock::stored(&h.state().world, "Setup2"), Some(StockSource::FromPrevious), "redo picks again");
}

#[test]
fn a_refused_carry_is_not_offered_and_its_reason_is_an_issue() {
    let mut state = two_setups();
    let flip = AlignPartToSetup::preset(&state.world, "Setup2", AlignPreset::FlipX).expect("flip");
    state.history.execute(&state.world, flip);
    let other = SetSetupMachine::builtin(&state.world, "Setup2", "Tormach 770M").expect("Setup2's own machine");
    state.history.execute(&state.world, other);
    let mut h = harness(state);
    h.run();
    // #6300: the page keeps a state word; the reason and the way out are an Issues row.
    assert!(h.query_by_label_contains(CARRY_MACHINE_CHANGE_REFUSAL).is_none(), "no reason sentence on the page");
    assert!(h.query_by_label_contains("Cannot carry what Setup1 leaves - see Issues").is_some());
    let rows = collect(h.state());
    let row = rows.iter().find(|r| r.fix == Fix::ShowStockSource("Setup2".into())).expect("the stock row");
    assert_eq!(row.level, Level::Failed);
    assert!(row.cause.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{}", row.cause);
    assert!(row.cause.contains("To go on, choose \"Its own stock\" for this setup"), "what to do");
    choose(&mut h, "Its own stock");
    h.run();
    assert_eq!(setup_stock::stored(&h.state().world, "Setup2"), Some(StockSource::Own), "a new block can still be picked");
    assert!(h.query_by_label_contains("Cannot take what Setup1 leaves - see Issues").is_some());
    assert!(h.query_by_label("This is the raw block. The cuts of Setup1 are not in it.").is_some(), "what the block is, where the user looks");
    assert!(crate::egui_app::setup_home::checklist::stock(h.state(), Some("Setup2")).1.starts_with("raw block"));
    assert_eq!(choices(&mut h), ["Its own stock"], "a carry across a machine change cannot be picked");
    // An own-stock setup keeps its reason as a Note while its Settings page is open.
    assert!(collect(h.state()).iter().all(|r| r.fix != Fix::ShowStockSource("Setup2".into())), "closed page: no note");
    crate::actions::target(h.state_mut(), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    let rows = collect(h.state());
    let note = rows.iter().find(|r| r.fix == Fix::ShowStockSource("Setup2".into())).expect("the note");
    assert_eq!(note.level, Level::Note);
    assert!(note.cause.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{}", note.cause);
}

/// #866: the setup's page speaks the user's words - it never says "furniture"
/// (our in-code word for a setup's stock, WCS and fixtures).
#[test]
fn the_settings_page_has_no_in_code_jargon() {
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 1200.0)).build_ui_state(
        |ui, st: &mut State| {
            let pal = crate::egui_app::theme::current();
            super::setup_home::page(ui, st, &UiTarget::SetupNode("Setup2".into(), SetupPage::Settings), &pal);
        },
        {
            let mut state = two_setups();
            (state.setup_groups.all, state.setup_groups.all_more) = (true, true);
            state
        },
    );
    h.run();
    assert!(h.query_by_label_contains("furniture").is_none(), "no in-code jargon on the page");
}

/// #6300: the Issues row of a setup opens the Settings page of that setup,
/// not the page of the active one.
#[test]
fn the_stock_row_fix_opens_the_settings_page_of_the_named_setup() {
    let mut state = two_setups();
    // A different hold carries by default; any turn carries since #5435,
    // so a machine change is what refuses.
    let skew = AlignPartToSetup::angles(&state.world, "Setup2", [0.0, 0.0, 30.0]).expect("30 degrees about Z");
    state.history.execute(&state.world, skew);
    let other = SetSetupMachine::builtin(&state.world, "Setup2", "Tormach 770M").expect("Setup2's own machine");
    state.history.execute(&state.world, other);
    state.doc_version += 1; // a machine change is an edit: the revision covers the machines
    let act = camcraft_app::commands::ActivateSetup::new(&state.world, Some("Setup1")).expect("Setup1");
    state.history.execute(&state.world, act);
    assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup1"), "another setup is active");
    let row = collect(&state).into_iter().find(|r| matches!(r.fix, Fix::ShowStockSource(_))).expect("the stock row");
    assert_eq!(row.fix, Fix::ShowStockSource("Setup2".into()));
    crate::egui_app::issues_card::apply(&mut state, row.fix);
    assert_eq!(state.pane_target(), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
}

/// Flow v2 4.3: a cut of Setup1 that is older than its inputs makes the stock
/// of Setup2 out of date. The page says so, one Issues row names both setups,
/// and its button regenerates Setup1.
#[test]
fn a_stale_cut_before_makes_the_stock_out_of_date_until_it_is_regenerated() {
    use camcraft_app::commands::{EditOperationParams, SetSetupStockSource};
    let mut state = two_setups();
    let take = SetSetupStockSource::new(&state.world, "Setup2", StockSource::FromPrevious).expect("a carry");
    state.history.execute(&state.world, take);
    let row = |state: &State| collect(state).into_iter().find(|r| r.title().contains("the stock is older"));
    assert_eq!(carried_stock::carry(&state, "Setup2"), Some(carried_stock::Carry::Current("Setup1".into())));
    assert_eq!(carried_stock::carry(&state, "Setup1"), None, "it takes no stock");
    assert!(row(&state).is_none());

    let deeper = EditOperationParams::new(&state.world, "Face1", face(15.0)).expect("a deeper face");
    state.history.execute(&state.world, deeper);
    state.doc_version += 1;
    let mut h = harness(state);
    h.run();
    assert!(h.query_by_label("Out of date").is_some());
    let found = row(h.state()).expect("the Issues row");
    assert_eq!(found.title(), "Setup2: the stock is older than Setup1.");
    assert_eq!(found.fix, Fix::RegenerateSetup("Setup1".into()));
    crate::egui_app::issues_card::apply(h.state_mut(), found.fix);
    h.run_steps(2);
    h.state_mut().settle();
    h.run_steps(3);
    assert!(row(h.state()).is_none(), "the cause is gone: {}", *h.state().status);
    assert!(h.query_by_label("Up to date with Setup1").is_some());
}

/// The page of a setup that takes the carried stock has no field of its own
/// block: that block is not cut.
#[test]
fn a_carried_setup_shows_no_field_that_does_nothing() {
    let mut state = two_setups();
    let take = camcraft_app::commands::SetSetupStockSource::new(&state.world, "Setup2", StockSource::FromPrevious).expect("a carry");
    state.history.execute(&state.world, take);
    let page = |ui: &mut egui::Ui, st: &mut State| {
        st.setup_groups.set_open(crate::setup_groups::HomeGroup::Stock, true);
        let pal = crate::egui_app::theme::current();
        super::setup_home::page(ui, st, &UiTarget::SetupNode("Setup2".into(), SetupPage::Settings), &pal);
    };
    let mut h = Harness::builder().with_size(Vec2::new(400.0, 1200.0)).build_ui_state(page, state);
    h.run();
    assert!(h.query_by_label("State").is_some() && h.query_all_by_label_contains("Material").next().is_some());
    for own in ["Length (X)", "Add sides", "From model"] {
        assert!(h.query_by_label(own).is_none(), "{own}");
    }
}
