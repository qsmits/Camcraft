//! #221 in the surface: the `SetToolNumber` command kind rides the history
//! (undo / redo walk it, a refused number pushes nothing), and the tool
//! editor's draft shows a tool's own number when it syncs to that tool.
//! Provenance: our own tests over our own command plumbing.

use camcraft_app::model;
use camcraft_app::tools::catalog;

use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn with_tool() -> State {
    let mut state = State::new();
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("catalog tool");
    run(
        &mut state,
        CommandKind::AddTool {
            name: TOOL.to_owned(),
            tool,
        },
    );
    state
}

fn number(state: &State) -> Option<u32> {
    model::find_by_name(&state.world, TOOL).and_then(|e| model::tool_number_of(&state.world, &e))
}

#[test]
fn setting_a_tool_number_is_a_command_with_undo() {
    let mut state = with_tool();
    run(
        &mut state,
        CommandKind::SetToolNumber {
            name: TOOL.to_owned(),
            number: Some(31),
        },
    );
    assert_eq!(number(&state), Some(31));
    assert!(state.status.contains("T31"), "{}", state.status);
    run(&mut state, CommandKind::Undo);
    assert_eq!(number(&state), Some(1), "undo restores the number assigned at add");
    run(&mut state, CommandKind::Redo);
    assert_eq!(number(&state), Some(31), "redo restores it");
    // A refused number (0 names no tool) changes nothing.
    run(
        &mut state,
        CommandKind::SetToolNumber {
            name: TOOL.to_owned(),
            number: Some(0),
        },
    );
    assert_eq!(number(&state), Some(31));
    assert!(
        state.status.contains("tool number not set"),
        "{}",
        state.status
    );
}

#[test]
fn the_editor_draft_shows_the_tools_own_number() {
    let mut state = with_tool();
    state.tool_ui.name = TOOL.to_owned();
    state.sync_tool_ui();
    assert_eq!(
        state.tool_ui.number, 1,
        "a freshly added tool starts with its assigned T number"
    );
    run(
        &mut state,
        CommandKind::SetToolNumber {
            name: TOOL.to_owned(),
            number: Some(31),
        },
    );
    state.sync_tool_ui();
    assert_eq!(
        state.tool_ui.number, 31,
        "the draft mirrors the tool's number"
    );
    // Clearing to None (#2442) is refused and leaves the tool's number intact.
    run(
        &mut state,
        CommandKind::SetToolNumber {
            name: TOOL.to_owned(),
            number: None,
        },
    );
    assert_eq!(number(&state), Some(31));
    assert!(
        state.status.contains("tool number not set"),
        "{}",
        state.status
    );
    state.sync_tool_ui();
    assert_eq!(state.tool_ui.number, 31);
}

/// #3667: a new tool's typed number is compared with the number `AddTool`
/// gives, which skips the machine's reserved pockets. With T1 reserved for
/// a probe, a typed 1 must queue `SetToolNumber` (which then refuses by
/// name), and a typed 2 is the number `AddTool` gives, so nothing is queued.
#[test]
fn a_new_tools_typed_number_is_compared_with_the_reserved_aware_allocation() {
    use camcraft_app::commands::{History, LoadMachine};
    let mut state = State::new();
    let machine = camcraft_app::machine::parse_mch(
        r#"{"tooling": {"reserved": [{"number": 1, "use": "probe"}]}}"#,
    )
    .expect("reservation machine");
    History::default().execute(
        &state.world,
        LoadMachine::new(&state.world, "reserved.mch".into(), Some(machine)).expect("mount"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("catalog tool");
    state.tool_ui = crate::state::ToolUi::from_tool(TOOL, &tool, false);
    let queued = |state: &State| {
        state.pending.iter().any(|k| {
            matches!(k, CommandKind::SetToolNumber { name, number: Some(1) } if name == TOOL)
        })
    };
    state.tool_ui.number = 1;
    let number = super::tool_settings::number_if_changed(&state, TOOL);
    state.pending.extend(number);
    assert!(queued(&state), "T1 is reserved, so a typed 1 is not what AddTool gives");
    state.pending.clear();
    state.tool_ui.number = 2;
    let number = super::tool_settings::number_if_changed(&state, TOOL);
    state.pending.extend(number);
    assert!(state.pending.is_empty(), "AddTool gives T2, so nothing is queued");
}

/// D17: with two machines the editor has a number for each of them. A typed
/// one is one command for that machine, 0 gives the tool its own number there
/// again, and the tools of a setup show the number of its machine.
#[test]
fn a_tool_has_a_number_for_each_machine_of_the_document() {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.drain_actions();
    let run = |state: &mut State, k: CommandKind| {
        state.pending.push_back(k);
        state.drain_actions();
    };
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    let used = crate::egui_app::tool_list_page::tools_of(&state, Some("Setup1")).remove(0).0;
    let e = model::find_by_name(&state.world, &used).expect("the tool");
    let read = |state: &State| {
        let mut d = crate::state::ToolUi::from_tool(&used, &model::tool_of(&state.world, &e).expect("a tool"), true);
        d.read_numbers(&state.world, &used);
        d
    };
    assert!(read(&state).numbers_on.is_empty(), "one machine: one number");
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: Some("Setup1".into()) });
    run(&mut state, CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    let mut draft = read(&state);
    assert_eq!(draft.numbers_on.iter().map(|n| (n.machine.as_str(), n.number)).collect::<Vec<_>>(), [("no machine", 0), ("VMC 3-AXIS", 0)]);
    assert!(draft.number_on_changes(&state.world, &used).is_empty(), "nothing typed, nothing queued");
    draft.numbers_on[1].number = 12;
    let on = draft.number_on_changes(&state.world, &used);
    run(&mut state, CommandKind::SetToolNumbers { name: used.clone(), own: None, on });
    assert!(state.status.contains("T12 on VMC 3-AXIS"), "{}", *state.status);
    let shown = |state: &State, setup: &str| camcraft_app::tool_numbers_on::in_setup(&state.world, Some(setup), &used).expect("a number");
    assert_eq!((shown(&state, "Setup1"), shown(&state, "Setup2")), (Some(draft.number), Some(12)));
    let mut draft = read(&state);
    assert_eq!(draft.numbers_on[1].number, 12);
    draft.numbers_on[1].number = 0;
    let on = draft.number_on_changes(&state.world, &used);
    run(&mut state, CommandKind::SetToolNumbers { name: used.clone(), own: None, on });
    assert_eq!(shown(&state, "Setup2"), Some(draft.number), "its own number again");
}

/// A document with two machines, its first tool, and the editor's draft of it.
fn two_machine_draft(state: &mut State) -> String {
    crate::egui_app::world::seed(state);
    state.drain_actions();
    run(state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(state, CommandKind::CreateSetup { name: None, datum_from: Some("Setup1".into()) });
    run(state, CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    let used = crate::egui_app::tool_list_page::tools_of(state, Some("Setup1")).remove(0).0;
    let e = model::find_by_name(&state.world, &used).expect("the tool");
    state.tool_ui = crate::state::ToolUi::from_tool(&used, &model::tool_of(&state.world, &e).expect("a tool"), true);
    state.tool_ui.read_numbers(&state.world, &used);
    used
}

fn state_tool(state: &State, name: &str) -> camcraft_app::tools::Tool {
    model::find_by_name(&state.world, name).and_then(|e| model::tool_of(&state.world, &e)).expect("a tool")
}

/// One Apply of the tool editor is one undo step, with the diameter, the own
/// number and the number on a machine in it. A refused part changes nothing,
/// and the numbers are judged as they stand together.
#[test]
fn one_apply_is_one_undo_step_and_a_refusal_changes_nothing() {
    let mut state = State::new();
    let used = two_machine_draft(&mut state);
    let apply = |state: &mut State| {
        let mut steps = vec![state.apply_tool_numbers(&used)];
        steps.extend(super::tool_settings::number_if_changed(state, &used));
        run(state, CommandKind::ApplyLibraryTool { name: used.clone(), steps });
    };
    let read = |state: &State| {
        let e = model::find_by_name(&state.world, &used).expect("the tool");
        let on = camcraft_app::tool_numbers_on::stated(&state.world, &e).into_iter().map(|(_, n)| n).collect::<Vec<_>>();
        (model::tool_of(&state.world, &e).expect("a tool").rpm, model::tool_number_of(&state.world, &e), on)
    };
    let (before, steps) = (read(&state), state.history.done_len());
    state.tool_ui.rpm += 100.0;
    state.tool_ui.number = 31;
    state.tool_ui.numbers_on[1].number = 12;
    let draft = state.tool_ui.clone();
    apply(&mut state);
    let after = read(&state);
    assert_eq!((after.1, after.2.clone()), (Some(31), vec![12]), "{}", *state.status);
    assert!((after.0 - before.0 - 100.0).abs() < 1e-9);
    assert_eq!(state.history.done_len(), steps + 1, "one step");
    run(&mut state, CommandKind::Undo);
    assert_eq!(read(&state), before, "one undo takes all of it back");

    // The last number cannot be: nothing of the Apply lands.
    state.tool_ui = draft.clone();
    state.tool_ui.numbers_on[1].number = 200_000;
    apply(&mut state);
    assert!(state.status.contains("not set"), "{}", *state.status);
    assert_eq!((read(&state), state.history.done_len()), (before.clone(), steps), "a refusal changes nothing");

    // Another tool has T40 on the second machine. This one may take T40 as its
    // own number when it states a different one there in the same Apply.
    let other = "another tool".to_owned();
    let tool = state_tool(&state, &used);
    run(&mut state, CommandKind::AddTool { name: other.clone(), tool });
    let path = state.tool_ui.numbers_on[1].path.clone();
    let there = camcraft_app::commands::SetToolNumberOn::new(&state.world, &other, &path, Some(40)).expect("T40 there");
    state.history.execute(&state.world, there);
    state.tool_ui = draft;
    state.tool_ui.number = 40;
    state.tool_ui.numbers_on[1].number = 5;
    apply(&mut state);
    assert_eq!((read(&state).1, read(&state).2), (Some(40), vec![5]), "{}", *state.status);
}

/// B1: a machine that changes a T number is told in Issues, and the row stands
/// until the user confirms it. A copy of the machine takes the number over in
/// the same undo step, so its mount changes none.
#[test]
fn a_number_that_a_machine_change_changes_is_an_issues_row() {
    use egui_kittest::kittest::Queryable;

    use crate::egui_app::issues_card::{apply, rows::{Fix, collect}};
    use camcraft_app::machine::library::MachineSource;
    use camcraft_app::tool_numbers_on::in_setup;
    let mut state = State::new();
    let used = two_machine_draft(&mut state);
    let op = camcraft_app::setup::operation_order(&state.world).into_iter().find(|(_, e)| model::operation_of(&state.world, e).is_some_and(|o| o.tool == used)).expect("an operation").0;
    let go = camcraft_app::commands::SetOperationSetup::new(&state.world, &op, Some("Setup2")).expect("to Setup2");
    state.history.execute(&state.world, go);
    let own = state.tool_ui.number;
    let path = state.tool_ui.numbers_on[1].path.clone();
    run(&mut state, CommandKind::SetToolNumbers { name: used.clone(), own: None, on: vec![(path.clone(), Some(12))] });
    let asked = |state: &State| collect(state).into_iter().filter(|r| matches!(r.fix, Fix::CheckNumber(..))).map(|r| r.title().to_owned()).collect::<Vec<_>>();
    assert!(asked(&state).is_empty(), "a number typed by hand asks nothing");
    // The simulation card and the Tools table of the setup show it.
    let card = crate::egui_app::playback_card::tools::tools_of(&state.world, std::slice::from_ref(&op));
    assert_eq!(card[0].as_ref().and_then(|t| t.number), Some(12));
    let mut h = crate::egui_app::test_harness::Harness::builder().with_size(egui::vec2(600.0, 300.0)).build_ui_state(|ui, st: &mut State| super::tool_list_page::tool_table(ui, st, Some("Setup2")), state);
    h.run();
    assert!(h.query_by_label("12").is_some(), "the T number of the row");
    let mut state = std::mem::take(h.state_mut());

    // The copy of the machine: T12 goes with it.
    let dir = std::env::temp_dir().join(format!("camcraft-numbers-{}", std::process::id()));
    let mut draft = camcraft_app::machine::draft::MachineDraft::open(&MachineSource::Builtin("VMC 3-axis")).expect("the shipped machine");
    let saved = draft.save_as(Some(&dir), "copy", true).expect("a copy");
    let there = |state: &State| in_setup(&state.world, Some("Setup2"), &used).expect("a number");
    let steps = state.history.done_len();
    run(&mut state, CommandKind::UseCatalogueMachine(MachineSource::File(saved.clone())));
    assert_eq!(there(&state), Some(own), "a file that nobody knows as a copy has the tool's own number");
    assert_eq!(asked(&state), [format!("Setup2: T12 is T{own} now, {used}.")]);
    run(&mut state, CommandKind::Undo);
    assert!(asked(&state).is_empty());
    state.machines_pane.note_copy(&saved, draft.origin.as_deref());
    run(&mut state, CommandKind::UseCatalogueMachine(MachineSource::File(saved.clone())));
    assert_eq!((there(&state), asked(&state).len()), (Some(12), 0), "{}", *state.status);
    assert_eq!(state.history.done_len(), steps + 1, "one step");
    run(&mut state, CommandKind::Undo);
    let e = model::find_by_name(&state.world, &used).expect("the tool");
    assert_eq!(camcraft_app::tool_numbers_on::stated(&state.world, &e), [(path.clone(), 12)], "and one undo");

    // Another machine: the row stands until it is answered.
    run(&mut state, CommandKind::LoadBuiltinMachine("Haas DM-1".into()));
    assert_eq!(asked(&state).len(), 1);
    let (_, words) = crate::egui_app::setup_home::checklist::tools(&state, Some("Setup2"));
    assert!(words.ends_with(&format!("T12 is T{own} now")), "the checklist, which the post window reads: {words}");
    // "Ready to post": the line asks, and it never reads as done. Also while
    // the other setup shows, which then names the setup of the change.
    for (ctx, words) in [("Setup2", format!("T12 is T{own} now")), ("Setup1", format!("Setup2: T12 is T{own} now, {used}"))] {
        use crate::egui_app::post_dialog_tabs::{post_verdict::Verdict, readiness};
        let lines = readiness::lines(&state, Some(ctx), &Verdict::Passed, &[]);
        let line = lines.iter().find(|l| l.subject == readiness::WORK_ZERO).expect("the line");
        assert_eq!(line.status, solidcraft_ui_kit::CheckStatus::Warning, "{line:?}");
        assert!(line.facts.ends_with(&words), "{ctx}: {}", line.facts);
        let (_, said) = readiness::footer_line(&lines, &Verdict::Passed);
        assert_ne!(said, "Ready to post.", "{ctx}");
    }
    state.tool_ui.read_numbers(&state.world, &used);
    let gone = state.tool_ui.numbers_on.iter().find(|n| n.path == path).expect("the old number is still shown");
    assert!(!gone.used && gone.number == 12 && gone.machine == "VMC 3-axis", "{gone:?}");
    apply(&mut state, Fix::NumberIsRight(used.clone(), "Setup2".into()));
    assert!(asked(&state).is_empty(), "{}", *state.status);
    run(&mut state, CommandKind::Undo);
    assert_eq!(asked(&state).len(), 1, "the answer is undoable");
    run(&mut state, CommandKind::SetToolNumbers { name: used.clone(), own: None, on: vec![(path, None)] });
    state.tool_ui.read_numbers(&state.world, &used);
    assert!(state.tool_ui.numbers_on.iter().all(|n| n.used), "cleared: {:?}", state.tool_ui.numbers_on);
    let _ = std::fs::remove_dir_all(&dir);
}
