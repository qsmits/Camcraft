//! #897: the countersink kind - stored as a cone tool, it countersinks a hole to a stated mouth
//! diameter (the depth is the cone's), only spots (every drilling cycle is refused by name), and
//! the same head breaks a rim as a 2D Chamfer. A mouth wider than the bore blocks the post.
//! Provenance: cone trigonometry on our own synthetic bored blank; no vendor material.
//! Gate map: covers app::operation::generate (countersink to a diameter, 2D Chamfer), tool_law, posting.

use super::*;
use camcraft_app::machining2d::Side;
use camcraft_app::tools::{Tool, ToolKind};

fn countersink(angle: f64) -> Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    t.kind = ToolKind::Countersink;
    (t.tip_angle, t.flute_len) = (angle, 12.0);
    t
}

fn params(cycle: CycleChoice, bottom_z: Option<f64>) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: bottom_z.map(Height::fixed),
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: BORE, entry_z: TOP, floor_z: FLOOR, through: false, stepped: false }],
        cross: vec![],
        picks: Default::default(),
    }
}

fn run(tool: Tool, p: OpParams) -> Result<(World, History), String> {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("blank", bored_blank()));
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: TOP }, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, "CSK", tool).expect("countersink"));
    history.execute(&world, CreateOperation::new(&world, "Sink", "CSK", SrcRef::Entity("blank".into()), p).expect("create"));
    let generate = GenerateOperation::new(&world, "Sink").map_err(|e| e.to_string())?;
    history.execute(&world, generate);
    Ok((world, history))
}

fn warnings(world: &World) -> Vec<Warning> {
    let e = model::find_by_name(world, "Sink").expect("entity");
    model::toolpath_of(world, &e).expect("toolpath").warnings.clone()
}

#[test]
fn a_countersink_to_a_mouth_bottoms_at_the_depth_of_its_cone_and_posts() {
    // 82 degrees, mouth 4: depth 2 / tan(41) = 2.3007 mm; the cone's radius stays inside the bore.
    let (world, _h) = run(countersink(82.0), params(CycleChoice::spot_to(4.0).expect("mouth"), None)).expect("generates");
    assert!(warnings(&world).is_empty(), "{:?}", warnings(&world));
    let e = model::find_by_name(&world, "Sink").expect("entity");
    let bottom = model::toolpath_of(&world, &e).expect("toolpath").path.cycles[0].bottom_z;
    assert!((bottom - (TOP - 2.0 / 41.0_f64.to_radians().tan())).abs() < 1e-9, "{bottom}");
    let nc = nc_path("csk-4");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    assert!(posted.is_ok(), "{:?}", posted.err());
}

#[test]
fn a_countersink_mouth_wider_than_the_bore_blocks_the_post() {
    let (world, _h) = run(countersink(90.0), params(CycleChoice::spot_to(5.5).expect("mouth"), None)).expect("generates");
    assert!(warnings(&world).iter().any(|w| matches!(w, Warning::Gouge { .. })), "{:?}", warnings(&world));
    let nc = nc_path("csk-wide");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    assert!(posted.is_err(), "the wide mouth must not post");
}

#[test]
fn a_countersink_only_spots_and_a_mouth_wider_than_the_tool_is_refused() {
    for cycle in [CycleChoice::Auto, CycleChoice::Drill, CycleChoice::Peck, CycleChoice::Deep] {
        let why = run(countersink(90.0), params(cycle, None)).err().expect("refused");
        assert!(why.contains("a countersink only spots"), "{cycle:?}: {why}");
    }
    let why = run(countersink(90.0), params(CycleChoice::spot_to(6.5).expect("mouth"), None)).err().expect("refused");
    assert!(why.contains("wider than the 6 mm"), "{why}");
}

#[test]
fn a_countersink_chamfers_a_rim_under_the_same_tool_number() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, "CSK", countersink(90.0)).expect("tool"));
    let chamfer = OpParams::Chamfer2D {
        width: 1.0,
        angle_deg: 45.0,
        minimum_cone_radius: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
        tolerance: 0.01,
        tilt: None,
        picks: Default::default(),
    };
    history.execute(&world, CreateOperation::new(&world, "Break", "CSK", SrcRef::Stock, chamfer).expect("a countersink takes a 2D Chamfer"));
    history.execute(&world, GenerateOperation::new(&world, "Break").expect("generate"));
}

#[test]
fn a_countersink_with_no_cone_is_refused_when_the_tool_is_made() {
    for angle in [0.0, -90.0, 180.0, 179.9, 200.0, f64::NAN] {
        let why = AddTool::new(&new_world(), "BAD", countersink(angle)).err().expect("refused");
        assert!(why.to_string().contains("countersink"), "{angle}: {why}");
    }
}
