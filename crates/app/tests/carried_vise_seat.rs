//! PROBE: the seat of a fitted vise in a carried setup.
use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History,
    ImportModel, InsertAccessory, InsertVise, SetStock, VisePlacement,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, retype_params};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, vise};

const TOOL: &str = "EM-1000-4FL";
const JAW: f64 = 12.0;

fn contour(top: f64, bottom: f64) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0, tilt: None, stock_to_leave: 0.0,
        clearance_z: Height::fixed(50.0), retract_z: Height::fixed(40.0),
        top_z: Height::fixed(top), bottom_z: Height::fixed(bottom), stepdown: 4.0,
        feed: 800.0, plunge_feed: 200.0, climb: true, side: Side::Auto, lead: Lead::None, tolerance: 0.01,
        tab_count: 0, tab_width: 0.0, tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge, helix_radius: 1.0, blend_turns: false, blend_radius: None,
        links: Links::PLANAR, chain_overrides: Vec::new(), finish: None, finish_feed: None, picks: Default::default(),
    }
}

fn face(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None, stepover: 6.0,
        clearance_z: Height::fixed(50.0), cut_z: Height::fixed(cut), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    }
}

fn op(world: &World, h: &mut History, name: &str, src: SrcRef, p: OpParams) {
    h.execute(world, CreateOperation::new(world, name, TOOL, src, p).expect(name));
    h.execute(world, GenerateOperation::new(world, name).expect(name));
}

/// Raw 64 x 53.72 x 29 (Z 0..29), the part 60 x 48 x 27; Setup1 faces 2 mm.
fn job(sides: bool, preset: Option<AlignPreset>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 27.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 53.72, dz: 29.0 }, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    if sides {
        op(&world, &mut h, "Sides", SrcRef::Entity("part".into()), contour(27.0, 0.0));
    }
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    if let Some(p) = preset {
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", p).expect("turn"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    (world, h)
}

fn low_vise() -> vise::ViseParams {
    let mut p = vise::size("5 in").expect("5 in").half_open();
    p.jaw_height = JAW;
    p.housing_height = p.housing_height.min(JAW);
    p
}

fn report(what: &str, world: &World) {
    let own = model::stock_world_aabb_for(world, Some("Setup2"));
    println!("PROBE {what}: source {:?}", setup_stock::effective(world, "Setup2"));
    println!("PROBE {what}: own block {own:?}");
    println!("PROBE {what}: incoming {:?}", setup_stock::incoming(world, "Setup2"));
    match InsertVise::new(world, &low_vise(), Some("Setup2"), VisePlacement::FitStock) {
        Ok(c) => println!(
            "PROBE {what}: fit seat z {:.4}, jaw top z {:.4}, opening {:.4}, fixed face y {:.4}",
            c.location().pos.z, c.location().pos.z + JAW, c.params().expect("vise").opening, c.location().pos.y
        ),
        Err(e) => println!("PROBE {what}: fit refused: {e}"),
    }
}

#[test]
fn probe_numbers() {
    report("faced, not turned", &job(false, None).0);
    report("faced, FlipX", &job(false, Some(AlignPreset::FlipX)).0);
    report("faced, TurnZ90", &job(false, Some(AlignPreset::TurnZ90)).0);
    report("sides, not turned", &job(true, None).0);
    report("sides, FlipX", &job(true, Some(AlignPreset::FlipX)).0);
    report("sides, TurnZ90", &job(true, Some(AlignPreset::TurnZ90)).0);
    let (world, mut h) = job(true, None);
    h.execute(&world, AlignPartToSetup::turn_by(&world, "Setup2", [90.0, 0.0, 0.0], camcraft_app::setup_turn::TurnPivot::PartCentre).expect("side on"));
    report("sides, 90 about X", &world);

    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let mut p = retype_params(&face(22.0), OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepover, stepdown, .. } = &mut p {
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(50.0), None, Height::fixed(27.0), Height::fixed(22.0));
        (*stepover, *stepdown) = (4.0, 5.0);
    }
    match CreateOperation::new(&world, "Hollow", TOOL, SrcRef::Entity("part".into()), p) {
        Ok(c) => {
            h.execute(&world, c);
            match GenerateOperation::new(&world, "Hollow") {
                Ok(g) => h.execute(&world, g),
                Err(e) => println!("PROBE pocket: {e}"),
            }
        }
        Err(e) => println!("PROBE pocket: {e}"),
    }
    report("faced + pocket, FlipX", &world);

    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("edit"));
    report("face edited to 26, not regenerated, FlipX", &world);
}

/// The contour of Setup2 goes 1 mm over the jaw tops the program believes.
fn posted(place: VisePlacement, parallels: Option<f64>) -> (f64, f64, Vec<String>, Result<(), String>) {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let mut p = low_vise();
    if matches!(place, VisePlacement::At(_)) {
        p = p.with_opening(53.72);
    }
    let v = InsertVise::new(&world, &p, Some("Setup2"), place).expect("vise");
    let name = v.name().to_owned();
    h.execute(&world, v);
    if let Some(above) = parallels {
        let par = Accessory::default_of("parallels").expect("parallels");
        let cmd = InsertAccessory::new(&world, &par, Some("Setup2"), AccessoryPlacement::UnderStockInVise { vise: name.clone(), above }).expect("parallels");
        println!("PROBE parallels {:?} top z {:?}", cmd.params(), cmd.location().pos.z);
        h.execute(&world, cmd);
    }
    let e = model::find_by_name(&world, &name).expect("vise");
    let jaw_top = model::entity_world_aabb(&world, &e).expect("box").max.z;
    op(&world, &mut h, "Outline", SrcRef::Entity("part".into()), contour(27.0, 11.0));
    let e = model::find_by_name(&world, "Outline").expect("op");
    let low = model::toolpath_of(&world, &e).expect("path").path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    let post = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}"));
    (jaw_top, low, posting::verification_gate(&world), post)
}

#[test]
fn probe_gate() {
    let real = VisePlacement::At(Location { pos: Point3::new(0.0, 26.86, 0.0), ..Default::default() });
    for (what, place, par) in [
        ("fitted by the program", VisePlacement::FitStock, None),
        ("where the part really sits", real, None),
        ("fitted, parallels 17 over the jaws", VisePlacement::FitStock, Some(17.0)),
    ] {
        let (top, low, gate, post) = posted(place, par);
        println!("PROBE gate, vise {what}: jaw top z {top:.4}, lowest cut z {low:.4}, problems {gate:?}, post {post:?}");
    }
}
