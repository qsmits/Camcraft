//! #7017: the Browser footer gives the first setup steps. Properties has the
//! Setup home in their place (flow slice 7).
//! Gate map: covers ui::egui_app::first_steps, browser_pane (the footer).
//! Provenance: our own tests; no HSMWorks material involved.

use super::pane_fold::harness as blank;
use super::*;
use crate::egui_app::first_steps::{self, HEADING, STEPS};

#[test]
fn the_steps_are_the_four_setup_controls_in_order() {
    let names: Vec<&str> = STEPS.iter().map(|s| s.name).collect();
    assert_eq!(names, ["Machine", "Stock", "Origin (WCS)", "Tools"]);
    assert_eq!(first_steps::lines()[0], "1. Machine (choose the machine for the setup)");
    assert_eq!(first_steps::lines()[2], "3. Origin (WCS) (Setup ribbon, Origin)");
    assert!(STEPS.iter().all(|s| !s.control.is_empty()), "each step names its control");
}

#[test]
fn the_browser_draws_every_step_and_the_heading() {
    let h = blank();
    for line in first_steps::lines() {
        assert_eq!(h.query_all_by_label(line.as_str()).count(), 1, "the Browser draws {line}");
    }
    assert_eq!(h.query_all_by_label(HEADING).count(), 1, "and the heading");
}

#[test]
fn the_machine_step_has_a_button_that_opens_the_machines_window() {
    use crate::egui_app::first_steps::CHOOSE_MACHINE;
    let mut h = blank();
    assert_eq!(h.query_all_by_label(CHOOSE_MACHINE).count(), 1);
    assert!(h.state().state.machines_pane.window.is_none());
    h.query_all_by_label(CHOOSE_MACHINE).next().expect("a button").click();
    h.run_steps(3);
    assert!(h.state().state.machines_pane.window.is_some(), "the click opens the Machines window");
    assert!(h.state().state.pending.is_empty(), "opening a window queues no command");
}
