//! #897: the checks read a center drill's pilot and cone step. A spot inside the step
//! verifies on a bore that the body's full diameter would cut; a spot past the step, a pilot
//! wider than the bore and a mouth wider than the bore are refused or warned, by name.
//! Provenance: cone trigonometry on our own synthetic bored blank; no vendor material.
//! Gate map: covers sim::verify (probe atoms, section radius), motion::drilling (spot_cone),
//! app::operation::generate (center drill spot).

use super::*;
use camcraft_app::tools::{Tool, ToolKind};

/// A center drill of `body` mm with a `pilot` mm x `len` mm pilot and a 60 degree cone,
/// made from the catalog's 6 mm drill.
fn centre(body: f64, pilot: f64, len: f64) -> Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    t.kind = ToolKind::CenterDrill;
    (t.diameter, t.shank_d, t.tip_angle, t.tip_diameter, t.width, t.flute_len) = (body, body, 60.0, pilot, len, 14.0);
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

/// The bored blank, the tool and one op; `Err` is the generate refusal.
fn run(tool: Tool, p: OpParams) -> Result<(World, History), String> {
    run_in(tool, p, TOP)
}

/// [`run`] with the raw stock's top at `stock_top`.
fn run_in(tool: Tool, p: OpParams, stock_top: f64) -> Result<(World, History), String> {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("blank", bored_blank()));
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: stock_top }, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, "Centre", tool).expect("center drill"));
    history.execute(&world, CreateOperation::new(&world, "Spot", "Centre", SrcRef::Entity("blank".into()), p).expect("create"));
    let generate = GenerateOperation::new(&world, "Spot").map_err(|e| e.to_string())?;
    history.execute(&world, generate);
    Ok((world, history))
}

fn warnings(world: &World) -> Vec<Warning> {
    let e = model::find_by_name(world, "Spot").expect("entity");
    model::toolpath_of(world, &e).expect("toolpath").warnings.clone()
}

#[test]
fn a_spot_inside_the_cone_step_clears_a_bore_that_the_full_body_would_cut() {
    // D6 body in a D5 bore: pilot D1 x 3, so the cone step ends at 3 + 2.5 / tan 30 = 7.33 mm.
    // Spot 6 mm deep: the cone is 0.5 + 3 x tan 30 = 2.23 mm in radius at the top plane, inside the 2.5 mm bore.
    let (world, _h) = run(centre(6.0, 1.0, 3.0), params(CycleChoice::Spot, Some(TOP - 6.0))).expect("generates");
    let w = warnings(&world);
    assert!(w.is_empty(), "the pilot and cone step clear the bore: {w:?}");
    let e = model::find_by_name(&world, "Spot").expect("entity");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    let c = model::toolpath_of(&world, &e).expect("toolpath").path.cycles[0];
    assert!((c.bottom_z - (TOP - 6.0)).abs() < 1e-9, "{}", c.bottom_z);
}

#[test]
fn a_spot_to_a_stated_mouth_of_a_center_drill_runs_the_pilot_then_the_cone() {
    // Mouth 4: 3 + (2 - 0.5) / tan 30 = 5.598 mm deep.
    let (world, _h) = run(centre(6.0, 1.0, 3.0), params(CycleChoice::spot_to(4.0).expect("mouth"), None)).expect("generates");
    assert!(warnings(&world).is_empty(), "{:?}", warnings(&world));
    let e = model::find_by_name(&world, "Spot").expect("entity");
    let bottom = model::toolpath_of(&world, &e).expect("toolpath").path.cycles[0].bottom_z;
    assert!((bottom - (TOP - 3.0 - 1.5 / 30.0_f64.to_radians().tan())).abs() < 1e-9, "{bottom}");
}

#[test]
fn a_cone_step_wider_than_the_bore_at_its_mouth_blocks_the_post() {
    // Spot 7.2 mm deep: the cone is 0.5 + 4.2 x tan 30 = 2.92 mm in radius at the top plane,
    // over the 2.5 mm bore: a real cut of the bore's mouth.
    let (world, _h) = run(centre(6.0, 1.0, 3.0), params(CycleChoice::Spot, Some(TOP - 7.2))).expect("generates");
    assert!(warnings(&world).iter().any(|w| matches!(w, Warning::Gouge { .. })), "{:?}", warnings(&world));
    let nc = nc_path("centre-wide");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    assert!(posted.is_err(), "the wide cone must not post");
}

#[test]
fn a_mouth_wider_than_the_bore_blocks_the_post() {
    let (world, _h) = run(centre(6.0, 1.0, 3.0), params(CycleChoice::spot_to(5.5).expect("mouth"), None)).expect("generates");
    assert!(warnings(&world).iter().any(|w| matches!(w, Warning::Gouge { .. })), "{:?}", warnings(&world));
    let nc = nc_path("centre-mouth");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    assert!(posted.is_err(), "the wide mouth must not post");
}

#[test]
fn a_pilot_wider_than_the_bore_is_a_gouge_not_a_clear_spot() {
    // The pilot is D5.5 in a D5 bore: even the plain 2 mm dimple would cut the wall.
    let (world, _h) = run(centre(6.0, 5.5, 3.0), params(CycleChoice::Spot, None)).expect("generates");
    assert!(warnings(&world).iter().any(|w| matches!(w, Warning::Gouge { .. })), "{:?}", warnings(&world));
}

#[test]
fn a_spot_past_the_cone_step_is_refused_when_the_operation_is_made_not_posted() {
    // The step ends at 7.33 mm; 8 mm would plunge the full D6 body into the D5 bore.
    let why = run(centre(6.0, 1.0, 3.0), params(CycleChoice::Spot, Some(TOP - 8.0))).err().expect("refused");
    assert!(why.contains("spots no deeper than its cone step"), "{why}");
    for cycle in [CycleChoice::Auto, CycleChoice::Drill, CycleChoice::Peck] {
        let why = run(centre(6.0, 1.0, 3.0), params(cycle, None)).err().expect("refused");
        assert!(why.contains("a center drill only spots"), "{cycle:?}: {why}");
    }
}

#[test]
fn raw_stock_above_the_mouth_counts_in_the_depth_of_the_spot() {
    // Stock top 15, mouth 12: a spot to Z 6 is 9 mm under the stock top, past the 7.33 mm cone step.
    // The finished wall is not cut (6 mm under the mouth), but the D6 body would enter the raw stock.
    let raised = |bottom: f64| {
        let mut p = params(CycleChoice::Spot, Some(bottom));
        if let OpParams::Drill { top_z, clearance_z, .. } = &mut p {
            (*top_z, *clearance_z) = (Height::fixed(15.0), Height::fixed(30.0));
        }
        p
    };
    let why = run_in(centre(6.0, 1.0, 3.0), raised(6.0), 15.0).err().expect("refused");
    assert!(why.contains("spots no deeper than its cone step") && why.contains("top of the material"), "{why}");
    // Z 7.7 is 7.3 mm under the stock top: inside the step, it generates.
    assert!(run_in(centre(6.0, 1.0, 3.0), raised(7.7), 15.0).is_ok());
}
