//! Flow slice 52f: the Agie wire road on the Setup home - the post that a
//! wire machine is offered and its mark, the quality that the native Agie
//! post asks for (one undo step, nothing shipped), the condition that another
//! wire machine asks for, and the wire that the qualities are not measured for.
//! Gate map: covers ui::egui_app::agie_ask, ui::egui_app::setup_home (checklist,
//! bodies, wire), ui::egui_app::panes::status_chips, ui::egui_app::pages_post.
//! Provenance: our own tests over the built-in wire machines; no vendor material.

use egui::accesskit::Role;

use super::super::setup_home_wire::{H, add_wire_contour, ctx, has, home_again};
use super::super::{CommandKind, Harness, Queryable, ShellUi, UiTarget, Vec2, frame};
use crate::egui_app::agie_ask::{self as ask, ASK, KEEP, NO_CONDITION, NOT_CHOSEN, OPEN_CONDITIONS, OTHER, SAVE_OWN};
use crate::egui_app::op_page::groups::Check;
use crate::egui_app::panes::status_chips;
use crate::egui_app::setup_home::checklist;
use crate::state::SetupPage;
use camcraft_app::posting::{self, agie};
use camcraft_app::schema::PostRef;

const AGIE: &str = "AGIECUT Classic 2S (template)";

/// A new document on the built-in `machine` (the default machine, mounted
/// without a question), its Setup home with every group open. `hand` picks a
/// post by hand before the mount.
fn home_on(machine: &str, hand: Option<&str>) -> H {
    let mut sh = ShellUi::blank();
    sh.state.session_prefs.library.default_machine = Some(posting::builtin_path(machine));
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1600.0)).with_pixels_per_point(1.0).build_ui_state(frame, sh);
    h.run_steps(3);
    h.state_mut().state.run(CommandKind::NewDocument);
    h.run_steps(3);
    if let Some(post) = hand {
        let st = &mut h.state_mut().state;
        st.run(CommandKind::ClearMachine);
        st.run(CommandKind::SelectPostNamed(post.into()));
        st.run(CommandKind::LoadBuiltinMachine(machine.into()));
    }
    let st = &mut h.state_mut().state;
    st.setup_groups.all = true;
    let name = camcraft_app::setup::active(&st.world).unwrap_or_default();
    crate::actions::target(st, UiTarget::SetupNode(name, SetupPage::Settings));
    h.run_steps(4);
    h
}

fn post(h: &H) -> PostRef {
    camcraft_app::setup_mount::post_of(&h.state().state.world, ctx(h).as_deref())
}

fn conditions(h: &H) -> Vec<camcraft_app::machine::Condition> {
    let m = camcraft_app::setup_mount::machine_of(&h.state().state.world, ctx(h).as_deref()).1;
    m.and_then(|m| m.edm).map(|e| e.conditions).unwrap_or_default()
}

fn click(h: &mut H, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(2);
    h.get_by_label(label).click();
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
}

/// (a) Before: a wire machine that names no post keeps Fanuc, and the chip,
/// the Machine group's mark and its offer say so - never a green mark. After:
/// the Agie machine takes its own post at the mount; over a post picked by
/// hand, the Setup home offers it and one click takes it.
#[test]
fn a_wire_machine_is_offered_a_wire_post_and_a_milling_post_is_never_ticked() {
    let h = home_on("Sodick ALC400G", None);
    let st = &h.state().state;
    assert_eq!(status_chips::texts(st)[2].0, "Fanuc - not for wire EDM");
    assert_eq!(checklist::machine(st, ctx(&h).as_deref()).0, Check::Issue, "a milling post on a wire machine is no tick");
    assert!(has(&h, "the current post serves a mill; switch to Generic ISO Wire EDM?"), "the Setup home offers the wire post");
    assert!(status_chips::post_offer_words(st).is_some_and(|w| w.contains("Generic ISO Wire EDM")), "the chip's hover names it");

    let h = home_on(AGIE, None);
    let st = &h.state().state;
    assert_eq!(post(&h), PostRef::Named(agie::POST.into()), "the mount takes the post the file names");
    assert_eq!(status_chips::texts(st)[2].0, agie::POST);
    assert_eq!(checklist::machine(st, ctx(&h).as_deref()).0, Check::Set);
    assert!(status_chips::post_offer_words(st).is_none());

    let mut h = home_on(AGIE, Some("Fanuc"));
    assert_eq!(post(&h), PostRef::Named("Fanuc".into()), "a hand pick stays at the mount");
    assert_eq!(checklist::machine(&h.state().state, ctx(&h).as_deref()).0, Check::Issue);
    let line = format!("the machine names {} as its post; switch to it?", agie::POST);
    assert!(has(&h, &line), "the Setup home offers the machine's post");
    // The button's own click action (accesskit): the Setup home stands under
    // other cards at this harness size; the shots test clicks it by pointer.
    h.get_by_label("Switch post").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Switch post").click_accesskit();
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    assert_eq!(post(&h), PostRef::Named(agie::POST.into()), "one click takes it: {}", *h.state().state.status);
    assert_eq!(checklist::machine(&h.state().state, ctx(&h).as_deref()).0, Check::Set);
}

/// (b) No quality on a native Agie setup: the ask in shop words, a dropdown of
/// the four qualities, the gap line and the road for another quality. A choice
/// writes the row to this document's machine as one undo step, and the
/// shipped file stays without one; then the "Save machine as" road is offered.
#[test]
fn a_native_agie_setup_asks_for_its_quality_and_one_undo_takes_it_back() {
    let mut h = home_on(AGIE, None);
    assert!(conditions(&h).is_empty());
    for line in [ASK, OTHER, ask::gap_line().as_str()] {
        assert!(has(&h, line), "the ask shows {line}");
    }
    assert!(!has(&h, KEEP) && !has(&h, NO_CONDITION));
    let done = h.state().state.history.done_len();
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(NOT_CHOSEN)).scroll_to_me();
    h.run_steps(2);
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(NOT_CHOSEN)).click();
    h.run_steps(2);
    let words = agie::quality_words(agie::Quality::Ccb030);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(words.as_str())).click();
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    assert_eq!(conditions(&h), [agie::condition_for(agie::Quality::Ccb030)], "{}", *h.state().state.status);
    assert_eq!(h.state().state.history.done_len(), done + 1, "one undo step");
    assert!(!has(&h, ASK) && has(&h, KEEP), "the ask is answered; the save is offered");
    let shipped = posting::builtin_machine_text(AGIE).expect("the shipped file");
    assert!(!shipped.contains("\"conditions\""), "nothing is written to the shipped file");

    click(&mut h, SAVE_OWN);
    let ed = h.state().state.machines_pane.editor.as_ref().expect("the Machines window's file editor");
    assert_eq!(ed.prompt, Some(crate::egui_app::machine_file_editor::Prompt::SaveAs), "at its Save As");
    let rows = ed.draft.value().pointer("/edm/conditions/0/id").and_then(serde_json::Value::as_str);
    assert_eq!(rows, Some("AGIE_QN2"), "the copy holds the quality");
    h.state_mut().state.machines_pane.editor = None;
    h.state_mut().state.machines_pane.window = None;

    h.state_mut().state.run(CommandKind::Undo);
    home_again(&mut h);
    assert!(conditions(&h).is_empty() && has(&h, ASK), "one undo takes the row back");
}

/// (b) Another wire machine without a condition asks for one, and its button
/// opens the machine editor. Before the click no editor is open.
#[test]
fn another_wire_machine_without_a_condition_opens_the_editor() {
    let mut h = home_on("G-EDM Wire EDM (template)", None);
    assert!(has(&h, NO_CONDITION) && !has(&h, ASK));
    assert!(h.state().state.machine_editor.is_none());
    click(&mut h, OPEN_CONDITIONS);
    assert!(h.state().state.machine_editor.is_some(), "the machine editor is open: {}", *h.state().state.status);
}

/// (c) A 0.30 mm wire on the native Agie post is named on the Wire Contour
/// page before Apply and Generate, by the rule that the job check refuses
/// on; the 0.25 mm wire has no line.
#[test]
fn a_wire_that_the_qualities_do_not_know_is_named() {
    let mut h = home_on(AGIE, None);
    // The quality first: a Wire Contour on the Agie needs its condition.
    let (path, m) = camcraft_app::setup_mount::machine_of(&h.state().state.world, ctx(&h).as_deref());
    let machine = agie::with_quality(&m.expect("a machine"), agie::Quality::Ccb030).expect("a wire machine");
    h.state_mut().state.run(CommandKind::EditMachineApply { path, machine: Box::new(machine) });
    let op = add_wire_contour(&mut h);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::AddTool { name: "EDM-W030".into(), tool: camcraft_app::wire_tools::wire_tool(0.30) });
    crate::actions::target(st, UiTarget::Operation(op));
    // The Tool group open, as a click on its header does.
    let sec = crate::egui_app::op_tabs::SEC_FEEDS;
    st.op_groups.show_only(camcraft_app::operation::OpType::WireContour, sec);
    st.op_tab = sec;
    h.run_steps(4);
    let line = ask::wire_line("EDM-W030", 0.30);
    assert!(!has(&h, &line) && !has(&h, &ask::wire_line("EDM-W025", 0.25)), "0.25 mm: no line");
    // The page's Tool dropdown writes the draft's tool.
    h.state_mut().state.op_ui.tool = "EDM-W030".into();
    h.run_steps(4);
    assert!(has(&h, &line), "the Tool group names the wire: {line}");
    assert!(!agie::wire_fits(0.30) && agie::wire_fits(0.25));
    assert_eq!(line, "The Agie post knows its qualities for a 0.25 mm wire only; EDM-W030 is 0.30 mm");
}
