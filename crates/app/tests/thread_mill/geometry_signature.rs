//! #7462: operation freshness follows the mounted facets after a history
//! action, including when a new edit takes the undone edit's revision.
//! Provenance: the issue's disc proof and our own command fixtures.

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, RepairModel, SetStock,
    UpdateModel,
};
use camcraft_app::geometry::{Mesh, Point3, cube, revision};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef, status_of};
use camcraft_app::schema::{GeoSig, Location, STOCK_NAME};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::{Entity, World};

use super::thread_support::{
    BOTTOM, DRILL_FLOOR, MULTI, R_M8, bare_world_of, catalog_tool, disc_with_hole, drill_ahead,
    make, tap_drill_for, thread,
};

fn entity(world: &World, name: &str) -> Entity {
    model::find_by_name(world, name).expect("named entity")
}

fn update(world: &World, history: &mut History, name: &str, mesh: Mesh) {
    let update = UpdateModel::new(world, name, mesh).expect("model update");
    history.execute(world, update);
}

fn cached(world: &World, part: &Entity) -> bool {
    part.entity_view(world).has(world.component::<GeoSig>())
}

fn fresh_signature(world: &World, part: &Entity) -> u64 {
    let facets = model::facets_of(world, part).expect("mounted facets");
    revision::signature(&model::features_of_local(&facets))
}

fn disc_job(mesh: Mesh) -> (World, History) {
    let (world, mut history) = bare_world_of(mesh, &[(MULTI, catalog_tool(MULTI))]);
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
    let path = make(&world, &mut history, MULTI, thread(R_M8, None, ThreadHand::Right, true));
    assert!(!path.moves.is_empty());
    (world, history)
}

#[test]
fn a_different_disc_after_undo_stales_the_old_path_at_the_reused_revision() {
    let (world, mut history) = disc_job(disc_with_hole(R_M8));
    let disc = entity(&world, "disc");
    let op = entity(&world, "Thread1");
    let state = || (status_of(&world, &op), model::rev_of(&world, &disc));

    assert_eq!(state(), (OpStatus::Ok, 1));
    update(&world, &mut history, "disc", disc_with_hole(5.0));
    assert_eq!(state(), (OpStatus::Stale, 2));
    update(&world, &mut history, "disc", disc_with_hole(R_M8));
    assert_eq!(state(), (OpStatus::Ok, 3));

    assert!(history.undo(&world));
    update(&world, &mut history, "disc", disc_with_hole(3.1));
    assert_eq!(state(), (OpStatus::Stale, 3), "the path was made on disc A");
    assert_eq!(model::geometry_signature(&world, &disc), Some(fresh_signature(&world, &disc)));
}

fn block(width: f64) -> Mesh {
    cube(Point3::ZERO, Point3::new(width, 10.0, 5.0))
}

#[test]
fn a_different_edit_after_repair_undo_stales_the_old_path_at_the_reused_revision() {
    let mut facets = disc_with_hole(R_M8).facets.to_vec();
    let bottom = facets
        .iter()
        .position(|t| [t.a.z, t.b.z, t.c.z].into_iter().all(|z| z == BOTTOM))
        .expect("exterior bottom facet");
    // The opening is a triangle so repair has exactly one way to fill it.
    facets.remove(bottom);
    let open = Mesh::from_facets(facets);
    let repaired = {
        let fixture_world = new_world();
        let mut fixture_history = History::default();
        fixture_history.execute(&fixture_world, ImportModel::from_mesh("disc", open.clone()));
        RepairModel::new(&fixture_world, "disc", 0.001, 256)
            .expect("fills the exterior opening")
            .report()
            .mesh
            .clone()
    };
    let (world, mut history) = disc_job(repaired);
    let disc = entity(&world, "disc");
    let op = entity(&world, "Thread1");
    let state = || (status_of(&world, &op), model::rev_of(&world, &disc));
    let original = fresh_signature(&world, &disc);
    assert_eq!(state(), (OpStatus::Ok, 1));
    update(&world, &mut history, "disc", open);
    assert_eq!(state(), (OpStatus::Stale, 2));
    let repair = RepairModel::new(&world, "disc", 0.001, 256).expect("fills the exterior opening");
    assert_eq!(repair.report().holes_filled, 1);
    history.execute(&world, repair);
    assert_eq!(state(), (OpStatus::Ok, 3));
    assert_eq!(fresh_signature(&world, &disc), original);

    assert!(cached(&world, &disc));
    assert!(history.undo(&world));
    let undo_dropped = !cached(&world, &disc);
    assert_eq!(state(), (OpStatus::Stale, 2));
    assert!(cached(&world, &disc));
    assert!(history.redo(&world));
    let redo_dropped = !cached(&world, &disc);
    assert_eq!(state(), (OpStatus::Ok, 3));

    assert!(history.undo(&world));
    update(&world, &mut history, "disc", disc_with_hole(3.1));
    assert_eq!(state(), (OpStatus::Stale, 3), "revision 3 now carries a different hole");
    assert_eq!(model::geometry_signature(&world, &disc), Some(fresh_signature(&world, &disc)));
    assert!(undo_dropped, "undo drops the repaired signature");
    assert!(redo_dropped, "redo drops the unrepaired signature");
}

#[test]
fn a_different_stock_copy_after_undo_stales_the_path_at_the_reused_revision() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("blank", block(10.0)));
    let stock = SetStock::new(
        &world,
        StockShape::FromModel { source: "blank".into() },
        Location::default(),
    );
    history.execute(&world, stock.expect("stock from the model"));
    let tool = "EM-0400-2FL";
    history.execute(&world, AddTool::new(&world, tool, catalog_tool(tool)).expect("tool"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(10.0),
        cut_z: Height::fixed(4.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    let face = CreateOperation::new(&world, "Face1", tool, SrcRef::Stock, params);
    history.execute(&world, face.expect("face the copied stock"));
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate face"));

    let op = entity(&world, "Face1");
    let stock = entity(&world, STOCK_NAME);
    let state = || (status_of(&world, &op), model::rev_of(&world, &stock));
    assert_eq!(state(), (OpStatus::Ok, 1));
    update(&world, &mut history, "blank", block(11.0));
    assert_eq!(state(), (OpStatus::Stale, 2));
    update(&world, &mut history, "blank", block(10.0));
    assert_eq!(state(), (OpStatus::Ok, 3));

    assert!(cached(&world, &stock));
    assert!(history.undo(&world));
    let undo_dropped = !cached(&world, &stock);
    assert_eq!(state(), (OpStatus::Stale, 2));
    assert!(cached(&world, &stock));
    assert!(history.redo(&world));
    let redo_dropped = !cached(&world, &stock);
    assert_eq!(state(), (OpStatus::Ok, 3));

    assert!(history.undo(&world));
    update(&world, &mut history, "blank", block(12.0));
    assert_eq!(state(), (OpStatus::Stale, 3), "the stock copy has other facets");
    assert_eq!(model::geometry_signature(&world, &stock), Some(fresh_signature(&world, &stock)));
    assert!(undo_dropped, "undo drops the newer stock signature");
    assert!(redo_dropped, "redo drops the earlier stock signature");
}

#[test]
fn updating_to_the_same_facets_keeps_the_path_current() {
    let (world, mut history) = disc_job(disc_with_hole(R_M8));
    let op = entity(&world, "Thread1");
    let disc = entity(&world, "disc");
    assert_eq!(status_of(&world, &op), OpStatus::Ok);
    assert!(cached(&world, &disc));

    update(&world, &mut history, "disc", disc_with_hole(R_M8));
    let cache_was_dropped = !cached(&world, &disc);
    assert_eq!(model::rev_of(&world, &disc), 2);
    assert_eq!(status_of(&world, &op), OpStatus::Ok);
    assert!(cache_was_dropped, "even an identical landing drops the prior memo");
}

#[test]
fn undo_removing_facets_drops_their_signature() {
    let world = new_world();
    let mut history = History::default();
    let part = model::spawn(&world, "empty part");
    assert!(model::facets_of(&world, &part).is_none());
    assert_eq!(model::geometry_signature(&world, &part), None);

    update(&world, &mut history, "empty part", block(10.0));
    let added = model::geometry_signature(&world, &part);
    assert_eq!(added, Some(fresh_signature(&world, &part)));
    assert!(cached(&world, &part));

    assert!(history.undo(&world));
    assert!(model::facets_of(&world, &part).is_none());
    assert_eq!(model::geometry_signature(&world, &part), None);
    assert!(!cached(&world, &part), "undo removed the facet component and its memo");

    assert!(history.redo(&world));
    assert_eq!(model::geometry_signature(&world, &part), added);
}
