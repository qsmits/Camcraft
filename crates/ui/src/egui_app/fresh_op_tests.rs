//! #214: a ribbon quick-add of a depth operation (2D Contour, Pocket, ...)
//! is created whatever the work-offset convention. With G54 Z zeroed on
//! the part's top - the common shop habit - the old default bottom (the
//! G54 plane) resolved level with the top, and `CreateOperation` refused a
//! zero-depth operation before the user could open its Heights tab.
//! Provenance: our own tests over our own seed defaults.

use camcraft_app::commands::{
    AddTool, CreateOperation, History, ImportModel, SetStock, SetWcsOrigin,
};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::operation::{Height, HeightReference, KindInfo, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use crate::operations::quick_params;

const TOOL: &str = "EM-0400-2FL";

/// 60x60x20 box stock, a 40x40x10 part standing on z 0, one flat end
/// mill, and G54 placed at the part's TOP (z 10).
fn part_with_g54_on_top() -> World {
    let world = new_world();
    let mut history = History::default();
    let stock = SetStock::new(
        &world,
        StockShape::Box {
            dx: 60.0,
            dy: 60.0,
            dz: 20.0,
        },
        Location::default(),
    );
    history.execute(&world, stock.expect("box stock"));
    history.execute(
        &world,
        ImportModel::from_mesh(
            "part",
            cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 40.0, 10.0)),
        ),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("catalog tool");
    history.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let top = Location {
        pos: Point3::new(0.0, 0.0, 10.0),
        rot: IDENTITY_Q,
    };
    history.execute(
        &world,
        SetWcsOrigin::new(&world, top).expect("G54 on the part top"),
    );
    world
}

#[test]
fn a_fresh_depth_operation_is_created_with_g54_on_the_part_top() {
    let world = part_with_g54_on_top();
    for kind in [1usize, 2, 3, 4] {
        let label = KindInfo::ALL.get(kind).map_or("?", |k| k.label);
        let made = CreateOperation::new(
            &world,
            &format!("Op{kind}"),
            TOOL,
            SrcRef::Stock,
            quick_params(kind),
        );
        assert!(
            made.is_ok(),
            "{label} must be created with G54 on the part top: {:?}",
            made.err()
        );
    }
}

/// The old default, for contrast: a bottom on the G54 plane is zero depth
/// here, and creation refuses it - the failure #214 reported.
#[test]
fn a_bottom_on_the_g54_plane_is_refused_when_g54_sits_on_the_part_top() {
    let world = part_with_g54_on_top();
    let mut params = quick_params(1);
    if let OpParams::Contour { bottom_z, .. } = &mut params {
        *bottom_z = Height::of(HeightReference::WorkOffset, 0.0);
    } else {
        panic!("kind 1 is a 2D Contour");
    }
    let err = CreateOperation::new(&world, "Contour1", TOOL, SrcRef::Stock, params)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("must cut downward"), "{err}");
}

/// #1409: a ribbon quick-add of a lathe Facing faces the stock's
/// allowance down to the part's top - the same heights the MCP seed
/// (`operation::seed_params`) gives - never the mill fold's Top/Bottom
/// of Model, whose floor made the facing plane the part's own bottom.
#[test]
fn a_quick_add_facing_runs_from_the_stock_top_to_the_part_top() {
    let kind = camcraft_app::operation::OpType::Facing.ordinal();
    let OpParams::Facing { top_z, bottom_z, .. } = quick_params(kind) else {
        panic!("the Facing row quick-adds a Facing");
    };
    assert_eq!((top_z.reference, top_z.offset), (HeightReference::TopOfStock, 0.0));
    assert_eq!((bottom_z.reference, bottom_z.offset), (HeightReference::TopOfModel, 0.0));
    assert_eq!(quick_params(kind), camcraft_app::operation::seed_params(kind), "quick-add and MCP seed agree");
}

/// #6887: the pane's draft starts from the app seed, never from a copy of it.
/// `OpUi::default` kept its own `OpParams::Face` literal, so a seed change left
/// the pane on the old numbers - and the pane's draft is not merely a display
/// value: what it holds is cloned straight into the operation
/// (`boundary_draft.rs`, `op.params = state.op_ui.params.clone()`).
///
/// The Facing case above compares only the numbers `seed_facing` reads; the
/// rest of that row - `stepdown`, `top_z`, `bottom_z` - are literals there,
/// and `OpParams::Facing` has no `climb`, `stepover`, `retract` or `tilt`
/// field to carry. So this assertion is the guard for everything a fold does
/// not reach.
///
/// Review of 2026-12-15 (`flaming-rev-6952`, SHOULD-FIX 1): this test used to
/// walk `quick_params(kind)` against `seed_params(kind)` for every kind. Since
/// #6882 `quick_params` *is* `seed_params`, so that walk could not fail - the
/// reviewer's seed mutation (base `climb` true -> false) left it green. It is
/// dropped rather than kept as a restatement of `x == x`; no production path
/// retypes the draft (`retype` is called from tests only, and the ribbon's
/// quick-add took its own seed in #6882), so a walk through the retype law
/// would pin nothing real either. The assertion below is the one with teeth:
/// it failed under the reviewer's draft mutation (feed 1200 -> 1300).
#[test]
fn the_pane_draft_is_the_app_seed() {
    assert_eq!(
        crate::state::OpUi::default().params,
        camcraft_app::operation::seed_params(camcraft_app::operation::OpType::Face.ordinal()),
        "the draft is the seed's own facing base, not a copy of it",
    );
}

/// A bar r 10, Z 0 to 40, as one closed shell of 32 sides.
fn bar() -> camcraft_app::geometry::Mesh {
    use camcraft_app::geometry::Triangle;
    let n = 32;
    let p = |j: usize, z: f64| {
        let a = std::f64::consts::TAU * j as f64 / n as f64;
        Point3::new(10.0 * a.cos(), 10.0 * a.sin(), z)
    };
    let (low, top) = (Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 0.0, 40.0));
    let mut f = Vec::new();
    for j in 0..n {
        f.push(Triangle::new(low, p(j + 1, 0.0), p(j, 0.0)));
        f.push(Triangle::new(p(j, 0.0), p(j + 1, 0.0), p(j + 1, 40.0)));
        f.push(Triangle::new(p(j, 0.0), p(j + 1, 40.0), p(j, 40.0)));
        f.push(Triangle::new(top, p(j, 40.0), p(j + 1, 40.0)));
    }
    camcraft_app::geometry::Mesh::from_facets(f)
}

/// A lathe with a bar in a stock 2 mm longer, and `parts` more bars; then the
/// ribbon's click on `kind`.
fn quick_added(kind: camcraft_app::operation::OpType, tool: &str, parts: usize) -> crate::state::State {
    use crate::state::{CommandKind, State};
    let mut st = State::new();
    let pos = [0.0; 3];
    st.pending.push_back(CommandKind::SetStock { shape: StockShape::Cylinder { diameter: 24.0, height: 42.0 }, pos, yaw_deg: 0.0 });
    st.pending.push_back(CommandKind::LoadBuiltinMachine("Lathe".into()));
    let def = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
    st.pending.push_back(CommandKind::AddTool { name: tool.into(), tool: def });
    st.drain_actions();
    for i in 0..parts {
        st.history.execute(&st.world, ImportModel::from_mesh(&format!("bar{i}"), bar()));
    }
    crate::actions::add_operation(&mut st, kind.ordinal());
    st.drain_actions();
    st
}

fn source_of(st: &crate::state::State) -> SrcRef {
    let (_, e) = camcraft_app::model::named_entities(&st.world)
        .into_iter()
        .find(|(_, e)| camcraft_app::model::operation_of(&st.world, e).is_some())
        .expect("the quick-add made an operation");
    camcraft_app::model::operation_of(&st.world, &e).expect("operation").src
}

/// A new Facing cuts the part, not the raw bar: against the bar, the pass on
/// the part's own face reads as a cut into the model by the whole allowance,
/// and no default Facing could be posted.
#[test]
fn a_quick_add_facing_cuts_the_part_and_has_no_finding() {
    use camcraft_app::operation::OpType;
    let st = quick_added(OpType::Facing, "TN-1600-0R8", 1);
    assert_eq!(source_of(&st), SrcRef::Entity("bar0".into()));
    let gen_cmd = camcraft_app::commands::GenerateOperation::new(&st.world, "Facing1").expect("generates");
    let mut history = History::default();
    history.execute(&st.world, gen_cmd);
    let e = camcraft_app::model::find_by_name(&st.world, "Facing1").expect("op");
    let tp = camcraft_app::model::toolpath_of(&st.world, &e).expect("path");
    assert_eq!(tp.warnings, [], "the last pass stands on the part's face");
    let low = tp.path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!((low - 40.8).abs() < 1e-9, "the nose centre one radius over the face at Z40: {low}");
}

/// Two parts, or none: the quick-add does not guess. A milling kind keeps the
/// stock.
#[test]
fn a_quick_add_takes_the_stock_where_no_one_part_is_meant() {
    use camcraft_app::operation::OpType;
    for parts in [0, 2] {
        assert_eq!(source_of(&quick_added(OpType::Facing, "TN-1600-0R8", parts)), SrcRef::Stock, "{parts} parts");
    }
}
