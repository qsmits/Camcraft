//! #7754: one job on both planners. [`both`] generates the same operation on
//! the same world setup under v1 and v2 and gives, for each, the toolpath
//! or the refusal text. Today no kind has a v2 path: v2 refuses each by
//! name and gives no path - never the v1 path in its place. A later slice
//! adds readings per kind.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map (#7754): covers app::operation (generate/v2, run_job,
//! planner_choice).

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, cylinder};
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{DEBUG_V2_PATHS, planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const OP: &str = "Op1";
const TOOL: &str = "EM-0600-4FL";

/// What one planner gave for one job.
#[derive(Debug)]
enum Planned {
    Path(Box<Toolpath>),
    Refused(String),
}

/// A 4 mm disc in an 18 mm box stock, one end mill and one operation.
fn job(kind: OpType) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part: Mesh = cylinder(4.0, 10.0, 16);
    h.execute(&world, ImportModel::from_mesh("part", part));
    let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 18.0, dy: 18.0, dz: 10.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut params = operation::seed_params(kind.ordinal());
    if let OpParams::Contour { top_z, bottom_z, .. }
    | OpParams::Pocket { top_z, bottom_z, .. }
    | OpParams::Adaptive2D { top_z, bottom_z, .. } = &mut params
    {
        *top_z = Height::fixed(10.0);
        // One shallow level keeps the debug run short.
        *bottom_z = Height::fixed(9.0);
    }
    // 50% of D keeps the Adaptive plan fast in debug.
    if let OpParams::Adaptive2D { optimal_load, .. } = &mut params {
        *optimal_load = 0.5;
    }
    let create = CreateOperation::new(&world, OP, TOOL, SrcRef::Entity("part".into()), params).expect("create");
    h.execute(&world, create);
    (world, h)
}

fn cached(world: &World) -> Option<Toolpath> {
    let e = model::find_by_name(world, OP).expect("op");
    model::toolpath_of(world, &e).map(|c| c.path.clone())
}

/// Generate `kind`'s job under one Settings choice.
fn under(kind: OpType, v2: bool) -> Planned {
    let (world, mut h) = job(kind);
    set_planner_choice(&world, v2);
    match GenerateOperation::new(&world, OP) {
        Ok(cmd) => {
            h.execute(&world, cmd);
            Planned::Path(Box::new(cached(&world).expect("a generated op has its path")))
        }
        Err(e) => {
            assert!(cached(&world).is_none(), "{kind}: a refusal leaves no toolpath");
            Planned::Refused(e.to_string())
        }
    }
}

/// The harness: the same job on v1 and on v2.
fn both(kind: OpType) -> (Planned, Planned) {
    (under(kind, false), under(kind, true))
}

#[test]
fn one_job_on_both_planners_gives_the_v1_path_and_the_v2_refusal() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    for kind in [OpType::Contour, OpType::Pocket, OpType::Adaptive2D] {
        let (old, new) = both(kind);
        let Planned::Path(old) = old else { panic!("{kind}: v1 generates: {old:?}") };
        assert!(!old.moves.is_empty(), "{kind}: v1 cuts");
        let Planned::Refused(text) = new else { panic!("{kind}: v2 has no path yet - no v1 fallback") };
        assert!(text.contains(&format!("the new path planner does not plan {kind} yet")), "{text}");
        assert!(text.contains(&format!("turn {DEBUG_V2_PATHS} off")), "{text}");
        // No drift: the harness's v1 is a plain generate on an untouched world.
        let (world, _h) = job(kind);
        let e = model::find_by_name(&world, OP).expect("op");
        let op = model::operation_of(&world, &e).expect("operation");
        let (plain, _) = operation::generate(&world, &op, OP).expect("plain generate");
        assert_eq!(*old, plain, "{kind}: the v1 path is the plain one");
    }
}
