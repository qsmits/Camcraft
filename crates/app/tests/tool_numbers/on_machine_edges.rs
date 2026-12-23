//! D17 (flow v2 4.6), the edges: a change of the machine that changes a T
//! number says so and stands until somebody confirms it, a copy of a machine
//! takes the numbers over, and each reader outside the post (the tool tables,
//! the import, the machine check, the read-back plan) uses the number that the
//! program has.
//! Gate map: covers app::tool_numbers_on, app::tool_numbers_moved, app::commands (tool_number_on, tool_numbers_carry, setup_op, load_machine, setup_mount, tool_import), app::tool_table, app::tool_reservations, app::machine, app::tool_list_export.
//! Provenance: our own tests over our own commands and post stream.

use camcraft_app::commands::{DuplicateTool, LoadMachine, SetOperationSetup, SetSetupMachine, SetToolNumberOn};
use camcraft_app::machine::{Machine, parse_mch};
use camcraft_app::tool_table::{ToolTableFormat, export_for_path};
use camcraft_app::{setup_mount, tool_numbers_on};

use super::on_machine::{A, B, MILL, OTHER, path, state_on, two_machines};
use super::*;

/// A mill that keeps T12 for its probe.
fn reserved() -> Machine {
    parse_mch(r#"{"general": {"model": "Reserved"}, "tooling": {"reserved": [{"number": 12, "use": "probe"}]}}"#).expect("a machine")
}

fn mount(world: &World, setup: &str, to: &str, machine: Machine) -> SetSetupMachine {
    SetSetupMachine::new(world, setup, Some((to.to_owned(), Some(machine)))).expect("the mount")
}

/// B1: the number that a machine change changes is in the document, not only
/// in a message that goes away.
#[test]
fn a_machine_change_that_changes_a_number_is_kept_in_the_file() {
    let (world, mut h) = two_machines();
    h.execute(&world, state_on(&world, B, "Setup2", Some(12)).expect("T12"));
    let before = project::save_text(&world).expect("save");
    assert!(!before.contains("numbers_moved"));
    let machine = setup_mount::machine_of(&world, Some("Setup2")).1.expect("a machine");
    h.execute(&world, mount(&world, "Setup2", "mine/copy.mch", machine));
    let after = project::save_text(&world).expect("save");
    assert!(after.contains("numbers_moved"), "T12 became T2 and the document says so");
    h.undo(&world);
    assert_eq!(project::save_text(&world).expect("save"), before);
}

/// B1: the change is told by its numbers while it stands, also in the opened
/// file; a second machine keeps the number that the programs had before; the
/// old machine, an answer or a typed number ends it.
#[test]
fn a_changed_number_stands_until_it_is_answered() {
    use camcraft_app::commands::{CarryToolNumbers, ConfirmToolNumber};
    use camcraft_app::tool_numbers_moved::pending;
    let asks = |world: &World| pending(world).into_iter().map(|p| (p.tool, p.setup, p.from, p.to)).collect::<Vec<_>>();
    let was = |from: u32, to: u32| vec![(B.to_owned(), "Setup2".to_owned(), from, to)];
    let (world, mut h) = two_machines();
    let old = path(&world, "Setup2");
    let builtin = |world: &World, name: &str| SetSetupMachine::builtin(world, "Setup2", name).expect("a mount");
    h.execute(&world, builtin(&world, MILL));
    assert_eq!(asks(&world), [], "no stated number, no change");
    h.undo(&world);
    h.execute(&world, state_on(&world, B, "Setup2", Some(12)).expect("T12"));
    h.execute(&world, state_on(&world, B, "Setup1", Some(30)).expect("T30 on the first mill"));
    h.execute(&world, mount(&world, "Setup2", "third.mch", reserved()));
    assert_eq!(asks(&world), was(12, 2));
    let back = new_world();
    project::open(&back, &project::save_text(&world).expect("save")).expect("open");
    assert_eq!(asks(&back), was(12, 2), "the file keeps the question");
    h.execute(&world, builtin(&world, MILL));
    assert_eq!(asks(&world), was(12, 30), "two mounts, one question from the first number");
    // Each way out of it.
    h.execute(&world, ConfirmToolNumber::new(&world, B, "Setup2").expect("an answer"));
    assert_eq!(asks(&world), []);
    assert!(ConfirmToolNumber::new(&world, B, "Setup2").is_err(), "nothing is left to answer");
    h.undo(&world);
    assert_eq!(asks(&world), was(12, 30));
    h.execute(&world, SetToolNumberOn::new(&world, B, &path(&world, "Setup2"), Some(12)).expect("T12 by hand"));
    assert_eq!(asks(&world), []);
    h.undo(&world);
    h.execute(&world, builtin(&world, OTHER));
    assert_eq!(asks(&world), [], "the old machine has T12");
    // The document's machine, and a copy that takes the numbers over.
    h.execute(&world, CarryToolNumbers::new(&world, &old, "copy.mch").expect("T12 to take over"));
    assert!(CarryToolNumbers::new(&world, &old, "copy.mch").is_none(), "once");
    h.execute(&world, LoadMachine::new(&world, "copy.mch".into(), Some(reserved())).expect("the document's"));
    h.execute(&world, SetSetupMachine::new(&world, "Setup2", None).expect("Setup2 follows it"));
    assert_eq!(asks(&world), []);
    h.execute(&world, LoadMachine::new(&world, "last.mch".into(), Some(reserved())).expect("another one"));
    assert_eq!(asks(&world), was(12, 2), "a setup that follows the document's machine too");
}

/// A copy that a setup is on already takes no number over: its programs would
/// change without a word. The setup that comes to it asks instead.
#[test]
fn a_copy_in_use_takes_no_number_over() {
    use camcraft_app::commands::CarryToolNumbers;
    use camcraft_app::tool_numbers_moved::pending;
    let (world, mut h) = two_machines();
    h.execute(&world, SetOperationSetup::new(&world, "Face2", Some("Setup1")).expect("B runs in Setup1"));
    h.execute(&world, mount(&world, "Setup1", "copy.mch", reserved()));
    let original = path(&world, "Setup2");
    h.execute(&world, SetOperationSetup::new(&world, "Face1", Some("Setup2")).expect("A runs in Setup2"));
    h.execute(&world, SetToolNumberOn::new(&world, A, &original, Some(40)).expect("T40"));
    h.execute(&world, SetToolNumberOn::new(&world, B, &original, Some(12)).expect("T12"));
    assert!(CarryToolNumbers::new(&world, &original, "copy.mch").is_none());
    h.execute(&world, mount(&world, "Setup2", "copy.mch", reserved()));
    let asks: Vec<_> = pending(&world).into_iter().map(|p| (p.tool, p.setup, p.from, p.to)).collect();
    assert_eq!(asks, [(A.to_owned(), "Setup2".to_owned(), 40, 1)], "Setup1 keeps T2 for B");
}

/// D3: the posted program carries one warning for each change that stands, and
/// the same number typed for that machine answers it.
#[test]
fn a_posted_program_warns_about_a_changed_number() {
    use camcraft_app::posting::PostWarningKind;
    let (world, mut h) = two_tool_job();
    let warned = |world: &World| {
        let p = posting::post_setup_unwritten(world).expect("the program");
        let kinds = p.warning_kinds.clone();
        p.warnings.into_iter().zip(kinds).filter(|(_, k)| *k == PostWarningKind::ToolNumberChanged).map(|(w, _)| w).collect::<Vec<_>>()
    };
    h.execute(&world, SetToolNumberOn::new(&world, B, "", Some(12)).expect("T12 without a machine"));
    assert!(warned(&world).is_empty());
    let mill = camcraft_app::posting::builtin_path(MILL);
    h.execute(&world, LoadMachine::builtin(&world, MILL).expect("a mill"));
    let said = warned(&world);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains(B) && said[0].contains("T2 ") && said[0].contains("T12"), "{said:?}");
    h.execute(&world, SetToolNumberOn::new(&world, B, &mill, Some(2)).expect("T2 is right"));
    assert!(warned(&world).is_empty(), "typed, so confirmed");
    h.undo(&world);
    assert_eq!(warned(&world).len(), 1);
    let why = SetToolNumberOn::all(&world, B, Some(1), &[(mill, Some(9))]).err().map(|e| e.to_string()).expect("T1 is A's own number");
    assert!(why.contains(A), "{why}");
    h.execute(&world, LoadMachine::new(&world, String::new(), None).expect("no machine"));
    assert!(warned(&world).is_empty(), "back where it has T12");
}

/// S3: a control loads one tool for each T number. Two setups on separate
/// machines can have one number each: the table of a machine then has its own
/// tool, and says which one it leaves out. Two tools that stand on one machine
/// with one number are refused by name, in each format. (The PathPilot file
/// refuses these two cutters for their geometry, so the rows are read in the
/// Hurco one.)
#[test]
fn a_tool_table_never_has_two_rows_with_one_number() {
    let formats = [(ToolTableFormat::PathPilot, "t.csv"), (ToolTableFormat::Hurco, "t.TCM")];
    let export = |world: &World, (format, file): (ToolTableFormat, &str)| export_for_path(world, std::path::Path::new(file), Some(format), None);
    let (world, mut h) = two_machines();
    // The Hurco file holds a holder of the size that it infers.
    for name in [A, B] {
        let holder = Tool { holder_d: 20.0, holder_len: 35.0, ..tool(name) };
        h.execute(&world, ChangeTool::new(&world, name, holder).expect("a plain holder"));
    }
    {
        let all = export(&world, formats[1]).expect("two numbers");
        assert!(all.text.contains(A) && all.text.contains(B) && !all.warnings.iter().any(|w| w.contains("not in the table")), "as before: {:?}", all.warnings);
    }
    h.execute(&world, state_on(&world, B, "Setup2", Some(1)).expect("T1 on that machine"));
    for (setup, has, not) in [("Setup1", A, None), ("Setup2", B, Some(A))] {
        h.execute(&world, camcraft_app::commands::ActivateSetup::new(&world, Some(setup)).expect("active"));
        let got = export(&world, formats[1]).expect("one tool for T1");
        assert!(got.text.contains(has), "{setup}");
        if let Some(not) = not {
            assert!(!got.text.contains(not) && got.warnings.iter().any(|w| w.contains(not) && w.contains("T1")), "{setup}: {:?}", got.warnings);
        }
    }
    // Both run on the machine of Setup2 now.
    h.execute(&world, SetOperationSetup::new(&world, "Face1", Some("Setup2")).expect("Face1 follows"));
    for f in formats {
        let why = export(&world, f).map(|e| e.text).expect_err("two rows T1");
        assert!(why.contains("T1") && why.contains(A) && why.contains(B), "{f:?}: {why}");
    }
}

/// E2: a third tool that runs elsewhere does not hide a pair of this machine.
#[test]
fn a_tool_from_elsewhere_does_not_hide_a_pair_of_this_machine() {
    // A runs in Setup1 only, and it is the first tool of the document; B and C
    // stand on the machine of Setup2.
    let (world, mut h) = two_machines();
    h.execute(&world, AddTool::new(&world, "EM-1000-4FL", tool("EM-1000-4FL")).expect("C, not used yet"));
    let at = path(&world, "Setup2");
    let everyone = |world: &World, h: &mut History| {
        // The commands refuse such a pair; a file or an older build can hold it.
        let text = project::save_text(world).expect("save");
        let mut json: serde_json::Value = serde_json::from_str(&text).expect("json");
        for row in json["entities"].as_array_mut().expect("rows") {
            if row["tool"].is_object() {
                row["tool"]["number"] = serde_json::json!(1);
            }
        }
        let back = new_world();
        project::open(&back, &json.to_string()).expect("open");
        *h = History::default();
        back
    };
    let world = everyone(&world, &mut h);
    h.execute(&world, camcraft_app::commands::ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
    assert_eq!(path(&world, "Setup2"), at);
    for (format, file) in [(ToolTableFormat::PathPilot, "t.csv"), (ToolTableFormat::Hurco, "t.TCM")] {
        let why = export_for_path(&world, std::path::Path::new(file), Some(format), None).map(|e| e.text).expect_err("B and C are both T1 here");
        assert!(why.contains("T1") && why.contains(B) && why.contains("EM-1000-4FL") && !why.contains(A), "{format:?}: {why}");
    }
}

/// An operation that goes to a setup on another machine changes its T number
/// as a mount does: the same question stands, and undo takes it back.
#[test]
fn an_operation_that_goes_to_another_machine_asks_about_its_number() {
    use camcraft_app::tool_numbers_moved::pending;
    let asks = |world: &World| pending(world).into_iter().map(|p| (p.tool, p.setup, p.from, p.to)).collect::<Vec<_>>();
    let (world, mut h) = two_machines();
    let go = |world: &World, to: &str| SetOperationSetup::new(world, "Face2", Some(to)).expect("a move");
    h.execute(&world, go(&world, "Setup1"));
    assert_eq!(asks(&world), [], "one number everywhere");
    h.undo(&world);
    h.execute(&world, state_on(&world, B, "Setup2", Some(12)).expect("T12"));
    h.execute(&world, go(&world, "Setup1"));
    assert_eq!(asks(&world), [(B.to_owned(), "Setup1".to_owned(), 12, 2)]);
    h.undo(&world);
    assert_eq!(asks(&world), []);
    h.redo(&world);
    h.execute(&world, go(&world, "Setup2"));
    assert_eq!(asks(&world), [], "back where it has T12");
    let b = model::find_by_name(&world, B).expect("B");
    assert!(camcraft_app::tool_numbers_moved::records(&world, &b).is_empty(), "no question of a setup that it left stays behind");
}

/// E1: a question that stands goes with the operation, also to a setup where the
/// tool has the changed number already.
#[test]
fn a_question_goes_with_the_operation() {
    use camcraft_app::tool_numbers_moved::pending;
    let asks = |world: &World| pending(world).into_iter().map(|p| (p.tool, p.setup, p.from, p.to)).collect::<Vec<_>>();
    let (world, mut h) = two_machines();
    h.execute(&world, state_on(&world, B, "Setup2", Some(12)).expect("T12"));
    h.execute(&world, mount(&world, "Setup2", "third.mch", reserved()));
    assert_eq!(asks(&world), [(B.to_owned(), "Setup2".to_owned(), 12, 2)]);
    h.execute(&world, SetOperationSetup::new(&world, "Face2", Some("Setup1")).expect("a move"));
    assert_eq!(asks(&world), [(B.to_owned(), "Setup1".to_owned(), 12, 2)], "it was T12 and it is T2");
}

/// S4: an import gives no tool a number that a tool has on a machine: a file
/// number is refused by name, or renumbered when the import renumbers, and a
/// new number goes past it.
#[test]
fn an_import_takes_no_number_that_is_stated_on_a_machine() {
    use camcraft_app::commands::ImportMode;
    let (world, mut h) = two_machines();
    h.execute(&world, state_on(&world, B, "Setup2", Some(5)).expect("T5"));
    let row = |number: Option<u32>| {
        vec![LibraryTool { name: "NEW".into(), tool: tool("EM-1000-4FL"), body: None, number, renumber_on_clash: false, cutter: None, assembly: None }]
    };
    let import = |number, renumber| ImportTools::with_number_options(&world, row(number), ImportMode::Add, true, true, renumber).map_err(|e| e.to_string());
    let why = import(Some(5), false).err().expect("T5 is B's there");
    assert!(why.contains(B) && why.contains("T5"), "{why}");
    h.execute(&world, import(Some(5), true).expect("renumbered"));
    assert_eq!(number(&world, "NEW"), Some(3), "T5 is taken, T3 is the lowest free one");
    h.undo(&world);
    // B's own T2 stays; a tool without a file number passes T1, T2 and T5.
    h.execute(&world, state_on(&world, B, "Setup2", Some(3)).expect("T3 instead"));
    h.execute(&world, import(None, false).expect("a new number"));
    assert_eq!(number(&world, "NEW"), Some(4));
}

/// S5: the reservations judge the number that is posted on that machine.
#[test]
fn a_reserved_pocket_is_judged_by_the_number_on_that_machine() {
    let (world, mut h) = two_machines();
    let at = path(&world, "Setup2");
    // Stated: refused where it is typed.
    let (w2, mut h2) = two_machines();
    h2.execute(&w2, mount(&w2, "Setup2", "r.mch", reserved()));
    let why = state_on(&w2, B, "Setup2", Some(12)).err().expect("T12 is the probe's");
    assert!(why.contains("12") && why.contains("probe"), "{why}");
    // Reserved afterwards: the machine on the same path gets a reservation.
    h.execute(&world, state_on(&world, B, "Setup2", Some(12)).expect("T12 is free there"));
    let mut machine = setup_mount::machine_of(&world, Some("Setup2")).1.expect("a machine");
    machine.reserved_tools = reserved().reserved_tools;
    h.execute(&world, mount(&world, "Setup2", &at, machine));
    let why = posting::op_streams(&world).expect_err("the post holds it");
    assert!(why.contains("12") && why.contains("Face2"), "{why}");
}

/// S5: the machine check and the tool list of a setup read that number too.
#[test]
fn the_machine_check_and_the_tool_list_read_the_number_on_the_machine() {
    let (world, mut h) = two_machines();
    let row = |world: &World| camcraft_app::tool_list_export::rows(world, Some("Setup2")).into_iter().map(|r| (r.name, r.number)).collect::<Vec<_>>();
    assert_eq!(row(&world), [(B.to_owned(), "2".to_owned())]);
    h.execute(&world, state_on(&world, B, "Setup2", Some(12)).expect("T12"));
    let said = format!("{:?}", camcraft_app::machine::check_document(&world, &reserved()).expect("a check"));
    assert!(said.contains("(T12)") && said.contains("probe"), "{said}");
    h.execute(&world, state_on(&world, B, "Setup2", Some(300)).expect("T300"));
    assert_eq!(row(&world), [(B.to_owned(), "300".to_owned())]);
}

/// S5: the read-back holds the program to the number that the post wrote.
#[test]
fn the_read_back_expects_the_number_on_the_machine() {
    use camcraft_app::posting_readback::{Verdict, readback_document};
    let (world, mut h) = two_tool_job();
    // The read-back reads Klartext, and that post asks for its control.
    let mill = "Fehlmann Picomax 55 (iTNC 530)";
    h.execute(&world, LoadMachine::builtin(&world, mill).expect("the mill"));
    assert_eq!(setup_mount::document_post(&world), camcraft_app::schema::PostRef::Named("Heidenhain Klartext".into()), "the mill names its post");
    // Speeds that this mill has.
    for (tool_name, op) in [(A, "Face1"), (B, "Face2")] {
        h.execute(&world, ChangeTool::new(&world, tool_name, Tool { rpm: 6000.0, ..tool(tool_name) }).expect("a speed"));
        h.execute(&world, GenerateOperation::new(&world, op).expect("generates"));
    }
    let before = readback_document(&world).expect("a program");
    assert!(matches!(before.verdict, Verdict::Passed | Verdict::Partial), "{before:?}");
    h.execute(&world, SetToolNumberOn::new(&world, B, &camcraft_app::posting::builtin_path(mill), Some(77)).expect("T77 on it"));
    assert_eq!(posted_tools(&world).expect("the stream").iter().map(|(n, _)| *n).collect::<Vec<_>>(), [1, 77]);
    let after = readback_document(&world).expect("a program");
    assert_eq!(after.verdict, before.verdict, "{after:?}");
}

/// S5: a copy of a tool has one number, its own.
#[test]
fn a_copy_of_a_tool_states_no_number() {
    let (world, mut h) = two_machines();
    h.execute(&world, state_on(&world, B, "Setup2", Some(12)).expect("T12"));
    let copy = DuplicateTool::new(&world, B).expect("a copy");
    let name = copy.name().to_owned();
    h.execute(&world, copy);
    let e = model::find_by_name(&world, &name).expect("the copy");
    assert!(tool_numbers_on::stated(&world, &e).is_empty());
}

/// S5: a file that gives one tool two numbers on one machine is refused.
#[test]
fn a_file_with_two_numbers_on_one_machine_is_refused_by_name() {
    let (world, mut h) = two_machines();
    h.execute(&world, state_on(&world, B, "Setup2", Some(77)).expect("T77"));
    h.execute(&world, state_on(&world, B, "Setup1", Some(78)).expect("T78"));
    let text = project::save_text(&world).expect("save");
    let (one, two) = (path(&world, "Setup1"), path(&world, "Setup2"));
    let broken = text.replace(&format!("\"machine\": {}", serde_json::json!(one)), &format!("\"machine\": {}", serde_json::json!(two)));
    assert_ne!(broken, text, "the key is in the file");
    let why = project::open(&new_world(), &broken).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains(B) && why.contains("two tool numbers"), "{why}");
}

/// N1: the same number again is refused, whichever machine was stated last.
#[test]
fn the_same_number_again_is_no_change() {
    let (world, mut h) = two_machines();
    h.execute(&world, state_on(&world, B, "Setup1", Some(20)).expect("T20"));
    h.execute(&world, state_on(&world, B, "Setup2", Some(21)).expect("T21"));
    let why = state_on(&world, B, "Setup1", Some(20)).err().expect("nothing changes");
    assert!(why.contains("already has that tool number"), "{why}");
}

/// The number of a machine that no setup uses any more can still be cleared.
#[test]
fn a_number_on_a_machine_that_no_setup_uses_can_be_cleared() {
    let (world, mut h) = two_machines();
    h.execute(&world, state_on(&world, B, "Setup2", Some(12)).expect("T12"));
    let gone = path(&world, "Setup2");
    h.execute(&world, LoadMachine::new(&world, "other.mch".into(), Some(reserved())).expect("the document's"));
    h.execute(&world, SetSetupMachine::new(&world, "Setup2", None).expect("Setup2 follows it"));
    h.execute(&world, SetToolNumberOn::new(&world, B, &gone, None).expect("cleared"));
    assert!(tool_numbers_on::stated(&world, &model::find_by_name(&world, B).expect("B")).is_empty());
    assert!(SetToolNumberOn::new(&world, B, &gone, Some(12)).is_err(), "a machine that nothing uses gets no new number");
}
