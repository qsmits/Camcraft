//! D30 (flow v2 4.2a): a kind that the machine of the active setup cannot run
//! is in the command search and in the Operations menu with what it needs. A
//! click asks where it goes; Cancel changes nothing; the answer is one step.
//! D31: a machine that leaves operations unfit asks first and deletes nothing.
//! Gate map: covers ui::op_elsewhere, ui::egui_app::machines_window::pick, ui::egui_app::machine_mode_prompt, ui::machine_modes.
//! Provenance: our own tests over our own egui shell.

use camcraft_app::machine::Kind;
use camcraft_app::operation::{KindInfo, OpType};
use camcraft_app::{model, setup, setup_mount};

use super::*;
use crate::egui_app::issues_card::rows;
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
    assert!(state.status.contains("Its stock is the raw block: the cuts of"), "what it could not take over is said: {}", *state.status);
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
    assert!(state.status.contains("created on") && state.status.contains("Choose a tool for the new"), "{}", *state.status);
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

/// The operation as the document has it, without the setup that it stands in.
fn cut(state: &State, name: &str) -> camcraft_app::schema::Operation {
    let e = model::find_by_name(&state.world, name).expect("the operation is still there");
    let op = model::operation_of(&state.world, &e).expect("an operation");
    camcraft_app::schema::Operation { setup: None, ..op }
}

fn word(state: &State, name: &str) -> &'static str {
    let e = model::find_by_name(&state.world, name).expect("the operation");
    crate::operation_state::OperationState::of(&state.world, &e).word.text()
}

/// The machine of its setup cannot run the operation. (The seed's own shank
/// contact holds it too, so the word alone does not tell.)
fn misfit(state: &State, name: &str) -> bool {
    let e = model::find_by_name(&state.world, name).expect("the operation");
    crate::operation_state::OperationState::of(&state.world, &e).misfit
}

fn row_of(state: &State, name: &str) -> Option<rows::IssueRow> {
    rows::collect(state).into_iter().find(|r| r.operation() == Some(name) && r.say.stops)
}

/// Setup1 has a cut, and the user takes a lathe for it in the Machines window.
fn lathe_for_setup1() -> H {
    let mut h = shell();
    h.state_mut().state.run(CommandKind::CreateSetup { name: None, datum_from: None });
    h.state_mut().state.run(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    h.state_mut().state.open_machines_window("Setup1");
    h.run_steps(3);
    let at = h.get_by_role_and_label(Role::Tab, "Library").rect().center();
    super::machines_pane::click_steps(&mut h, at);
    crate::egui_app::machines_window::library::show(&mut h.state_mut().state);
    let state = &mut h.state_mut().state;
    let list = state.machines_pane.list.clone().expect("the catalogue");
    state.machines_pane.selected = list.iter().position(|e| e.name == "Lathe");
    state.machines_pane.browse.show_all();
    for slot in 0..crate::egui_app::machines_window::rows::GROUPS.len() {
        state.machines_pane.browse.set_open(slot, true);
    }
    h.run_steps(3);
    press(&mut h, "Use for Setup1");
    h
}

#[test]
fn a_new_machine_asks_first_and_deletes_nothing() {
    let mut h = lathe_for_setup1();
    let state = &h.state().state;
    let steps = state.history.done_len();
    let before = cut(state, "Contour1");
    assert_eq!(setup_mount::kind_of_setup(&state.world, Some("Setup1")), Kind::Mill, "nothing before the answer");
    h.get_by_label("1 operation does not fit this machine: Contour1");
    press(&mut h, "Change");
    let state = &h.state().state;
    assert_eq!(setup_mount::kind_of_setup(&state.world, Some("Setup1")), Kind::Lathe);
    assert_eq!(state.history.done_len(), steps + 1, "one undo step");
    assert_eq!(cut(state, "Contour1"), before, "the operation stays, with each value");
    assert!(misfit(state, "Contour1"));
    assert_eq!(word(state, "Contour1"), "Refused");
    let row = row_of(state, "Contour1").expect("its Issues row stops the post");
    assert_eq!(row.title(), "Contour1: a lathe cannot run it.");
    assert_eq!(row.fix.label(), "Move to another setup\u{2026}");
    let refused = camcraft_app::posting::post_setup_unwritten(&state.world).expect_err("the post holds it");
    assert!(refused.contains("Contour1") && refused.contains("turning"), "{refused}");

    // A change back clears the cause: nothing was lost.
    h.state_mut().state.run(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    let state = &h.state().state;
    assert_eq!(cut(state, "Contour1"), before);
    assert!(!misfit(state, "Contour1"), "the machine runs it");
}

#[test]
fn a_machine_that_runs_everything_is_not_asked_about() {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.drain_actions();
    let haas = camcraft_app::machine::library::MachineSource::Builtin("Haas DM-1");
    crate::machine_modes::mount_chosen(&mut state, haas);
    assert!(state.mode_prompt.is_none(), "{:?}", state.mode_prompt);
    state.drain_actions();
    assert_eq!(setup_mount::machine_of(&state.world, None).0, camcraft_app::posting::builtin_path("Haas DM-1"));
}

#[test]
fn move_to_another_setup_takes_the_operation_to_a_machine_that_runs_it() {
    let mut h = lathe_for_setup1();
    press(&mut h, "Change");
    let before = cut(&h.state().state, "Contour1");
    let steps = h.state().state.history.done_len();
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    let fix = row_of(&h.state().state, "Contour1").expect("its row").fix;
    crate::egui_app::issues_card::apply(&mut h.state_mut().state, fix);
    h.run_steps(3);
    h.get_by_label("Contour1 needs a mill");
    press(&mut h, NEW_SETUP);
    choose(&mut h, "VMC 3-axis");
    press(&mut h, CREATE);
    let state = &h.state().state;
    let made = setup::active(&state.world).expect("the new setup");
    assert_eq!((made.as_str(), ops_of(state, &made)), ("Setup2", vec!["Contour1".to_owned()]), "{}", *state.status);
    assert_eq!(cut(state, "Contour1"), before, "each value goes with it");
    assert!(!misfit(state, "Contour1"), "the machine runs it");
    assert_eq!(state.history.done_len(), steps + 1, "one undo step");
    h.state_mut().state.run(CommandKind::Undo);
    assert_eq!(setup::names(&h.state().state.world), ["Setup1"]);
    let world = &h.state().state.world;
    let e = model::find_by_name(world, "Contour1").expect("the operation");
    assert_eq!(camcraft_app::program_entry::effective_setup(world, &e).as_deref(), Some("Setup1"), "and it stands in Setup1 again");
}

/// The heights planes and the commands on "the selected operation" belong to
/// the active setup: a new setup, or a click on another one, leaves no
/// operation of the old one selected and none of its planes in the view.
#[test]
fn the_heights_of_an_operation_stay_with_its_setup() {
    use crate::interact::height_planes;
    use crate::state::{SetupPage, UiTarget};
    let mut h = shell();
    let state = &mut h.state_mut().state;
    state.run(CommandKind::CreateSetup { name: None, datum_from: None });
    let open = |h: &mut H| {
        let state = &mut h.state_mut().state;
        state.run(CommandKind::ActivateSetup(Some("Setup1".into())));
        state.run(CommandKind::Select(Some("Contour1".into())));
        crate::actions::target(state, UiTarget::Operation("Contour1".into()));
        h.run_steps(3);
        assert!(!height_planes(&h.state().state).is_empty(), "its own setup shows them");
    };
    open(&mut h);
    h.state_mut().state.run(CommandKind::AddSetup(crate::op_elsewhere::NewSetup::SameMachine));
    h.run_steps(3);
    let state = &h.state().state;
    assert_eq!(setup::active(&state.world).as_deref(), Some("Setup2"), "{}", *state.status);
    assert_eq!(state.selected_operation(), None, "the old selection is gone");
    assert!(height_planes(state).is_empty(), "no planes of Setup1 on Setup2");
    open(&mut h);
    let state = &mut h.state_mut().state;
    state.run(CommandKind::ActivateSetup(Some("Setup2".into())));
    crate::actions::target(state, UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    assert!(state.selected_operation().is_none() && height_planes(state).is_empty(), "nor after a click on the setup");
    state.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    crate::actions::target(state, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    h.run_steps(3);
    assert!(height_planes(&h.state().state).is_empty(), "with no operation selected there are none");
}
