//! D30 (flow v2 4.2a): a kind that the machine of the active setup cannot run
//! is in the command search and in the Operations menu with what it needs. A
//! click asks where it goes; Cancel changes nothing; the answer is one step.
//! Gate map: covers ui::op_elsewhere, ui::egui_app::machines_window::pick, ui::egui_app::machine_mode_prompt.
//! Provenance: our own tests over our own egui shell.

use camcraft_app::machine::Kind;
use camcraft_app::operation::{KindInfo, OpType};
use camcraft_app::{model, setup, setup_mount};

use super::*;
use crate::egui_app::machines_window::pick::CREATE;

const NEW_SETUP: &str = "New setup on another machine\u{2026}";

type H = Harness<'static, ShellUi>;

fn press(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(4);
}

/// Pick the search row of `kind` with a click.
fn pick(h: &mut H, kind: OpType) {
    let k = &KindInfo::ALL[kind.ordinal()];
    search_for(h, k.caption);
    let need = crate::op_elsewhere::need(&h.state().state, kind.ordinal()).expect("it needs another machine");
    let row = h
        .get_all_by_role_and_label(Role::Button, k.caption)
        .find(|n| n.accesskit_node().description().is_some_and(|d| d.contains(&need)))
        .map(|n| n.rect().center());
    let at = row.unwrap_or_else(|| panic!("the row of {} says \"{need}\"", k.caption));
    super::machines_pane::click_steps(h, at);
}

/// Select the machine `name` in the open Machines window, its group open.
fn choose(h: &mut H, name: &str) {
    let state = &mut h.state_mut().state;
    let list = state.machines_pane.list.clone().expect("the catalogue");
    let at = list.iter().position(|e| e.name == name).expect("a shipped machine");
    let view = crate::egui_app::machines_window::rows::view(state);
    assert!(view.row(at).is_some(), "the window lists {name}");
    state.machines_pane.selected = Some(at);
    h.run_steps(3);
    assert_eq!(h.state().state.machines_pane.selected, Some(at), "its group is open, so the row can be picked");
}

fn ops_of(state: &State, name: &str) -> Vec<String> {
    setup::operation_order(&state.world)
        .into_iter()
        .filter(|(_, e)| model::operation_of(&state.world, e).is_some_and(|op| op.setup.as_deref() == Some(name)))
        .map(|(n, _)| n)
        .collect()
}

#[test]
fn the_search_lists_every_kind_and_says_what_a_foreign_one_needs() {
    let h = shell();
    let state = &h.state().state;
    for (i, k) in KindInfo::ALL.iter().enumerate() {
        let hits = panes::search_hits(state, k.label);
        let hit = hits.iter().find(|x| x.cmd == Cmd::Create(i)).unwrap_or_else(|| panic!("{} is found", k.label));
        if k.admits(Kind::Mill) {
            assert!(!hit.path.starts_with("needs"), "{}: {}", k.label, hit.path);
        } else {
            assert!(hit.live, "{}: no dead row", k.label);
            assert!(hit.path.starts_with("needs a "), "{}: {}", k.label, hit.path);
        }
    }
}

#[test]
fn a_wire_cut_from_a_mill_gets_its_own_setup_in_one_step() {
    let mut h = shell();
    rack(&mut h.state_mut().state, &["EDM-W025"]);
    let before = h.state().state.history.done_len();
    let names = setup::names(&h.state().state.world);
    pick(&mut h, OpType::WireContour);
    h.get_by_label("Wire Contour needs a wire EDM machine");
    press(&mut h, "Cancel");
    assert!(h.state().state.machines_pane.elsewhere.is_none());
    assert_eq!((h.state().state.history.done_len(), setup::names(&h.state().state.world)), (before, names.clone()), "Cancel changes nothing");

    pick(&mut h, OpType::WireContour);
    press(&mut h, NEW_SETUP);
    let state = &mut h.state_mut().state;
    let view = crate::egui_app::machines_window::rows::view(state);
    let list = state.machines_pane.list.clone().expect("the catalogue");
    let shown: Vec<_> = view.groups.iter().flat_map(|g| g.rows.iter().map(|r| list[r.index].kind)).collect();
    assert!(!shown.is_empty() && shown.iter().all(|k| *k == Some(Kind::WireEdm)), "only machines that run it: {shown:?}");
    choose(&mut h, "Sodick ALC400G");
    press(&mut h, CREATE);
    let state = &h.state().state;
    let made = setup::active(&state.world).expect("the new setup is active");
    assert!(!names.contains(&made));
    assert_eq!(setup_mount::kind_of_setup(&state.world, Some(&made)), Kind::WireEdm);
    assert_eq!(ops_of(state, &made).len(), 1, "the operation is in it: {}", *state.status);
    assert!(state.status.contains("its stock is a copy of the raw block of"), "what it could not take over is said: {}", *state.status);
    assert!(state.machines_pane.window.is_none() && state.machines_pane.pick.is_none(), "the window closed");
    h.state_mut().state.run(CommandKind::Undo);
    assert_eq!(setup::names(&h.state().state.world), names, "one undo takes the whole answer back");
    assert_eq!(h.state().state.history.done_len(), before);
}

#[test]
fn a_setup_that_can_run_it_is_the_first_answer() {
    let mut h = shell();
    let state = &mut h.state_mut().state;
    state.run(CommandKind::CreateSetup { name: None, datum_from: None });
    state.run(CommandKind::CreateSetup { name: None, datum_from: Some("Setup1".into()) });
    state.run(CommandKind::LoadBuiltinMachine("Sodick ALC400G".into()));
    state.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    rack(state, &["EDM-W025"]);
    h.run_steps(3);
    pick(&mut h, OpType::WireContour);
    press(&mut h, "Add to Setup2");
    let state = &h.state().state;
    assert_eq!(setup::active(&state.world).as_deref(), Some("Setup2"));
    assert_eq!(ops_of(state, "Setup2").len(), 1, "{}", *state.status);
    assert_eq!(setup::names(&state.world).len(), 2, "no new setup");
}

/// Without a turning tool the setup is made, and the place that gives it one
/// opens, as the ribbon's own button does.
#[test]
fn a_kind_without_a_tool_makes_the_setup_and_opens_the_tools() {
    let mut h = shell();
    pick(&mut h, OpType::Facing);
    press(&mut h, NEW_SETUP);
    choose(&mut h, "Lathe");
    let on = h.query_by_role_and_label(Role::Button, CREATE).expect("the button");
    assert!(!on.accesskit_node().is_disabled());
    press(&mut h, CREATE);
    let state = &h.state().state;
    let made = setup::active(&state.world).expect("a setup");
    assert_eq!(setup_mount::kind_of_setup(&state.world, Some(&made)), Kind::Lathe);
    assert!(ops_of(state, &made).is_empty());
    assert!(state.status.contains("created on") && state.status.contains("cannot add"), "{}", *state.status);
    assert!(state.tool_library.is_some(), "the tool library is open");
}

/// Closing the window without an answer leaves no pick behind: the next
/// "Use for" is again for the setup.
#[test]
fn escape_in_the_machines_window_drops_the_pick() {
    let mut h = shell();
    let before = h.state().state.history.done_len();
    pick(&mut h, OpType::WireContour);
    press(&mut h, NEW_SETUP);
    assert!(h.state().state.machines_pane.pick.is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    let p = &h.state().state.machines_pane;
    assert!(p.window.is_none() && p.pick.is_none());
    assert_eq!(h.state().state.history.done_len(), before);
}
