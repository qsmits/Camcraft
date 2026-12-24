//! Flow slice 27: the Post window's "Ready to post" list. Four lines with a
//! mark and facts; a red line lists the Issues rows that hold it, with their
//! fix buttons; the footer line says what holds the post; Post is off while
//! the hold refuses, and on when the hold lets the program through.
//! Gate map: covers ui::egui_app::post_dialog, ui::egui_app::post_dialog_tabs, ui::egui_app::issues_card.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use solidcraft_ui_kit::CheckStatus;

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{H, make_stale, seeded};
use super::super::structural::painted;
use super::super::*;
use crate::egui_app::issues_card::rows::Fix;
use crate::egui_app::post_dialog::PostDialogTab;
use crate::egui_app::post_dialog_tabs::post_verdict::Verdict;
use crate::egui_app::post_dialog_tabs::readiness::{self, CHECKS, Line, MACHINE, OPERATIONS, WORK_ZERO};

fn open(h: &mut H) {
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run_steps(2);
    match h.state_mut().state.post_dialog.as_mut() {
        Some(d) => d.tab = PostDialogTab::Settings,
        None => panic!("the Post dialog is open"),
    }
    // The hold runs on the post job: give it the frames to answer.
    for _ in 0..40 {
        h.run_steps(2);
        let st = &h.state().state;
        if st.post_jobs.hold.reading().is_some_and(|r| r.stamp == st.post_stamp()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    h.run_steps(3);
}

fn texts(h: &H) -> Vec<String> {
    painted(h).into_iter().map(|(t, _)| t).collect()
}

fn starts(h: &H, t: &str) -> bool {
    texts(h).iter().any(|x| x.starts_with(t))
}

/// The Post button of the window: on or off.
fn post_on(h: &H) -> bool {
    let b = h.get_by_role_and_label(Role::Button, "Post\u{2026}");
    !b.accesskit_node().is_disabled()
}

/// The refused seed: the four subjects show, the Operations line is red
/// with the operation's row and its fix under it, the footer names the
/// operation that holds the post, and Post is off.
#[test]
fn a_refused_program_lists_its_holding_row_and_post_is_off() {
    let mut h = seeded();
    open(&mut h);
    for s in [OPERATIONS, CHECKS, MACHINE, WORK_ZERO] {
        assert!(starts(&h, s), "{s} in {:?}", texts(&h));
    }
    assert!(starts(&h, "Post is off: 1 operation holds it."), "{:?}", texts(&h));
    assert!(texts(&h).iter().any(|t| t.starts_with("Contour1")), "the row names the operation: {:?}", texts(&h));
    assert!(!post_on(&h), "Post is off while the hold refuses");
}

/// The corrected seed: no line is red, the footer says ready, Post is on.
#[test]
fn a_corrected_program_reads_ready_and_post_is_on() {
    let mut h = seeded();
    generate_shallow(&mut h);
    open(&mut h);
    assert!(starts(&h, "Ready to post"), "{:?}", texts(&h));
    assert!(!starts(&h, "Post is off"), "{:?}", texts(&h));
    assert!(post_on(&h), "Post is on when the hold lets it through");
}

/// A stale operation: the hold has not judged it, so Post is off and the
/// Operations line says it was not generated, with its Regenerate fix.
#[test]
fn a_stale_program_is_held_and_offers_its_regenerate() {
    let mut h = seeded();
    make_stale(&mut h);
    open(&mut h);
    assert!(starts(&h, "Post is off"), "{:?}", texts(&h));
    assert!(texts(&h).iter().any(|t| t.contains("not generated")), "{:?}", texts(&h));
    assert!(!post_on(&h));
    assert!(h.query_by_role_and_label(Role::Button, "Regenerate").is_some(), "the row's fix is in the window: {:?}", texts(&h));
}

/// A row's fix in the window runs as the card's does: the refused seed's
/// button opens Contour1.
#[test]
fn a_fix_button_in_the_window_opens_the_operation() {
    let mut h = seeded();
    open(&mut h);
    let held = readiness::lines(&h.state().state, None, &Verdict::Failed { problems: 1 }, &[]);
    let row = held.iter().flat_map(|l| l.rows.iter()).find(|r| r.operation() == Some("Contour1")).cloned();
    let Some(row) = row else { panic!("a row of Contour1 holds a line: {held:?}") };
    let label = row.fix.label();
    let Some(b) = h.query_all_by_role_and_label(Role::Button, label).last() else { panic!("{label} in {:?}", texts(&h)) };
    b.click();
    h.run_steps(4);
    assert_eq!(h.state().state.op_ui.name, "Contour1", "the fix opened the operation");
}

fn line(subject: &'static str, status: CheckStatus) -> Line {
    Line { subject, status, facts: String::new(), button: None, rows: Vec::new() }
}

/// The footer follows the hold, not the colours of the list.
#[test]
fn the_footer_line_follows_the_hold() {
    let green = [line(OPERATIONS, CheckStatus::Ok)];
    assert_eq!(readiness::footer_line(&green, &Verdict::Passed), (CheckStatus::Ok, "Ready to post.".to_owned()));
    assert_eq!(readiness::footer_line(&green, &Verdict::Checking).0, CheckStatus::Warning);
    let red = [line(MACHINE, CheckStatus::Error)];
    assert_eq!(readiness::footer_line(&red, &Verdict::Failed { problems: 1 }), (CheckStatus::Error, "Post is off: 1 line holds it.".to_owned()));
    assert!(readiness::holds(&Verdict::NotRun { ops: 1 }) && readiness::holds(&Verdict::Failed { problems: 2 }));
    for v in [Verdict::Passed, Verdict::Checking, Verdict::Unapplied, Verdict::Partial { checks: 1 }] {
        assert!(!readiness::holds(&v), "{v:?} leaves Post on: the hold decides alone");
    }
    assert_eq!(readiness::footer_line(&green, &Verdict::Partial { checks: 2 }).1, "Ready to post: 2 checks did not run.");
    let look = [line(CHECKS, CheckStatus::Warning), line(WORK_ZERO, CheckStatus::Warning), line(MACHINE, CheckStatus::Ok)];
    assert_eq!(
        readiness::footer_line(&look, &Verdict::Partial { checks: 1 }),
        (CheckStatus::Warning, "Ready to post: 1 check did not run. To look at: Checks, Work zero and tools.".to_owned()),
        "the footer counts what the list shows"
    );
    let three = [line(CHECKS, CheckStatus::Warning), line(WORK_ZERO, CheckStatus::Warning), line(MACHINE, CheckStatus::Warning)];
    assert_eq!(readiness::footer_line(&three, &Verdict::Partial { checks: 2 }).1, "Ready to post: 2 checks did not run. 3 lines above to look at.");
    assert_eq!(readiness::footer_line(&three, &Verdict::Passed).1, "Ready to post. 3 lines above to look at.", "it fits the footer");
}

/// The Checks fix asks the card to open at its Checks tab.
#[test]
fn the_checks_line_offers_the_checks_of_the_card() {
    let mut h = seeded();
    let st = &mut h.state_mut().state;
    let checks = st.check_rows();
    let lines = readiness::lines(st, None, &Verdict::Passed, &checks);
    let c = lines.iter().find(|l| l.subject == CHECKS).expect("a Checks line");
    if c.status != CheckStatus::Ok {
        assert_eq!(c.button.as_ref().map(|b| &b.1), Some(&Fix::ShowChecks), "{c:?}");
    } else {
        assert!(c.button.is_none(), "{c:?}");
    }
}

/// Walk of the join: a control that takes one setup in a program refuses the
/// job of two; the window says it and its button sets "One file per setup".
#[test]
fn a_program_of_two_setups_offers_one_file_per_setup() {
    use crate::egui_app::issues_card::rows::{IssueRow, Level};
    use crate::egui_app::post_dialog::PostDialogState;
    use camcraft_app::schema::BetweenSetups;
    for cause in [
        "The post refuses this program: one program requires one setup - choose One file per setup.",
        "post blocked - setup 'Setup2' posts with other post options (between setups) than the active setup 'Setup1' - post the setups one at a time",
    ] {
        let row = IssueRow { level: Level::Failed, cause: cause.to_owned(), fix: Fix::ChoosePost("Setup1".into()), op: None, say: Default::default() };
        let held = Line { rows: vec![row], ..line(MACHINE, CheckStatus::Error) };
        let dlg = PostDialogState::open(&State::new());
        assert_ne!(dlg.options.between_setups, BetweenSetups::FilePerSetup);
        let mut h = Harness::builder().with_size(Vec2::new(600.0, 200.0)).build_ui_state(
            move |ui, d: &mut PostDialogState| readiness::split_offer(ui, d, &held),
            dlg,
        );
        h.run();
        h.get_by_role_and_label(Role::Button, readiness::SPLIT).click();
        h.run_steps(3);
        assert_eq!(h.state().options.between_setups, BetweenSetups::FilePerSetup);
        assert!(h.query_by_role_and_label(Role::Button, readiness::SPLIT).is_none(), "the choice is made");
    }
}

/// The LinuxCNC post refuses a machine that states no safe Z and names its row
/// Retract as a way out: the button lands there, in the window that is open.
#[test]
fn a_refusal_that_names_the_retract_of_the_post_lands_on_its_row() {
    use crate::egui_app::post_dialog_tabs::retract_row::ROW;
    let mut h = seeded();
    for c in [CommandKind::CreateSetup { name: None, datum_from: None }, CommandKind::LoadBuiltinMachine("LinuxCNC 3-axis".to_owned())] {
        h.state_mut().state.pending.push_back(c);
        h.run_steps(10);
    }
    generate_shallow(&mut h);
    open(&mut h);
    let all = texts(&h).join(" | ");
    assert!(all.contains("The post script says: \"machine LinuxCNC 3-axis does not state its safe Z retract"), "{all}");
    for word in ["script message", "post blocked", "warning(s)"] {
        assert!(!all.contains(word), "{word}: {all}");
    }
    assert!(h.query_by_role_and_label(Role::Button, "Choose post").is_none(), "{all}");
    h.get_by_role_and_label(Role::Button, "Set Retract").click();
    h.run_steps(6);
    assert!(h.state().state.post_dialog.is_some(), "the window stays open");
    let row = h.query_all_by_label(ROW).last().map(|n| n.rect()).expect("the row of the post");
    assert!(crate::egui_app::layout::field_mark::drawn().is_some_and(|l| l == ROW), "the row is marked: {row:?}");
}
