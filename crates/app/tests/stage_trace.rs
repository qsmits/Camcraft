//! #7534: the read-only stage trace behind the hidden "DEBUG Operation
//! graph" pane. The node list of a 2D Pocket is pinned; with no provider
//! each node reads "not available" (never a pass); a provider's refusal
//! shows with its reason; another kind of operation has no graph yet; and
//! reading the trace changes nothing in the world.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map: covers app::operation::stage_trace, app::prefs (debugOpGraph).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock};
use camcraft_app::operation::stage_trace::{
    NoStages, POCKET_NODES, StageProvider, StageReading, StageResult, StageRole, stage_trace,
};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::prefs::ViewPrefs;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

fn pocket_params() -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt: None,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(10.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: camcraft_app::machining2d::PocketStrategy::Zigzag,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

fn face_params() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// Stock, one tool, a Pocket "P1" and a Face "F1".
fn fixture() -> World {
    let world = new_world();
    let mut history = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    history.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("tool");
    history.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("add tool"));
    for (name, params) in [("P1", pocket_params()), ("F1", face_params())] {
        let cmd = CreateOperation::new(&world, name, "EM-0400-2FL", SrcRef::Stock, params);
        history.execute(&world, cmd.expect("create operation"));
    }
    world
}

/// A provider that refuses the "Links" node with a reason and reads the rest as ran.
struct RefusesLinks;

impl StageProvider for RefusesLinks {
    fn read(&self, _w: &World, _op: &str, node: &str) -> Option<StageReading> {
        let result = if node == "Links" { StageResult::Refused("no link fits between the cuts".into()) } else { StageResult::Ran };
        Some(StageReading { input: "in".into(), output: "out".into(), result })
    }
}

#[test]
fn pocket_graph_lists_its_nodes_and_every_node_is_not_available_without_a_provider() {
    let world = fixture();
    let t = stage_trace(&world, "P1", &NoStages).expect("a pocket has a graph");
    let names: Vec<&str> = t.nodes.iter().map(|n| n.name).collect();
    assert_eq!(names, ["Boundaries", "Heights", "Guides", "Order", "Load control", "Cuts", "Links", "Entry and exit"]);
    assert_eq!(t.nodes.iter().filter(|n| n.role == StageRole::Input).count(), 2);
    assert_eq!(t.nodes.len(), POCKET_NODES.len());
    for n in &t.nodes {
        assert_eq!(n.result, StageResult::NotAvailable, "{} must not read as a pass", n.name);
        assert_eq!(n.result.line(), "not available");
    }
    assert!(t.wires.iter().all(|&(a, b)| a < b && b < t.nodes.len()), "wires point forward inside the list");
}

#[test]
fn a_refused_stage_shows_its_reason_and_the_rest_keep_their_own_result() {
    let world = fixture();
    let t = stage_trace(&world, "P1", &RefusesLinks).expect("graph");
    let links = t.nodes.iter().find(|n| n.name == "Links").expect("Links node");
    assert_eq!(links.result.line(), "refused: no link fits between the cuts");
    assert_eq!(t.nodes.iter().filter(|n| matches!(n.result, StageResult::Refused(_))).count(), 1);
    assert!(StageResult::Refused("  ".into()).line().contains("no reason given"), "an empty reason is still a refusal");
}

#[test]
fn other_kinds_and_unknown_names_have_no_graph_and_reading_changes_nothing() {
    let world = fixture();
    assert!(stage_trace(&world, "F1", &NoStages).is_none(), "the first version draws the 2D Pocket only");
    assert!(stage_trace(&world, "nobody", &NoStages).is_none());
    let before = camcraft_app::project::save_text(&world).expect("save");
    let _ = stage_trace(&world, "P1", &RefusesLinks);
    assert_eq!(before, camcraft_app::project::save_text(&world).expect("save"), "the trace only reads");
}

#[test]
fn the_setting_is_off_by_default_and_is_the_absent_key_when_off() {
    assert!(!ViewPrefs::default().debug_op_graph);
    assert!(!ViewPrefs::default().to_json().contains("debugOpGraph"));
    let on = ViewPrefs { debug_op_graph: true, ..ViewPrefs::default() };
    assert!(on.to_json().contains("\"debugOpGraph\": true"), "{}", on.to_json());
    let (back, notes) = ViewPrefs::from_json(&on.to_json()).expect("round trip");
    assert!(notes.is_empty() && back.debug_op_graph);
    let (old, _) = ViewPrefs::from_json(r#"{"format":"camcraft-prefs/1"}"#).expect("old file");
    assert!(!old.debug_op_graph, "a file from before #7534 reads off");
}
