//! Workholding slice 42k in the shell: a shank holder is added from the
//! dialog under the stock; its row lands a typed length at once and turns
//! the part with the key, each one undo step; a typed length and a click on
//! a turn both land; a holder off the stock says so and is seated by its
//! button; the work zero does not move.
//! Provenance: our own tests over our own shell.

use egui::Vec2;
use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::accessory::{Accessory, ShankHolder};
use camcraft_app::commands::vise_turn_place::part_turn;
use camcraft_app::commands::{AccessoryPlacement, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, ImportModel, SetStock};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::{fixture, model};

use super::{SEAT, SEAT_IT, ZERO};
use crate::egui_app::fixture_accessory_dialog::FIT_STOCK_LABEL;
use crate::egui_app::test_harness::Harness;
use crate::egui_app::issues_card::{rows::Fix, seat_rows};
use crate::state::{CommandKind, State};

type H = Harness<'static, State>;
const HOLDER: &str = "Shank holder";

/// A stock box stands centred on its place: this one over the part.
fn over(x: f64) -> Location {
    Location { pos: Point3::new(x, 10.0, 0.0), ..Location::default() }
}

/// A 30 x 20 x 12 part and stock in Setup1.
fn job() -> State {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(30.0, 20.0, 12.0))));
    state.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    state.history.execute(w, SetStock::new(w, StockShape::Box { dx: 30.0, dy: 20.0, dz: 12.0 }, over(15.0)).expect("stock"));
    state.doc_version += 1;
    state
}

/// The Workholding rows of Setup1, and the dialogs over them.
fn page(mut state: State, holder: Option<ShankHolder>) -> H {
    if let Some(h) = holder {
        let params = Accessory::ShankHolder(h);
        state.pending.push_back(CommandKind::InsertAccessory { setup: Some("Setup1".into()), params, placement: AccessoryPlacement::OnStock });
    }
    let mut h = Harness::builder().with_size(Vec2::new(420.0, 1400.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            egui::ScrollArea::vertical().show(ui, |ui| super::super::fixtures_page::fixtures_section(ui, st, Some("Setup1")));
            super::super::fixture_library_dialog::window(ui.ctx(), st);
        },
        state,
    );
    h.run_steps(3);
    h
}

fn live(h: &H) -> ShankHolder {
    let w = &h.state().world;
    let def = model::find_by_name(w, HOLDER).and_then(|e| fixture::def_of(w, &e));
    match def.and_then(|d| d.accessory) {
        Some(Accessory::ShankHolder(s)) => s,
        other => panic!("a shank holder, not {other:?}"),
    }
}

fn draft(h: &mut H) -> &mut ShankHolder {
    match h.state_mut().accessory_sizes.get_mut(HOLDER).map(|d| &mut d.value) {
        Some(Accessory::ShankHolder(s)) => s,
        other => panic!("the row's draft, not {other:?}"),
    }
}

fn undo(h: &mut H) {
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    h.run_steps(2);
}

#[test]
fn the_dialog_places_a_shank_holder_under_a_square_stock() {
    let mut h = page(job(), None);
    h.state_mut().pending.push_back(CommandKind::AccessoryDialog("Setup1".into()));
    h.run_steps(3);
    h.get_by_label(HOLDER).click();
    h.run_steps(3);
    let fit = h.get_by_label(FIT_STOCK_LABEL).accesskit_node().toggled();
    assert_eq!(fit, Some(egui::accesskit::Toggled::True), "any stock suits a shank");
    assert!(h.query_by_label_contains("The work zero does not change").is_some(), "said before Place");
    h.get_by_label("Place").click();
    h.run_steps(3);
    assert_eq!(live(&h), ShankHolder::generic());
    let w = &h.state().world;
    let at = model::find_by_name(w, HOLDER).and_then(|e| model::transform_of(w, &e)).unwrap_or_default().pos;
    assert_eq!([at.x, at.y, at.z], [15.0, 10.0, 0.0], "the middle of the stock's underside");
}

#[test]
fn a_typed_length_lands_at_once_and_a_refused_one_shows_the_live_one() {
    let mut h = page(job(), Some(ShankHolder::generic()));
    for words in ["Shank length", "Part seat", SEAT, "110.000 mm", "Under the middle of the stock", ZERO] {
        assert!(h.query_by_label(words).is_some(), "the row shows {words:?}");
    }
    assert!(h.query_by_label("Apply sizes").is_none(), "no Apply button");
    draft(&mut h).shank_length = 80.0;
    h.run_steps(3);
    assert_eq!(live(&h).shank_length, 80.0);
    assert!(h.query_by_label("130.000 mm").is_some());
    let done = h.state().history.done_len();
    h.run_steps(4);
    assert_eq!(h.state().history.done_len(), done, "one edit, one undo step");
    draft(&mut h).shank_length = -5.0;
    h.run_steps(4);
    assert_eq!(live(&h).shank_length, 80.0, "refused");
    assert_eq!(draft(&mut h).shank_length, 80.0, "and the field shows what stands");
    assert!(h.state().status.contains("shank length must be more than zero"), "{}", h.state().status.as_str());
    undo(&mut h);
    assert_eq!((live(&h).shank_length, draft(&mut h).shank_length), (60.0, 60.0));
}

#[test]
fn a_turn_of_the_key_turns_the_part_and_a_typed_length_lands_with_it() {
    let mut h = page(job(), Some(ShankHolder::generic()));
    let zero = |h: &H| format!("{:?}", camcraft_app::setup_turn::wcs_origin(&h.state().world, "Setup1"));
    let was = zero(&h);
    draft(&mut h).shank_length = 70.0;
    h.get_by_label("90°").click();
    h.run_steps(4);
    assert_eq!((live(&h).key_turn, live(&h).shank_length), (90, 70.0));
    assert_eq!(part_turn(&h.state().world, "Setup1"), Some(90), "the part turns with the shank");
    assert!(h.query_by_label("Under the middle of the stock").is_some(), "and the holder stays under it");
    assert_eq!(zero(&h), was, "the work zero is not touched");
    undo(&mut h);
    assert_eq!((live(&h).key_turn, part_turn(&h.state().world, "Setup1")), (0, Some(0)), "one undo step");
}

#[test]
fn a_turn_that_the_key_does_not_permit_is_off() {
    let mut h = page(job(), Some(ShankHolder { key_positions: 2, ..ShankHolder::generic() }));
    h.get_by_label("90°").click();
    h.run_steps(3);
    assert_eq!(live(&h).key_turn, 0);
    h.get_by_label("180°").click();
    h.run_steps(3);
    assert_eq!((live(&h).key_turn, part_turn(&h.state().world, "Setup1")), (180, Some(180)));
}

#[test]
fn a_holder_off_the_stock_says_so_and_its_button_seats_it() {
    let mut h = page(job(), Some(ShankHolder::generic()));
    let st = h.state_mut();
    let moved = SetStock::new(&st.world, StockShape::Box { dx: 50.0, dy: 20.0, dz: 12.0 }, over(25.0)).expect("stock");
    st.execute_edit(moved);
    h.run_steps(3);
    assert!(h.query_by_label("Not under the middle of the stock").is_some());
    h.get_by_label(SEAT_IT).click();
    h.run_steps(4);
    assert!(h.query_by_label("Under the middle of the stock").is_some());
    assert!(h.query_by_label(SEAT_IT).is_none(), "nothing left to do");
    undo(&mut h);
    assert!(h.query_by_label("Not under the middle of the stock").is_some(), "one undo step");
}

/// The fault of the walk: a raw stock that leaves the shank was "No issues".
#[test]
fn a_raw_stock_off_the_shank_is_an_issue_that_seats_it() {
    let mut h = page(job(), Some(ShankHolder::generic()));
    assert!(seat_rows::rows(h.state()).is_empty(), "it stands at the stock");
    let st = h.state_mut();
    let up = Location { pos: Point3::new(15.0, 10.0, 2.0), ..Location::default() };
    let less = SetStock::new(&st.world, StockShape::Box { dx: 30.0, dy: 20.0, dz: 10.0 }, up).expect("stock");
    st.execute_edit(less);
    h.run_steps(3);
    let rows = seat_rows::rows(h.state());
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title(), "Setup1: Shank holder is not on the stock.");
    assert_eq!(rows[0].fix, Fix::SeatFixture(HOLDER.into(), false));
    assert!(rows[0].cause.contains("starts 2.000 mm over the end of its shank"), "{}", rows[0].cause);
    h.state_mut().seat_fixture(HOLDER);
    h.run_steps(3);
    assert!(seat_rows::rows(h.state()).is_empty(), "seated");
    assert!(h.query_by_label("Under the middle of the stock").is_some());
}

/// A stock that waits for an operation: the user reads what to do, with no
/// developer's words before it, and the row has the button.
#[test]
fn a_seat_that_is_not_known_says_what_to_generate_first() {
    const FIRST: &str = "Generate Face1 first: Setup2 stands on the stock that Setup1 leaves.";
    let mut st = job();
    let (_, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").expect("catalog");
    st.execute_edit(AddTool::new(&st.world, "EM-0400-2FL", tool).expect("tool"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(11.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    st.execute_edit(CreateOperation::new(&st.world, "Face1", "EM-0400-2FL", SrcRef::Stock, face).expect("op"));
    st.execute_edit(CreateSetup::new(&st.world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    // Turned over: Setup2 takes what Setup1 leaves.
    st.execute_edit(AlignPartToSetup::preset(&st.world, "Setup2", AlignPreset::FlipX).expect("flip"));
    let params = Accessory::ShankHolder(ShankHolder::generic());
    let add = |placement| CommandKind::InsertAccessory { setup: Some("Setup2".into()), params: params.clone(), placement };
    st.pending.push_back(add(AccessoryPlacement::OnStock));
    st.drain_actions();
    assert_eq!(st.status.as_str(), FIRST);
    assert_eq!(st.feedback.as_ref().map(|f| f.1.as_str()), Some(FIRST));

    st.pending.push_back(add(AccessoryPlacement::At(over(15.0))));
    let mut h = Harness::builder().with_size(Vec2::new(420.0, 1400.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            egui::ScrollArea::vertical().show(ui, |ui| super::super::fixtures_page::fixtures_section(ui, st, Some("Setup2")));
        },
        st,
    );
    h.run_steps(3);
    assert!(h.query_by_label(FIRST).is_some(), "the row says it");
    h.get_by_label("Generate Face1").click();
    h.run_steps(1);
    let asked = |st: &State| st.pending.iter().any(|c| matches!(c, CommandKind::GenerateOperation(n) if n == "Face1"));
    assert!(asked(h.state()) || h.state().status.contains("Face1"), "{}", h.state().status.as_str());
}

/// The walk of 23 Dec: the holder stood 2 mm under the stock and the group
/// Workholding of the Setup page kept its green mark.
#[test]
fn a_holder_off_the_stock_takes_the_mark_of_the_group_away() {
    use crate::egui_app::op_page::groups::Check;
    let mut h = page(job(), Some(ShankHolder::generic()));
    let mark = |st: &State| crate::egui_app::setup_home::checklist::workholding(st, Some("Setup1"));
    assert_eq!(mark(h.state()).0, Check::Set, "{:?}", mark(h.state()));
    let st = h.state_mut();
    let raised = Location { pos: Point3::new(15.0, 10.0, 2.0), ..Location::default() };
    let stock = SetStock::new(&st.world, StockShape::Box { dx: 30.0, dy: 20.0, dz: 12.0 }, raised).expect("stock");
    st.history.execute(&st.world, stock);
    st.doc_version += 1;
    let (check, words) = mark(st);
    assert!(check == Check::Issue && words.contains("not on the stock"), "{words}");
}
