//! #788 in the shell, structurally: the Fixtures node's menu and the
//! Fixtures page offer "Add built-in vise…"; the dialog lists the size
//! table, and its Place queues one `InsertVise` (fitted to the stock by
//! default; undo takes it away); a refusal is named in the dialog; a
//! placed vise's row edits its jaw opening through `SetVise` (Set and
//! "Open to stock"). Driven through the real dialog and page code in a
//! kittest harness - no pixels (the snapshot lane is release).
//! Provenance: our own tests over our own shell.

use egui::Vec2;
use crate::egui_app::test_harness::Harness;
use egui_kittest::kittest::Queryable;

use camcraft_app::commands::SetStock;
use camcraft_app::fixture;
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use crate::state::{CommandKind, FixtureLibDialog, State, TreeMenuTarget};

use super::fixture_library_dialog::window;
use super::fixture_menu::menu_rows;

fn with_stock() -> State {
    let mut state = State::new();
    let cmd = SetStock::new(&state.world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 }, Location::default());
    state.history.execute(&state.world, cmd.expect("stock"));
    state.doc_version += 1;
    state
}

fn dialog(state: State) -> Harness<'static, State> {
    Harness::builder().with_size(Vec2::new(900.0, 1000.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            window(ui.ctx(), st);
        },
        state,
    )
}

fn opening(state: &State, name: &str) -> Option<f64> {
    model::find_by_name(&state.world, name)
        .and_then(|e| fixture::def_of(&state.world, &e))
        .and_then(|d| d.vise)
        .map(|v| v.opening)
}

#[test]
fn the_menu_and_the_page_offer_add_built_in_vise() {
    let state = State::new();
    let rows = menu_rows(&state, &TreeMenuTarget::Fixtures("Setup2".into()));
    let row = rows.iter().find(|(l, _)| l == "Add built-in vise…").expect("menu row");
    assert!(matches!(&row.1, Some(CommandKind::BuiltinViseDialog(s)) if s == "Setup2"));

    let mut h = Harness::builder()
        .with_size(Vec2::new(600.0, 400.0))
        .build_ui_state(|ui, st: &mut State| super::fixtures_page::fixtures_section(ui, st, None), State::new());
    h.run();
    crate::egui_app::grammar_test_util::add_workholding(&mut h, "Add built-in vise…");
    h.run();
    assert!(matches!(h.state().pending.back(), Some(CommandKind::BuiltinViseDialog(s)) if s.is_empty()));
}

#[test]
fn the_dialog_places_a_fitted_vise_in_one_undoable_step() {
    let mut state = with_stock();
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    let mut h = dialog(state);
    h.run();
    for label in ["Add built-in vise", "3 in", "8 in", "100 mm", "200 mm", "Jaw height", "Max opening", "Place"] {
        // The kit window's title is both a window and a label node (#5958).
        assert!(h.query_all_by_label(label).next().is_some(), "the dialog shows {label}");
    }
    let Some(FixtureLibDialog::Vise(d)) = &h.state().fixture_lib else { panic!("vise dialog open") };
    assert_eq!(d.params.size, "150 mm", "a mm document starts on 150 mm");
    assert!(d.fit_stock, "fitting to the stock is the default");
    h.get_by_label("6 in").click();
    h.run();
    let Some(FixtureLibDialog::Vise(d)) = &h.state().fixture_lib else { panic!("still open") };
    assert_eq!(d.params.size, "6 in");
    h.get_by_label("Place").click();
    h.run();
    h.run();
    assert!(h.state().fixture_lib.is_none(), "placed and closed: {:?}", h.state().fixture_lib);
    assert_eq!(opening(h.state(), "Vise 6 in"), Some(40.0), "jaws open to the 40 mm stock");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(model::find_by_name(&st.world, "Vise 6 in").is_none(), "one undo takes the vise");
}

#[test]
fn a_vise_row_sets_its_opening_and_opens_to_the_stock() {
    let mut state = with_stock();
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    state.drain_actions();
    let Some(FixtureLibDialog::Vise(d)) = &state.fixture_lib else { panic!("open") };
    let cmd = super::fixture_vise_dialog::place_command(d);
    state.pending.push_back(cmd);
    state.drain_actions();
    let name = "Vise 150 mm";
    assert_eq!(opening(&state, name), Some(40.0));

    let mut h = Harness::builder().with_size(Vec2::new(600.0, 600.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            super::fixtures_page::fixtures_section(ui, st, None);
        },
        state,
    );
    h.run();
    assert!(h.query_by_label("Jaw opening").is_some(), "the row offers the opening");
    // Card grammar (R3, G7): the opening is typed; the field menu's Back to
    // automatic sends the vise back against the stock.
    crate::egui_app::grammar_test_util::type_into(&mut h, super::vise_card::JAW_OPENING, "90");
    assert_eq!(opening(h.state(), name), Some(90.0), "the typed opening lands through SetVise");
    assert!(h.query_by_label_contains("typed").is_some(), "the result line says it is typed");
    let params = camcraft_app::model::find_by_name(&h.state().world, name).and_then(|e| fixture::def_of(&h.state().world, &e)).and_then(|d| d.vise).expect("vise");
    h.state_mut().pending.push_back(CommandKind::SetVise { name: name.into(), params, from_stock: true });
    h.run();
    h.run();
    assert_eq!(opening(h.state(), name), Some(40.0), "back against the stock");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(opening(st, name), Some(90.0), "each edit is one undo");
    h.run();
    let shown = h.state().vise_opening.get(name).map(|d| d.value);
    assert_eq!(shown, Some(90.0), "the field follows the undo, never a stale draft");
}

/// Review of PR #802: two vise rows on one page each keep their own
/// jaw-opening draft. A value typed into the first row's field survives
/// the next frame (the second row no longer resets it), the first
/// "Set opening" lands it, and the second vise is untouched.
#[test]
fn two_vise_rows_keep_their_own_opening_drafts() {
    let mut state = with_stock();
    let six = camcraft_app::vise::size("6 in").map(camcraft_app::vise::ViseSize::half_open).expect("6 in");
    for y in [200.0, 400.0] {
        state.pending.push_back(CommandKind::InsertBuiltinVise {
            setup: None,
            params: six.clone(),
            fit_stock: false,
            pos: [0.0, y, 0.0],
            yaw_deg: 0.0,
        });
    }
    state.drain_actions();
    let (a, b) = ("Vise 6 in", "Vise 6 in (2)");
    let before_b = opening(&state, b).expect("the second vise is placed");
    assert!(opening(&state, a).is_some(), "the first vise is placed");

    let mut h = Harness::builder().with_size(Vec2::new(600.0, 900.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            super::fixtures_page::fixtures_section(ui, st, None);
        },
        state,
    );
    h.run();
    let topmost = |h: &Harness<'static, State>, label: &str| {
        h.query_all_by_label(label).map(|n| n.rect()).min_by(|p, q| p.top().total_cmp(&q.top())).expect(label)
    };
    let field_row = topmost(&h, "Jaw opening");
    let spin = h
        .query_all_by(|n| n.role() == egui::accesskit::Role::SpinButton)
        .map(|n| n.rect())
        .find(|r| (r.center().y - field_row.center().y).abs() < 12.0)
        .expect("the first row's opening field");
    h.query_all_by(|n| n.role() == egui::accesskit::Role::SpinButton)
        .find(|n| n.rect() == spin)
        .expect("spin")
        .click();
    h.run();
    h.query_all_by(|n| n.role() == egui::accesskit::Role::SpinButton)
        .find(|n| (n.rect().top() - spin.top()).abs() < 1.0)
        .expect("editing")
        .type_text("90");
    h.run();
    // Card grammar (G7): Enter lands the typed opening; no Set button.
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert_eq!(opening(h.state(), a), Some(90.0), "Enter lands the typed opening");
    assert_eq!(opening(h.state(), b), Some(before_b), "the second vise is untouched");
    h.state_mut().pending.push_back(CommandKind::DeleteFixture(a.to_owned()));
    h.run();
    h.run();
    assert!(!h.state().vise_opening.contains_key(a), "a deleted vise's draft retires with it");
    assert!(h.state().vise_opening.contains_key(b), "the other row keeps its own");
}

/// Owner test 22 Dec, point 4: the vise's own row raises the stock on
/// parallels ("Stock above the jaws", one InsertAccessory through the
/// parallels fit), and a Face whose cut reaches the jaw top says so.
#[test]
fn the_vise_row_raises_the_stock_and_a_deep_face_names_the_jaws() {
    use camcraft_app::operation::Height;
    let mut state = with_stock();
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    state.drain_actions();
    let Some(FixtureLibDialog::Vise(d)) = &state.fixture_lib else { panic!("open") };
    let cmd = super::fixture_vise_dialog::place_command(d);
    state.pending.push_back(cmd);
    state.drain_actions();
    let jaws = camcraft_app::vise_jaws::jaw_top_z(&state.world, None).expect("a vise");
    let words = |st: &State, z: f64| super::fixture_vise_raise::jaw_words(&st.world, None, Height::fixed(z));
    assert!(words(&state, jaws - 1.0).is_some_and(|w| w.contains("reaches the vise jaws")), "a cut under the jaw top is named");
    assert!(words(&state, jaws + 1.0).is_none(), "a cut over the jaws says nothing");
    let mut h = Harness::builder().with_size(Vec2::new(600.0, 700.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            super::fixtures_page::fixtures_section(ui, st, None);
        },
        state,
    );
    h.run();
    // The card grammar (G7): typing the height raises the stock on parallels.
    h.get_by_role_and_label(egui::accesskit::Role::SpinButton, super::vise_card::ABOVE).click();
    h.run();
    h.query_all_by(|n| n.is_focused()).next().expect("the field took the focus").type_text("5");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    let raised = camcraft_app::vise_jaws::jaw_top_z(&h.state().world, None).expect("a vise");
    let top = camcraft_app::model::stock_world_aabb_for(&h.state().world, None).expect("stock").max.z;
    assert!((top - raised - 5.0).abs() < 1e-6, "the stock top stands 5 mm over the jaws: top {top}, jaws {raised}");
    assert!(words(h.state(), top - 1.0).is_none(), "a 1 mm face stays over the jaws now");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world), "one undo step");
}
