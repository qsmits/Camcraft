//! Flow slice 29 (flow v1 2.9, flow v2 3.7 and 10.2, D28, D29): while a
//! simulation runs, the Properties card is the Simulation card. Its band
//! says Playing or Paused with the operation and the time, its Program
//! table has one row for each run (a click puts the playhead at its start),
//! its Checks lines never say "passed" for a check that did not run, and it
//! says what the machine does not simulate. Esc and "Close simulation"
//! close the simulation as the ribbon's toggle does, and the page of the
//! selection comes back; Esc in an open window closes the window first.
//! Read back through AccessKit: labels and state, no pixels.
//! Gate map: covers ui::egui_app::sim_card (draw, rows, esc).
//! Provenance: our own tests over our own card.

use super::*;

use camcraft_app::machine::Kind;
use solidcraft_ui_kit::CheckStatus;

use crate::egui_app::issues_card::checks::{Check, CheckRow, Verdict};
use crate::egui_app::playback_card::tools::NO_TOOLS;
use crate::egui_app::sim_card::{self, CLOSE, ProgramRow};

/// Keep the three-operation script of the parent tests as the frame's script.
fn keep_three(st: &mut crate::state::State) {
    st.sim_script_cache = Some((st.doc_version, std::sync::Arc::new(three())));
}

/// The card alone, in a Properties-sized room, on the three-operation script.
fn card(t: f64, playing: bool) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::seeded();
    sh.state.sim = Some(Sim { t, playing, speed: 1.0 });
    keep_three(&mut sh.state);
    let mut h = Harness::builder().with_size(Vec2::new(360.0, 760.0)).build_ui_state(
        |ui, sh: &mut ShellUi| {
            let pal = crate::egui_app::theme::current();
            sim_card::draw(ui, &mut sh.state, &pal);
        },
        sh,
    );
    h.run_steps(3);
    h
}

fn rows() -> Vec<ProgramRow> {
    let sc = three();
    sim_card::rows_of(&sc, &OpStarts::of(&sc), &NO_TOOLS)
}

#[test]
fn the_program_has_one_row_for_each_run_with_its_time() {
    let sc = three();
    let rows = rows();
    let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, OPS, "one row for each operation, in program order");
    let s = OpStarts::of(&sc);
    for (r, (_, start)) in rows.iter().zip(s.as_slice()) {
        assert!((r.start - start).abs() < 1e-12, "{r:?} starts where its operation starts");
    }
    assert!((rows[2].end - sc.total).abs() < 1e-12, "the last row ends at the program's end");
    assert!((rows[0].end - rows[1].start).abs() < 1e-12, "a row ends where the next starts");
    assert!(rows.iter().all(|r| r.tool == "-"), "no tool known: the Tool cell says so");
    assert_eq!(sim_card::row_at(&rows, 0.0), Some(0));
    assert_eq!(sim_card::row_at(&rows, rows[1].start), Some(1), "a playhead on a start is in that run");
    assert_eq!(sim_card::row_at(&rows, sc.total + 5.0), Some(2), "past the end: the last run");
    assert_eq!(sim_card::row_at(&[], 1.0), None);
    assert_eq!(sim_card::row_at(&rows, f64::NAN), Some(2), "a broken playhead reads as the end");
}

#[test]
fn the_band_says_playing_or_paused_with_the_operation_and_the_time() {
    let total = 190.0;
    assert_eq!(sim_card::band_text(true, false, Some("Contour2"), 52.0, total), "Playing \u{b7} Contour2 \u{b7} 0:52 of 3:10");
    assert_eq!(sim_card::band_text(false, false, Some("Contour2"), 52.0, total), "Paused \u{b7} Contour2 \u{b7} 0:52 of 3:10");
    assert!(sim_card::band_text(true, true, Some("Face1"), 0.0, total).starts_with("Waiting \u{b7} "), "held by the stock calculation");
    assert_eq!(sim_card::band_text(true, false, None, 0.0, 0.0), "Nothing to run");
    assert_eq!(sim_card::header_text(190.0, 3), "3:10 in 3 operations");
    assert_eq!(sim_card::header_text(5.0, 1), "0:05 in 1 operation");
}

#[test]
fn simulate_shows_the_card_with_the_band_and_one_row_for_each_operation() {
    let rows = rows();
    let t = rows[1].start + 0.25 * (rows[1].end - rows[1].start);
    let h = card(t, false);
    let band = sim_card::band_text(false, false, Some(OPS[1]), t, three().total);
    assert!(h.query_by_label(&band).is_some(), "the band reads {band:?}");
    assert!(h.query_by_label(&sim_card::header_text(three().total, 3)).is_some(), "the header gives the time and the count");
    for op in OPS {
        assert!(h.query_all_by_label(op).next().is_some(), "a row for {op}");
    }
    assert!(h.query_by_role_and_label(Role::Button, CLOSE).is_some(), "the accent button at the foot");
}

#[test]
fn a_click_on_a_row_moves_the_playhead_to_the_start_of_its_operation() {
    let rows = rows();
    let mut h = card(0.0, true);
    let done = h.state().state.history.done_len();
    h.query_all_by_label(OPS[2]).next().expect("the Pocket3 row").click();
    h.run_steps(3);
    let sim = h.state().state.sim.expect("still simulating");
    assert!((sim.t - rows[2].start).abs() < 1e-9, "the playhead is at Pocket3's start: {} vs {}", sim.t, rows[2].start);
    assert!(!sim.playing, "it waits there, as an op step does");
    assert_eq!(h.state().state.history.done_len(), done, "a jump is no command");
}

#[test]
fn a_still_frame_builds_no_rows_again() {
    let mut h = card(0.0, false);
    let built = h.state().state.sim_readout_cache.program.built;
    assert_eq!(built, 1, "the rows are built one time for the script");
    h.run_steps(5);
    assert_eq!(h.state().state.sim_readout_cache.program.built, built, "a still frame builds nothing");
    keep_three(&mut h.state_mut().state);
    h.run_steps(2);
    assert_eq!(h.state().state.sim_readout_cache.program.built, built + 1, "a new script builds the rows one time");
}

#[test]
fn a_check_line_never_says_passed_for_a_check_that_did_not_run() {
    let row = |verdict| CheckRow { check: Check::Collision, verdict, cause: "No operation has a current toolpath.".to_owned() };
    for (verdict, status) in [
        (Verdict::Passed, CheckStatus::Ok),
        (Verdict::Failed, CheckStatus::Error),
        (Verdict::DidNotRun, CheckStatus::Warning),
        (Verdict::Partial, CheckStatus::Warning),
    ] {
        let (line, got) = sim_card::check_line(&row(verdict));
        assert_eq!(got, status, "{verdict:?}");
        assert!(line.starts_with(&format!("Collision: {} \u{b7} ", verdict.word())), "{line}");
        assert_eq!(line.contains("passed"), verdict == Verdict::Passed, "{line}");
    }
}

#[test]
fn the_card_lists_the_three_checks_with_their_words() {
    let mut h = card(0.0, false);
    let checks = h.state_mut().state.check_rows();
    assert_eq!(checks.len(), 3, "collision, machine travel, fixture");
    for row in &checks {
        let (line, _) = sim_card::check_line(row);
        assert!(h.query_by_label(&line).is_some(), "the card says {line:?}");
        if row.verdict != Verdict::Passed {
            let lie = format!("{}: passed", row.check.title());
            assert!(h.query_all_by_label_contains(&lie).next().is_none(), "{lie:?} for a check that {}", row.verdict.word());
        }
    }
}

#[test]
fn the_stock_lines_are_short_and_never_repeat_the_strip() {
    use camcraft_app::stock_play::Precalc;
    assert_eq!(sim_card::stock_line(&Precalc::Off), None);
    assert_eq!(sim_card::stock_line(&Precalc::Running { done: 1, total: 4 }).as_deref(), Some("Stock removal: 25% calculated"));
    let stopped = sim_card::stock_line(&Precalc::Incomplete { done: 3, total: 4, why: "budget".into() }).unwrap_or_default();
    assert_eq!(stopped, "Stock removal incomplete at 75%: budget");
    for p in [Precalc::Running { done: 1, total: 4 }, Precalc::Incomplete { done: 3, total: 4, why: "budget".into() }] {
        assert_ne!(sim_card::stock_line(&p), crate::play_precalc::precalc_readout(&p), "the card does not repeat the strip");
    }
    assert_ne!(sim_card::HIDDEN, crate::play_precalc::STOCK_HIDDEN_NOTE);
}

#[test]
fn a_machine_without_stock_simulation_says_what_is_missing() {
    assert_eq!(sim_card::missing_line(Kind::Mill, None), None, "a mill simulates the stock");
    let wire = sim_card::missing_line(Kind::WireEdm, None).expect("a wire EDM says so");
    assert!(wire.contains("wire EDM") && wire.contains("program and the checks"), "{wire}");
    let refused = sim_card::missing_line(Kind::Mill, Some("a 5 axis program")).expect("a refusal says so");
    assert!(refused.contains("not shown: a 5 axis program"), "{refused}");
    let mut sh = card(0.0, false);
    sh.state_mut().state.field_view = Some(Err("a 5 axis program".to_owned()));
    sh.run_steps(2);
    assert!(sh.query_by_label(&refused).is_some(), "the card opens with what exists and one line says what is missing");
    assert!(sh.query_by_role_and_label(Role::Button, CLOSE).is_some(), "the card is still there");
}

#[test]
fn close_simulation_and_esc_close_it_and_the_page_comes_back() {
    let mut h = armed(Vec2::new(1366.0, 768.0));
    let target = h.state().state.pane_target();
    assert!(h.query_by_role_and_label(Role::Button, CLOSE).is_some(), "Properties shows the Simulation card");
    h.key_press(egui::Key::Escape);
    h.step();
    h.run_steps(2);
    assert!(h.state().state.sim.is_none(), "Esc closes the simulation");
    assert!(h.query_by_role_and_label(Role::Button, CLOSE).is_none(), "the card is gone");
    assert_eq!(h.state().state.pane_target(), target, "the page of the selection comes back");
    h.state_mut().state.sim = Some(Sim::new());
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, CLOSE).click();
    h.run_steps(3);
    assert!(h.state().state.sim.is_none(), "the accent button closes it too");
}

#[test]
fn esc_in_an_open_window_closes_the_window_and_not_the_simulation() {
    let mut h = armed(Vec2::new(1366.0, 768.0));
    h.state_mut().state.tips_open = true;
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.step();
    h.run_steps(2);
    assert!(!h.state().state.tips_open, "Esc closes the window");
    assert!(h.state().state.sim.is_some(), "the simulation stays");
    h.key_press(egui::Key::Escape);
    h.step();
    h.run_steps(2);
    assert!(h.state().state.sim.is_none(), "the next Esc closes the simulation");
}

/// With two setups the card names the setup that plays with its operation, and
/// says in shop words that this view does not cut the stock.
#[test]
fn the_card_names_the_setup_that_plays() {
    let mut sh = ShellUi::seeded();
    sh.state = crate::play_setup::tests::turned_job();
    sh.state.sim = Some(Sim { t: 0.0, playing: false, speed: 1.0 });
    let mut h = Harness::builder().with_size(Vec2::new(360.0, 760.0)).build_ui_state(
        |ui, sh: &mut ShellUi| {
            let pal = crate::egui_app::theme::current();
            sim_card::draw(ui, &mut sh.state, &pal);
        },
        sh,
    );
    h.run_steps(3);
    assert!(h.query_by_label("Setup1 \u{b7} Face1").is_some(), "the playing setup, not the active one");
    assert!(h.query_by_label_contains("the raw block of Setup1, without its cuts").is_some());
    assert!(h.query_by_label("The stock follows the playhead.").is_none(), "it does not, with two setups");
    let end = crate::egui_app::shell::cached_script(&mut h.state_mut().state).total;
    h.state_mut().state.sim = Some(Sim { t: end, playing: false, speed: 1.0 });
    h.run_steps(3);
    assert!(h.query_by_label("Setup2 \u{b7} Face2").is_some());
    assert!(h.query_by_label("Setup2: calculating what Setup1 leaves").is_some(), "nobody measured it yet");
    crate::incoming_view::refresh(&mut h.state_mut().state);
    h.run_steps(3);
    assert!(h.query_by_label_contains("CamCraft does not show the cuts of Setup2 yet").is_some());
}
