//! A proposed stock (`stock_proposal`, flow slice 6): it starts no cut until
//! a person states the stock, and no copy, undo or project file turns it into
//! a stated one.
//! Provenance: our own fixtures; no vendor material.
//! Gate map: covers app::stock_proposal, app::commands (SetStock, CreateSetup,
//! DeleteEntity, GenerateOperation), app::project (stock_proposed).

use super::*;
use camcraft_app::commands::{DeleteEntity, LoadMachine};
use camcraft_app::machine::Machine;
use camcraft_app::stock_proposal::{of_setup, problem, propose};
use camcraft_app::{model, setup};

fn part() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))));
    (world, h)
}

fn proposed() -> (World, History) {
    let (world, mut h) = part();
    h.execute(&world, propose(&world, 2.0).expect("a proposal"));
    (world, h)
}

fn stated(world: &World) -> SetStock {
    let e = setup::stock_entity(world, None).expect("a stock");
    let shape = model::stock_def_of(world, &e).expect("its shape");
    SetStock::new(world, shape, model::transform_of(world, &e).expect("its place")).expect("the same stock")
}

fn with_face(world: &World, h: &mut History, src: SrcRef) {
    let em = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry");
    h.execute(world, AddTool::new(world, TOOL, em).expect("tool"));
    let face = CreateOperation::new(world, "Face1", TOOL, src, face(16.0)).expect("Face1");
    h.execute(world, face);
}

#[test]
fn a_proposal_is_a_block_around_the_part() {
    let (world, mut h) = proposed();
    let e = setup::stock_entity(&world, None).expect("a stock");
    assert_eq!(model::stock_def_of(&world, &e), Some(StockShape::Box { dx: 64.0, dy: 64.0, dz: 20.0 }));
    assert!(of_setup(&world, None));
    assert!(h.undo(&world));
    assert!(setup::stock_entity(&world, None).is_none(), "one step");
}

/// The setup had no stock before, and its operations did not generate. With
/// a proposal they do not either: the refusal says what to do, and is no
/// failure of the operation.
#[test]
fn no_operation_generates_from_a_proposal() {
    let (world, mut h) = proposed();
    with_face(&world, &mut h, SrcRef::Stock);
    let err = GenerateOperation::new(&world, "Face1").err().expect("refused");
    let why = problem(&world, None).expect("the reason");
    assert!(err.to_string().contains(&why), "{err}");
    let steps = h.done_len();
    assert!(!camcraft_app::commands::record_refusal(&world, &mut h, "Face1", &err, camcraft_app::commands::GenRead::Now));
    assert_eq!(h.done_len(), steps, "nothing is recorded on the operation");

    // The user accepts it as it is: one step, and undo asks again.
    let same = stated(&world);
    h.execute(&world, same);
    assert!(!of_setup(&world, None));
    GenerateOperation::new(&world, "Face1").expect("a stated stock generates");
    assert!(h.undo(&world));
    assert!(of_setup(&world, None), "undo gives the proposal back");
    assert!(GenerateOperation::new(&world, "Face1").is_err());
}

/// Nothing is proposed where it would change what a job has, or where a
/// block around the part is no answer.
#[test]
fn a_proposal_never_replaces_or_changes_a_job() {
    let empty = new_world();
    assert!(propose(&empty, 2.0).is_none(), "no part");
    let (world, mut h) = proposed();
    assert!(propose(&world, 2.0).is_none(), "the setup has a stock");
    let same = stated(&world);
    h.execute(&world, same);
    assert!(propose(&world, 2.0).is_none(), "also a stated one");

    let (world, mut h) = part();
    with_face(&world, &mut h, SrcRef::Entity("part".into()));
    assert!(propose(&world, 2.0).is_none(), "the job has an operation");

    let (world, mut h) = part();
    let sinker = Machine { model: "S".into(), kind: Some("sinker_edm".into()), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "s.mch".into(), Some(sinker)).expect("sinker"));
    assert!(propose(&world, 2.0).is_none(), "no proposal for a machine kind without a rule");
    assert!(propose(&part().0, f64::NAN).is_none(), "a bad margin proposes nothing");
}

/// Provisional, 23 Dec: a lathe turns a bar, so its proposal is a round bar
/// about the part, never the block of a mill.
#[test]
fn a_lathe_is_proposed_a_round_bar() {
    let (world, mut h) = part();
    let lathe = Machine { model: "L".into(), kind: Some("lathe".into()), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "l.mch".into(), Some(lathe)).expect("lathe"));
    h.execute(&world, propose(&world, 2.0).expect("a bar"));
    let e = setup::stock_entity(&world, None).expect("the stock");
    // 2 mm round it and in front, and 25 mm more at the chuck side (owner, 23 Dec).
    assert!(matches!(camcraft_app::model::stock_def_of(&world, &e), Some(camcraft_app::stock::StockShape::Cylinder { .. })));
    let (bar, part) = (camcraft_app::model::stock_world_aabb_for(&world, None).expect("bar"), camcraft_app::stock_fit::part_bounds(&world, None).expect("part"));
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near(bar.max.z - part.max.z, 2.0) && near(part.min.z - bar.min.z, 27.0), "{bar:?} about {part:?}");
    assert_eq!(camcraft_app::stock_fit::bar(&world, None), Some((2.0, 25.0)), "the Stock group reads both back");
    assert!(of_setup(&world, None), "nobody confirmed it");
}

/// The mark rides the copies of the stock and comes back with an undo.
#[test]
fn a_copy_or_an_undo_keeps_the_proposal() {
    let (world, mut h) = proposed();
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2 with the datum"));
    assert!(of_setup(&world, Some("Setup2")), "the copied stock is a proposal too");
    let stock = setup::stock_entity_name(&world, Some("Setup1"));
    h.execute(&world, DeleteEntity::new(&world, &stock).expect("delete"));
    assert!(h.undo(&world));
    assert!(of_setup(&world, Some("Setup1")));
}

/// A project keeps the mark, and its version makes an older build refuse the
/// file. The step ends with the proposal.
#[test]
fn a_project_keeps_the_proposal_and_steps_its_version() {
    let (world, mut h) = proposed();
    let text = project::save_text(&world).expect("text");
    let version = |t: &str| serde_json::from_str::<serde_json::Value>(t).expect("json")["version"].as_u64();
    assert_eq!(version(&text), Some(u64::from(project::PROPOSED_STOCK_PROJECT_VERSION)));
    let back = new_world();
    project::open_noted(&back, &text).expect("the project opens");
    assert!(of_setup(&back, None), "still a proposal");
    assert_eq!(project::save_text(&back).expect("text"), text);
    // This line wrote 107 before. It reads the same, and the next save has the new number.
    let older = text.replacen(&format!("\"version\": {}", project::PROPOSED_STOCK_PROJECT_VERSION), "\"version\": 107", 1);
    assert_ne!(older, text);
    let back = new_world();
    project::open_noted(&back, &older).expect("the older number opens");
    assert!(of_setup(&back, None));
    assert_eq!(project::save_text(&back).expect("text"), text);

    let same = stated(&world);
    h.execute(&world, same);
    let text = project::save_text(&world).expect("text");
    assert_eq!(version(&text), Some(u64::from(project::PROJECT_VERSION)));
    assert!(!text.contains("stock_proposed"));
}

/// Generated on the confirmed block, then marked as in a file that says "proposed":
/// what Generate refuses, the post refuses in the same words, for each reason.
#[test]
fn the_post_refuses_what_generate_refuses() {
    use camcraft_app::posting;
    let made = || {
        let (world, mut h) = proposed();
        with_face(&world, &mut h, SrcRef::Stock);
        let same = stated(&world);
        h.execute(&world, same);
        h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generates"));
        assert!(posting::post_setup_unwritten(&world).is_ok(), "{:?}", posting::post_setup_unwritten(&world).err());
        world
    };
    let change = |world: &World, f: &dyn Fn(&mut camcraft_app::schema::Operation)| {
        let e = model::find_by_name(world, "Face1").expect("Face1");
        let mut op = model::operation_of(world, &e).expect("an operation");
        f(&mut op);
        e.entity_view(world).set(op);
    };
    let proposed_again = |world: &World| {
        let text = project::save_text(world).expect("text");
        let mut json: serde_json::Value = serde_json::from_str(&text).expect("json");
        json["version"] = project::PROPOSED_STOCK_PROJECT_VERSION.into();
        for e in json["entities"].as_array_mut().expect("entities") {
            if !e["stock"].is_null() {
                e["stock_proposed"] = true.into();
            }
        }
        let back = new_world();
        project::open_noted(&back, &json.to_string()).expect("opens");
        assert!(of_setup(&back, None), "the file says so");
        back
    };
    let gone_tool = made();
    change(&gone_tool, &|op| op.tool = "Gone".into());
    let gone_setup = made();
    change(&gone_setup, &|op| op.setup = Some("Gone".into()));
    for (what, world, says) in [
        ("stock", proposed_again(&made()), "is only proposed"),
        ("tool", gone_tool, "'Gone'"),
        ("setup", gone_setup, "\"Gone\" is not in this document"),
    ] {
        let generate = GenerateOperation::new(&world, "Face1").err().map(|e| e.to_string()).unwrap_or_default();
        let post = posting::post_setup_unwritten(&world).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(generate.contains(says) && post.contains(says), "{what}: {generate:?} / {post:?}");
    }
}

/// The setup that takes over the block of Setup1 cuts a block that nobody confirmed.
#[test]
fn a_setup_on_the_carried_proposal_starts_no_cut_either() {
    let (world, mut h) = proposed();
    let second = camcraft_app::commands::setup::next::add_next(&world, &mut h, None).expect("Setup2");
    assert_eq!(setup_stock::effective(&world, &second.name), Some(StockSource::FromPrevious));
    let why = problem(&world, Some(&second.name)).expect("the block of Setup1 is a proposal");
    assert!(why.contains("the stock of Setup1 is only proposed"), "{why}");
    with_face(&world, &mut h, SrcRef::Stock);
    let refused = GenerateOperation::new(&world, "Face1").err().map(|e| e.to_string()).unwrap_or_default();
    assert!(refused.contains(&why), "{refused:?}");
}

/// Undo while the generation runs takes the confirmation back. The stamp of the
/// inputs is the same, but the finished path does not land.
#[test]
fn a_path_does_not_land_on_a_stock_that_an_undo_made_a_proposal_again() {
    use camcraft_app::commands::StagedGeneration;
    let (world, mut h) = proposed();
    with_face(&world, &mut h, SrcRef::Stock);
    let same = stated(&world);
    h.execute(&world, same);
    let run = StagedGeneration::new(&world, "Face1").expect("the stock is stated");
    assert!(h.undo(&world));
    let done = run.finish().expect("the run had what it needs");
    assert!(of_setup(&world, None) && !done.still_current(&world), "nobody confirmed the block any more");
}

/// Also over two setups that take the block over, and also a path that was made
/// before the block was a proposal again.
#[test]
fn a_carried_proposal_neither_generates_nor_posts() {
    use camcraft_app::commands::setup::next::add_next;
    use camcraft_app::posting;
    for more in [1, 2] {
        let (world, mut h) = proposed();
        let mut last = String::new();
        for _ in 0..more {
            last = add_next(&world, &mut h, None).expect("next").name;
        }
        assert_eq!(setup_stock::effective(&world, &last), Some(StockSource::FromPrevious));
        with_face(&world, &mut h, SrcRef::Stock);
        let refused = GenerateOperation::new(&world, "Face1").err().map(|e| e.to_string()).unwrap_or_default();
        assert!(refused.contains("the stock of Setup1 is only proposed"), "generate, {more}: {refused:?}");
        // The path of a confirmed block, and the block is a proposal again.
        let e = setup::stock_entity(&world, Some("Setup1")).expect("the block");
        let (shape, at) = (model::stock_def_of(&world, &e).expect("shape"), model::transform_of(&world, &e).expect("place"));
        h.execute(&world, camcraft_app::commands::ActivateSetup::new(&world, Some("Setup1")).expect("active"));
        h.execute(&world, SetStock::new(&world, shape, at).expect("confirmed"));
        h.execute(&world, camcraft_app::commands::ActivateSetup::new(&world, Some(&last)).expect("active"));
        h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generates now"));
        assert!(posting::post_setup_unwritten(&world).is_ok(), "the confirmed block posts");
        e.entity_view(&world).add(camcraft_app::schema::ProposedStock);
        let post = posting::post_setup_unwritten(&world).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(post.contains("the stock of Setup1 is only proposed"), "post, {more}: {post:?}");
    }
}
