//! D17 (flow v2 4.6): the number of a tool belongs to the tool on a machine.
//! A tool keeps its own number on each machine until the user states another
//! one there; two tools never post one number on one machine; a document
//! without a stated number is saved and posted as before.
//! Gate map: covers app::tool_numbers_on, app::tool_numbers, app::commands (tool_number_on, tool_number, tool_delete), app::project (tool_numbers_on_version), app::tool_reservations, app::nc_sim::tools.
//! Provenance: our own tests over our own commands and post stream.

use camcraft_app::commands::{CreateSetup, DuplicateTool, SetOperationSetup, SetSetupMachine, SetToolNumberOn};
use camcraft_app::{setup_mount, tool_numbers_on};

use super::*;

pub(super) const A: &str = "EM-0400-2FL";
pub(super) const B: &str = "EM-0600-4FL";
pub(super) const MILL: &str = "VMC 3-axis";
pub(super) const OTHER: &str = "Haas DM-1";

/// Face1 (tool A, T1) in Setup1 on one mill, Face2 (tool B, T2) in Setup2 on
/// another mill.
pub(super) fn two_machines() -> (World, History) {
    let (world, mut h) = two_tool_job();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", MILL).expect("a mill"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", OTHER).expect("another mill"));
    h.execute(&world, SetOperationSetup::new(&world, "Face2", Some("Setup2")).expect("Face2 moves"));
    for op in ["Face1", "Face2"] {
        h.execute(&world, GenerateOperation::new(&world, op).expect("generate"));
    }
    (world, h)
}

pub(super) fn path(world: &World, setup: &str) -> String {
    setup_mount::machine_of(world, Some(setup)).0
}

pub(super) fn state_on(world: &World, tool: &str, setup: &str, n: Option<u32>) -> Result<SetToolNumberOn, String> {
    SetToolNumberOn::new(world, tool, &path(world, setup), n).map_err(|e| e.to_string())
}

/// (operation, T number) of the posted stream.
fn posted(world: &World) -> Vec<(String, u32)> {
    let streams = posting::op_streams(world).expect("the streams");
    streams
        .into_iter()
        .filter_map(|(op, recs)| recs.into_iter().find_map(|r| if let Record::Tool { number, .. } = r { Some((op.clone(), number)) } else { None }))
        .collect()
}

fn is(world: &World, face1: u32, face2: u32) {
    assert_eq!(posted(world), [("Face1".to_owned(), face1), ("Face2".to_owned(), face2)]);
}

#[test]
fn a_number_on_a_machine_moves_that_program_only_and_undoes() {
    let (world, mut h) = two_machines();
    let before = project::save_text(&world).expect("save");
    assert!(!before.contains("numbers_on"), "no key without a stated number");
    is(&world, 1, 2);

    // Both programs may use T1: they are two tool tables.
    let one = state_on(&world, B, "Setup2", Some(1)).expect("T1 is free on that machine");
    h.execute(&world, one);
    is(&world, 1, 1);
    assert_eq!(number(&world, B), Some(2), "its own number stays");

    let text = project::save_text(&world).expect("save");
    let version = serde_json::from_str::<serde_json::Value>(&text).expect("json")["version"].as_u64();
    assert_eq!(version, Some(u64::from(project::TOOL_NUMBERS_ON_PROJECT_VERSION)), "an older build refuses the file");
    let back = new_world();
    project::open(&back, &text).expect("open");
    is(&back, 1, 1);
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-identical round trip");
    // This line wrote 109 before. It reads the same, and the next save has the new number.
    let older = |text: &str| text.replacen(&format!("\"version\": {}", project::TOOL_NUMBERS_ON_PROJECT_VERSION), "\"version\": 109", 1);
    assert_ne!(older(&text), text);
    let back = new_world();
    project::open(&back, &older(&text)).expect("open the older number");
    assert_eq!(project::save_text(&back).expect("save again"), text);
    // Without the key, a number above main's newest step (v109, #6374) is refused.
    let next = project::THREAD_CALLOUT_PROJECT_VERSION + 1;
    let other = before.replacen(&format!("\"version\": {}", project::PROJECT_VERSION), &format!("\"version\": {next}"), 1);
    assert_ne!(other, before);
    let why = project::open(&new_world(), &other).expect_err("another step").to_string();
    assert!(why.contains(&format!("unsupported project version {next}")), "{why}");

    h.undo(&world);
    is(&world, 1, 2);
    assert_eq!(project::save_text(&world).expect("save"), before, "and the file is the one of before");
    h.redo(&world);
    is(&world, 1, 1);
    h.execute(&world, state_on(&world, B, "Setup2", None).expect("follow its own again"));
    is(&world, 1, 2);
}

/// Every input against what is posted and what the checks say.
#[test]
fn two_tools_never_have_one_number_on_one_machine() {
    // (tool, setup of the machine, number, refused with)
    let table: [(&str, &str, Option<u32>, Option<&str>); 6] = [
        (A, "Setup1", Some(7), None),
        (A, "Setup1", Some(0), Some("out of range")),
        (A, "Setup1", Some(100_000), Some("out of range")),
        (A, "Setup1", None, Some("already has that tool number")),
        // B runs on the other machine: its T2 is free here.
        (A, "Setup1", Some(2), None),
        // Not used there yet: it is free to state, the post judges the program.
        (A, "Setup2", Some(5), None),
    ];
    for (tool, setup, n, refused) in table {
        let (world, _) = two_machines();
        let got = state_on(&world, tool, setup, n).err();
        assert_eq!(got.is_some(), refused.is_some(), "{tool} {setup} {n:?}: {got:?}");
        assert!(refused.is_none_or(|w| got.as_deref().is_some_and(|g| g.contains(w))), "{tool} {setup} {n:?}: {got:?}");
    }

    // Both tools on one machine: the number of the other one is refused by name.
    let (world, mut h) = two_machines();
    h.execute(&world, SetOperationSetup::new(&world, "Face2", Some("Setup1")).expect("back to Setup1"));
    let why = state_on(&world, A, "Setup1", Some(2)).err().expect("B has it there");
    assert!(why.contains(B) && why.contains("2"), "{why}");
    // Also the tool's own number, where the other one states it.
    h.execute(&world, state_on(&world, B, "Setup1", Some(9)).expect("free"));
    let why = SetToolNumber::new(&world, A, Some(9)).err().map(|e| e.to_string()).expect("B has it there");
    assert!(why.contains(B) && why.contains('9'), "{why}");
    // A new tool takes neither of the two numbers.
    let copy = DuplicateTool::new(&world, A).expect("a copy");
    assert!(![1, 2, 9].contains(&copy.number()), "T{}", copy.number());
}

/// A clash that a later change makes is held by the post, by name.
#[test]
fn a_clash_that_a_machine_change_makes_holds_the_post() {
    let (world, mut h) = two_machines();
    h.execute(&world, state_on(&world, B, "Setup2", Some(1)).expect("T1 there"));
    h.execute(&world, SetOperationSetup::new(&world, "Face1", Some("Setup2")).expect("Face1 follows"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    let why = posting::op_streams(&world).expect_err("one machine, one T number");
    assert!(why.contains(A) && why.contains(B) && why.contains("T1"), "{why}");
}

#[test]
fn a_deleted_tool_comes_back_with_its_numbers() {
    let (world, mut h) = two_machines();
    h.execute(&world, AddTool::new(&world, "EM-1000-4FL", tool("EM-1000-4FL")).expect("a third tool"));
    h.execute(&world, state_on(&world, "EM-1000-4FL", "Setup2", Some(40)).expect("T40"));
    let on = |world: &World| model::find_by_name(world, "EM-1000-4FL").map(|e| tool_numbers_on::stated(world, &e));
    let stated = on(&world);
    h.execute(&world, DeleteTool::new(&world, "EM-1000-4FL").expect("delete"));
    assert_eq!(on(&world), None);
    h.undo(&world);
    assert_eq!(on(&world), stated);
}

/// A program does not say its machine: a number that two machines give to two
/// tools is never guessed.
#[test]
fn the_nc_simulation_does_not_guess_between_two_machines() {
    use camcraft_app::nc_sim::{NcSimOptions, map_tools};
    let (world, mut h) = two_machines();
    let named = |world: &World, n: u32| {
        let map = map_tools(world, &[n], &NcSimOptions::default()).expect("the map");
        (map.tools.first().map(|t| t.name.clone()), map.reasons.join(" "))
    };
    assert_eq!(named(&world, 2).0.as_deref(), Some(B));
    h.execute(&world, state_on(&world, B, "Setup2", Some(1)).expect("T1 there"));
    let (tool, why) = named(&world, 1);
    assert_eq!(tool, None);
    assert!(why.contains(A) && why.contains(B), "{why}");
    assert_eq!(named(&world, 2).0, None, "nothing posts T2 any more");
}

#[test]
fn a_file_with_a_number_that_cannot_be_meant_is_refused_by_name() {
    let (world, mut h) = two_machines();
    h.execute(&world, state_on(&world, B, "Setup2", Some(77)).expect("T77"));
    let text = project::save_text(&world).expect("save");
    for bad in ["0", "100000"] {
        let broken = text.replace("\"number\": 77", &format!("\"number\": {bad}"));
        assert_ne!(broken, text, "the key is in the file");
        let why = project::open(&new_world(), &broken).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(why.contains(B) && why.contains("1-99999"), "{why}");
    }
}

/// The reader of the joined trial (23 Dec): the sim job of a setup writes
/// the numbers that setup's machine posts, and judges the clash on that
/// machine - whichever setup is active when it is exported.
#[test]
fn the_sim_job_of_a_setup_writes_the_numbers_of_its_machine_with_either_setup_active() {
    let (world, mut h) = two_machines();
    // Setup1 is the first hold (a sim job carries no cut stock): tool A
    // posts T5 on its machine.
    h.execute(&world, state_on(&world, A, "Setup1", Some(5)).expect("T5 on the first mill"));
    is(&world, 5, 2);
    for active in ["Setup1", "Setup2"] {
        h.execute(&world, camcraft_app::commands::ActivateSetup::new(&world, Some(active)).expect("activate"));
        let dir = std::env::temp_dir().join(format!("cc-simjob-numbers-{}-{active}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let job = camcraft_app::sim_job::export_sim_job(&world, Some("Setup1"), &dir);
        let _ = std::fs::remove_dir_all(&dir);
        let job = job.unwrap_or_else(|e| panic!("{active} active: the job of Setup1 exports: {e}"));
        eprintln!("{active} active: the job of Setup1 lists {:?}", job.tools);
        assert_eq!(job.tools, [5], "{active} active: the job says the T the program posts");
    }
}
