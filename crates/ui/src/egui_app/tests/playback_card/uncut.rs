//! #8226: when the full-program picture is refused the fallback says so, although
//! the operations of Setup2 use what Setup1 leaves behind. The playback card,
//! and the line over the view say so; a program of one
//! setup, a setup on its own stock, a judged sheet and a hidden stock do not
//! say what is not true for them.
//! Behaviour only: labels, no positions or colours.
//! Gate map: covers ui::play_precalc (uncut_stock_note), ui::egui_app::playback_card (draw), ui::egui_app::setup_stock_pick.
//! Provenance: our own tests over our own playback card and setup page.

use super::*;

use camcraft_app::commands::{AlignPartToSetup, DeleteOperation, DeleteSetup, GenerateOperation};
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};

use crate::egui_app::suites::setup_stock_tests::two_setups;
use crate::state::State;

/// The words on the card, the line over the view, and the setup's stock row.
const CARD: &str = "Uncut stock shown (display only)";
const LINE: &str = "The simulation shows the uncut stock, for display only";
const CARRIED: &str = "the operations of Setup2 use what Setup1 leaves behind";

fn regenerate(state: &mut State, op: &str) {
    let cmd = GenerateOperation::new(&state.world, op).expect("generate");
    state.history.execute(&state.world, cmd);
    state.doc_version += 1;
}

/// Setup2 turned over X, so it takes what Setup1 leaves behind.
fn turned_over() -> State {
    let mut state = two_setups();
    let flip = AlignPartToSetup::preset(&state.world, "Setup2", AlignPreset::FlipX).expect("flip");
    state.history.execute(&state.world, flip);
    regenerate(&mut state, "Face2");
    assert_eq!(setup_stock::effective(&state.world, "Setup2"), Some(StockSource::FromPrevious));
    assert_eq!(setup_stock::carry_refusal(&state.world, "Setup2"), None);
    state
}

/// The whole shell on `state` with the simulation armed: the viewport pass's
/// own call asks for the picture, then the shell draws.
fn playing(state: State) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    sh.state = state;
    // Visibility follows the setup under the playhead. Stop in Setup2.
    let t = crate::egui_app::shell::sim_script(&sh.state).total;
    sh.state.sim = Some(Sim { t, playing: false, speed: 1.0 });
    crate::actions::ensure_field_view(&mut sh.state);
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, STOP).is_some(), "the playback card is on screen");
    h
}

fn says(h: &Harness<'static, ShellUi>, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

#[test]
fn the_playback_of_a_carried_setup_says_that_the_stock_is_shown_uncut() {
    let mut h = playing(turned_over());
    assert!(matches!(h.state().state.field_view, Some(Err(_))), "the picture is refused");
    assert!(says(&h, CARD), "the card says it");
    assert!(says(&h, LINE), "the line over the view says it");
    assert!(says(&h, CARRIED), "and which stock the operations use");
    // The hidden stock has its own line: no block is drawn to speak of.
    let st = &mut h.state_mut().state;
    let stock = camcraft_app::setup::stock_entity_name(&st.world, Some("Setup2"));
    st.hidden_stocks.push(stock);
    h.run_steps(2);
    assert!(says(&h, crate::play_precalc::STOCK_HIDDEN_NOTE));
    assert!(!says(&h, CARD) && !says(&h, LINE), "no uncut block is on screen");
}

/// With the timeline available at the first picture, the viewport can
/// cut Setup2 on what Setup1 left (play_setup_tests checks the cuts).
#[test]
fn the_playback_that_cuts_the_carried_stock_is_not_called_uncut() {
    let mut state = turned_over();
    let _ = crate::egui_app::shell::cached_script(&mut state);
    let h = playing(state);
    assert!(crate::play_setup::removal_carries(&h.state().state));
    assert!(!says(&h, CARD) && !says(&h, LINE));
}

#[test]
fn a_judged_sheet_is_not_called_uncut() {
    let mut state = turned_over();
    crate::actions::toggle_deviate(&mut state);
    assert!(state.program_sim.is_some(), "the sheet stands: {}", *state.status);
    let h = playing(state);
    assert!(matches!(h.state().state.field_view, Some(Err(_))), "the picture is refused");
    assert!(!says(&h, CARD) && !says(&h, LINE), "the sheet is the stock after the program");
}

/// The same document with Setup1 only.
fn one_setup() -> State {
    let mut state = two_setups();
    let op = DeleteOperation::new(&state.world, "Face2").expect("delete Face2");
    state.history.execute(&state.world, op);
    let setup = DeleteSetup::new(&state.world, "Setup2").expect("delete Setup2");
    state.history.execute(&state.world, setup);
    state.doc_version += 1;
    assert_eq!(camcraft_app::setup::names(&state.world), ["Setup1"]);
    state
}

#[test]
fn a_program_of_one_setup_does_not_say_it() {
    let h = playing(one_setup());
    assert!(!matches!(h.state().state.field_view, Some(Err(_))), "the picture is not refused: {}", *h.state().state.status);
    assert!(!says(&h, CARD) && !says(&h, LINE));
    // Another refusal (here no program) is not a program of several setups.
    let h = playing(State::new());
    assert!(matches!(h.state().state.field_view, Some(Err(_))), "refused");
    assert!(!says(&h, CARD) && !says(&h, LINE));
}

/// Two setups in one hold, each on its own stock: the picture is uncut too,
/// but no operation uses a carried stock.
#[test]
fn a_setup_on_its_own_stock_is_not_said_to_use_a_carried_one() {
    let h = playing(two_setups());
    assert!(says(&h, CARD) && says(&h, LINE), "the block is uncut");
    assert!(!says(&h, "leaves behind"), "Setup2 starts from its own stock");
}

/// Setup3 on its own blank takes nothing over: no line names another setup's stock.
#[test]
fn a_setup_on_its_own_blank_names_no_source() {
    use camcraft_app::commands::{CreateSetup, SetSetupStockSource};
    let mut state = turned_over();
    let added = CreateSetup::new(&state.world, None, Some("Setup2")).expect("Setup3");
    state.history.execute(&state.world, added);
    if setup_stock::effective(&state.world, "Setup3") != Some(StockSource::Own) {
        let own = SetSetupStockSource::new(&state.world, "Setup3", StockSource::Own).expect("own");
        state.history.execute(&state.world, own);
    }
    state.doc_version += 1;
    assert_eq!(crate::stock_as_left::carried_note(&state, Some("Setup3")), None);
    assert!(crate::stock_as_left::carried_note(&state, Some("Setup2")).is_some_and(|n| n.contains("left by Setup1")));
}
