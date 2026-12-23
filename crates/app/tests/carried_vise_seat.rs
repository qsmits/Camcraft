//! #8305: workholding in a setup that takes over the machined stock stands
//! at that stock, not at the raw block. A 64 x 53.72 x 29 block is faced to
//! Z 27 in Setup1; Setup2 turns it over, so the part lies down on the faced
//! side. The vise, the parallels, the mod vise and the chuck fit there; a
//! stock that is not known refuses the fit by name; a vise that still stands
//! at the raw block holds the post by name, does not move by itself, and one
//! command (one undo step) seats it again.
//! Provenance: our own fixtures over plain vise practice.
//!
//! Gate map (#8305): covers app::held_stock, app::vise_grip, app::vise_fit,
//! app::seat_check, app::commands (accessory, builtin_vise, mod_vise,
//! mod_vise_edit, seat_fixture), app::mcp::vise_tools, app::posting.
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams,
    GenerateOperation, History, ImportModel, InsertAccessory, InsertPlate, InsertVise, PlaceModVisePair, PlatePlacement,
    SeatFixture, SetStock, SetVise, TagFixture, VisePlacement,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, retype_params};
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, FITTED_TO_RAW, Why};
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, ViseParams};
use camcraft_app::world::new_world;
use camcraft_app::{fixture, held_stock, model, modvise, plate, posting, project};

const TOOL: &str = "EM-1000-4FL";

fn contour(top: f64, bottom: f64) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(50.0),
        retract_z: Height::fixed(40.0),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn face(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 6.0,
        clearance_z: Height::fixed(50.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn op(world: &World, h: &mut History, name: &str, src: SrcRef, p: OpParams) {
    h.execute(world, CreateOperation::new(world, name, TOOL, src, p).expect(name));
    h.execute(world, GenerateOperation::new(world, name).expect(name));
}

fn part() -> SrcRef {
    SrcRef::Entity("part".into())
}

fn activate(world: &World, h: &mut History, setup: &str) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
}

/// The part (60 x 48 x 27 when `mesh` is none) in the raw block, both setups, no operation.
fn bare(mesh: Option<Mesh>, preset: Option<AlignPreset>, shape: StockShape) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let mesh = mesh.unwrap_or_else(|| cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 27.0)));
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    if let Some(p) = preset {
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", p).expect("turn"));
    }
    (world, h)
}

const RAW: StockShape = StockShape::Box { dx: 64.0, dy: 53.72, dz: 29.0 };

/// [`bare`], faced to Z 27 in Setup1, and its sides milled to the part.
fn job(sides: bool, preset: Option<AlignPreset>) -> (World, History) {
    let (world, mut h) = bare(None, preset, RAW);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    if sides {
        op(&world, &mut h, "Sides", part(), contour(27.0, 0.0));
    }
    activate(&world, &mut h, "Setup2");
    (world, h)
}

fn low_vise(jaw: f64) -> ViseParams {
    let mut p = vise::size("5 in").expect("5 in").half_open();
    p.jaw_height = jaw;
    p.housing_height = p.housing_height.min(jaw);
    p
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), ..Default::default() }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

fn fit(world: &World, turn: f64) -> Result<InsertVise, String> {
    InsertVise::new(world, &low_vise(12.0), Some("Setup2"), VisePlacement::FitStockTurned(turn)).map_err(|e| e.to_string())
}

/// (seat Z, opening) of a fit.
fn seat(cmd: &InsertVise) -> (f64, f64) {
    (cmd.location().pos.z, cmd.params().expect("vise").opening)
}

/// A vise as the program placed it before: under the raw block of the turned setup.
fn vise_on_raw(world: &World, h: &mut History, jaw: f64) -> String {
    let p = low_vise(jaw).with_opening(53.72);
    let cmd = InsertVise::new(world, &p, Some("Setup2"), VisePlacement::At(at(0.0, 26.86, -2.0))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn pose(world: &World, name: &str) -> Point3 {
    model::transform_of(world, &model::find_by_name(world, name).expect(name)).unwrap_or_default().pos
}

fn opening(world: &World, name: &str) -> f64 {
    fixture::def_of(world, &model::find_by_name(world, name).expect(name)).and_then(|d| d.vise).expect("vise").opening
}

fn raw_lines(world: &World) -> Vec<String> {
    posting::verification_gate(world).into_iter().filter(|p| p.contains(FITTED_TO_RAW)).collect()
}

#[test]
fn a_fitted_vise_stands_under_the_faced_side_and_the_cut_into_its_jaws_is_refused() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = fit(&world, 0.0).expect("fits");
    let (z, open) = seat(&cmd);
    assert!(near(z, 0.0) && near(open, 53.72), "at the faced side, not at the raw block's Z -2: {z} {open}");
    h.execute(&world, cmd);
    // One mm under the real jaw top, one over the jaw top of the raw seat.
    op(&world, &mut h, "Outline", part(), contour(27.0, 11.0));
    let gate = posting::verification_gate(&world);
    assert!(gate.iter().any(|p| p.contains("strikes a fixture")), "{gate:?}");
    assert!(posting::post_setup_unwritten(&world).is_err());
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

#[test]
fn a_cut_over_the_real_jaws_posts() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = fit(&world, 0.0).expect("fits");
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
    let gate = posting::verification_report(&world);
    assert!(gate.problems.is_empty() && gate.warnings.is_empty(), "{:?} {:?}", gate.problems, gate.warnings);
}

#[test]
fn the_jaws_close_on_milled_sides() {
    let (world, _) = job(true, Some(AlignPreset::FlipX));
    let cmd = fit(&world, 0.0).expect("fits");
    let (z, open) = seat(&cmd);
    assert!(near(z, 0.0) && near(open, 48.0) && near(cmd.location().pos.y, 24.0), "{z} {open} {:?}", cmd.location().pos);
    let (z, open) = seat(&fit(&world, 90.0).expect("fits turned"));
    assert!(near(z, 0.0) && near(open, 60.0), "{z} {open}");
    // Turned about Z: the faced side is up, the film under the contour is no stock.
    let (world, _) = job(true, Some(AlignPreset::TurnZ90));
    let (z, open) = seat(&fit(&world, 0.0).expect("fits"));
    assert!(near(z, 0.0) && near(open, 60.0), "{z} {open}");
    // On its side: the milled wall is the seat, the faced height is the width.
    let (world, mut h) = job(true, None);
    h.execute(&world, AlignPartToSetup::turn_by(&world, "Setup2", [90.0, 0.0, 0.0], TurnPivot::PartCentre).expect("side on"));
    let (z, open) = seat(&fit(&world, 0.0).expect("fits"));
    assert!(near(z, -10.5) && near(open, 27.0), "{z} {open}");
}

#[test]
fn the_jaws_close_on_the_band_between_them_not_on_a_wider_one_above() {
    // The sides milled 15 mm deep: turned over, 48 mm wide up to Z 15.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Sides", part(), contour(27.0, 12.0));
    let (z, open) = seat(&fit(&world, 0.0).expect("fits"));
    assert!(near(z, 0.0) && near(open, 48.0), "{z} {open}");
    // Jaws that reach past the shoulder close on the shoulder.
    let tall = InsertVise::new(&world, &low_vise(20.0), Some("Setup2"), VisePlacement::FitStock).expect("fits");
    assert!(near(seat(&tall).1, 53.72), "{:?}", tall.params());
}

#[test]
fn a_setup_with_a_stock_of_its_own_fits_as_before() {
    for sides in [false, true] {
        let (world, _) = job(sides, None);
        assert!(held_stock::held(&world, Some("Setup2")).expect("own").is_none());
        let (z, open) = seat(&fit(&world, 0.0).expect("fits"));
        assert!(near(z, 0.0) && near(open, 53.72), "{z} {open}");
    }
}

#[test]
fn a_stock_that_is_not_known_refuses_every_fit_by_name() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let name = vise_on_raw(&world, &mut h, 25.0);
    activate(&world, &mut h, "Setup1");
    h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("edit"));
    let par = Accessory::default_of("parallels").expect("parallels");
    let chuck = Accessory::default_of("three_jaw_chuck").expect("chuck");
    let place = AccessoryPlacement::UnderStockInVise { vise: name.clone(), above: 8.0 };
    let refusals = [
        fit(&world, 0.0).err(),
        SetVise::opening_from_stock(&world, &name).err().map(|e| e.to_string()),
        InsertAccessory::new(&world, &par, Some("Setup2"), place).err().map(|e| e.to_string()),
        InsertAccessory::new(&world, &chuck, Some("Setup2"), AccessoryPlacement::OnStock).err().map(|e| e.to_string()),
        SeatFixture::new(&world, &name).err().map(|e| e.to_string()),
        held_stock::box_to_hold(&world, Some("Setup2"), "the holder under").err().map(|e| e.message().to_owned()),
    ];
    for why in refusals {
        let why = why.expect("refused");
        assert!(why.contains("Setup1") && why.contains("not known") && why.contains("Top has no current toolpath"), "{why}");
    }
    // The refusal's own step works: generate it, and the fit reads 3 mm.
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("again"));
    assert!(near(seat(&fit(&world, 0.0).expect("fits")).0, 1.0));
}

#[test]
fn an_operation_of_the_setup_itself_does_not_make_its_stock_unknown() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    h.execute(&world, CreateOperation::new(&world, "Later", TOOL, part(), contour(27.0, 13.0)).expect("op"));
    assert!(near(seat(&fit(&world, 0.0).expect("fits")).0, 0.0));
}

/// The part with a 34 x 26 recess, 5 deep, in its top.
fn recessed() -> Mesh {
    let p = Point3::new;
    let ring = |x: f64, y: f64, z: f64| [p(-x, -y, z), p(x, -y, z), p(x, y, z), p(-x, y, z)];
    let (low, high, rim, floor) = (ring(30.0, 24.0, 0.0), ring(30.0, 24.0, 27.0), ring(17.0, 13.0, 27.0), ring(17.0, 13.0, 22.0));
    let mut t: Vec<Triangle> = Vec::new();
    let mut quad = |a, b, c, d| t.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    quad(low[3], low[2], low[1], low[0]);
    quad(floor[0], floor[1], floor[2], floor[3]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(low[i], low[j], high[j], high[i]);
        quad(high[i], high[j], rim[j], rim[i]);
        quad(rim[i], rim[j], floor[j], floor[i]);
    }
    Mesh::from_facets(t)
}

#[test]
fn a_part_with_a_pocket_in_its_seat_face_stands_on_the_rim() {
    let (world, mut h) = bare(Some(recessed()), Some(AlignPreset::FlipX), RAW);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    let mut p = retype_params(&face(22.0), OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepover, stepdown, .. } = &mut p {
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(50.0), None, Height::fixed(27.0), Height::fixed(22.0));
        (*stepover, *stepdown) = (4.0, 5.0);
    }
    op(&world, &mut h, "Hollow", part(), p);
    let held = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried");
    let middle = held.heights((-5.0, 5.0), (-5.0, 5.0)).expect("over the recess");
    assert!(near(middle.0, 5.0), "the recess was cut: {middle:?}");
    let (z, open) = seat(&fit(&world, 0.0).expect("fits"));
    assert!(near(z, 0.0) && near(open, 53.72), "{z} {open}");
}

#[test]
fn a_part_that_would_tip_is_refused_by_name() {
    // The outline of a 20 mm wide part at one end, 10 deep: turned over, the
    // rest of the block hangs in the air beside it.
    let end = cube(Point3::new(-32.0, -26.86, 0.0), Point3::new(-12.0, 26.86, 29.0));
    let (world, mut h) = bare(Some(end), Some(AlignPreset::FlipX), RAW);
    activate(&world, &mut h, "Setup1");
    let mut wide = contour(29.0, 19.0);
    if let OpParams::Contour { stepdown, .. } = &mut wide {
        *stepdown = 5.0;
    }
    op(&world, &mut h, "Step", part(), wide);
    let held = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried");
    let all = held.whole().expect("box");
    assert!(held.steady(all.min.z, &[((all.min.x, all.max.x), (all.min.y, all.max.y))]), "one slot beside the end leaves the far side standing");
    // Only the end counts as the seat: the weight is not over it.
    assert!(!held.steady(all.min.z, &[((all.min.x, all.min.x + 15.0), (all.min.y, all.max.y))]));
}

#[test]
fn parallels_carry_the_faced_side() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let p = low_vise(25.0);
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::FitStock).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let par = Accessory::default_of("parallels").expect("parallels");
    let place = AccessoryPlacement::UnderStockInVise { vise: vise.clone(), above: 8.0 };
    let cmd = InsertAccessory::new(&world, &par, Some("Setup2"), place).expect("fits");
    let Some(Accessory::Parallels { height, .. }) = cmd.params().cloned() else { panic!("parallels") };
    let rails = cmd.name().to_owned();
    h.execute(&world, cmd);
    // 27 mm of stock, its top 8 over the 25 mm jaws: 6 mm parallels.
    assert!(near(height, 6.0), "{height}");
    assert!(near(pose(&world, &vise).z, -6.0) && near(pose(&world, &rails).z, -6.0), "their tops at Z 0");
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    assert!(h.undo(&world));
    assert!(near(pose(&world, &vise).z, 0.0), "one undo takes the drop back");
}

#[test]
fn parallels_close_the_jaws_on_the_band_that_they_leave_between_them() {
    // 48 mm wide up to Z 15, 53.72 above; 20 mm jaws close on the shoulder
    // until parallels lift the part and they reach only to Z 12.
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Sides", part(), contour(27.0, 12.0));
    let cmd = InsertVise::new(&world, &low_vise(20.0), Some("Setup2"), VisePlacement::FitStock).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(near(opening(&world, &vise), 53.72));
    let par = Accessory::default_of("parallels").expect("parallels");
    let place = AccessoryPlacement::UnderStockInVise { vise: vise.clone(), above: 15.0 };
    let cmd = InsertAccessory::new(&world, &par, Some("Setup2"), place).expect("fits");
    h.execute(&world, cmd);
    assert!(near(opening(&world, &vise), 48.0) && near(pose(&world, &vise).y, 24.0), "{}", opening(&world, &vise));
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    assert!(h.undo(&world));
    assert!(near(opening(&world, &vise), 53.72), "one undo opens them again");
}

#[test]
fn a_vise_on_the_raw_block_holds_the_post_and_one_command_seats_it() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let name = vise_on_raw(&world, &mut h, 12.0);
    op(&world, &mut h, "Outline", part(), contour(27.0, 14.0));
    let lines = raw_lines(&world);
    assert!(lines.len() == 1 && lines[0].contains(&name) && lines[0].contains("2.000 mm up") && lines[0].contains("53.720 to 48.000"), "{lines:?}");
    assert!(posting::post_setup_unwritten(&world).is_err_and(|e| e.contains(FITTED_TO_RAW)));
    // Nothing moved, also not over a save and an open.
    let saved = project::save_text(&world).expect("save");
    let again = new_world();
    project::open(&again, &saved).expect("open");
    assert!(near(pose(&again, &name).z, -2.0) && near(opening(&again, &name), 53.72));
    assert_eq!(raw_lines(&again), lines, "an older project says it when it opens");

    let cmd = SeatFixture::new(&world, &name).expect("seats");
    assert!(near(pose(&world, &name).z, -2.0) && near(opening(&world, &name), 53.72), "planning changes nothing");
    h.execute(&world, cmd);
    let p = pose(&world, &name);
    assert!(near(p.z, 0.0) && near(p.y, 24.0) && near(opening(&world, &name), 48.0), "{p:?}");
    let gate = posting::verification_report(&world);
    assert!(gate.problems.is_empty() && gate.warnings.is_empty(), "{:?} {:?}", gate.problems, gate.warnings);
    let why = SeatFixture::new(&world, &name).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("stands at its stock already"), "{why}");
    assert!(h.undo(&world));
    assert!(near(pose(&world, &name).z, -2.0) && near(opening(&world, &name), 53.72), "one undo step");
    assert_eq!(raw_lines(&world), lines);
    assert!(h.redo(&world));
    assert!(raw_lines(&world).is_empty());
}

#[test]
fn a_vise_and_its_parallels_go_up_together() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let vise = vise_on_raw(&world, &mut h, 25.0);
    let pair = Accessory::Parallels { height: 5.0, thickness: 3.0, length: 100.0, spacing: 47.72 };
    // As the old fit left them: the pair's tops at the raw block's Z -2.
    h.execute(&world, camcraft_app::commands::MoveFixture::new(&world, &vise, at(0.0, 26.86, -7.0)).expect("drop"));
    let cmd = InsertAccessory::new(&world, &pair, Some("Setup2"), AccessoryPlacement::At(at(0.0, 0.0, -7.0))).expect("pair");
    let rails = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 21.0));
    let lines = raw_lines(&world);
    assert!(lines.len() == 1 && lines[0].contains("2.000 mm up"), "one line for the stack: {lines:?}");
    let cmd = SeatFixture::new(&world, &vise).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &vise).z, -5.0) && near(pose(&world, &rails).z, -5.0));
    // The real jaw top is Z 20 now, 18 before.
    assert!(posting::verification_gate(&world).is_empty(), "{:?}", posting::verification_gate(&world));
}

#[test]
fn facing_after_the_vise_was_placed_is_found() {
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), RAW);
    let cmd = fit(&world, 0.0).expect("no cut yet: the raw block is the stock");
    let name = cmd.name().to_owned();
    assert!(near(seat(&cmd).0, -2.0));
    h.execute(&world, cmd);
    assert!(seat_check::findings(&world).is_empty());
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    let found = seat_check::findings(&world);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].why == Why::RawBlock && near(found[0].up, 2.0), "{found:?}");
    assert!(raw_lines(&world).is_empty(), "no operation of Setup2 posts yet");
    let cmd = SeatFixture::new(&world, &name).expect("seats");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0));
}

#[test]
fn a_gap_that_is_not_the_raw_block_is_said_and_not_refused() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let p = low_vise(20.0).with_opening(53.72);
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, 26.86, -6.0))).expect("vise");
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 21.0));
    let gate = posting::verification_report(&world);
    assert!(gate.problems.is_empty(), "{:?}", gate.problems);
    assert!(gate.warnings.iter().any(|w| w.contains("6.000 mm up")), "{:?}", gate.warnings);
    // A block that fills the gap ends it.
    h.execute(&world, ImportModel::from_mesh("Rest", cube(Point3::new(-10.0, -10.0, -6.0), Point3::new(10.0, 10.0, 0.0))));
    h.execute(&world, TagFixture::new(&world, "Rest", Some("Setup2")).expect("tag"));
    let gate = posting::verification_report(&world);
    assert!(gate.warnings.is_empty(), "{:?}", gate.warnings);
}

#[test]
fn a_self_centering_vise_closes_on_the_milled_sides() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let p = vise::size("80 mm self-centering").expect("size").params(53.72);
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::FitStock).expect("fits");
    let (z, open) = seat(&cmd);
    assert!(near(z, 0.0) && near(open, 48.0) && near(cmd.location().pos.y, 0.0), "{z} {open}");
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, 0.0, -2.0))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = SeatFixture::new(&world, &name).expect("seats");
    assert_eq!(cmd.finding().why, Why::RawBlock);
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0) && near(opening(&world, &name), 48.0));
}

#[test]
fn a_chuck_closes_at_the_faced_side_of_a_bar() {
    let (world, mut h) = bare(
        Some(cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 27.0))),
        Some(AlignPreset::FlipX),
        StockShape::Cylinder { diameter: 50.0, height: 29.0 },
    );
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    let chuck = Accessory::default_of("three_jaw_chuck").expect("chuck");
    let place = |z: f64| AccessoryPlacement::At(at(0.0, 0.0, z));
    let cmd = InsertAccessory::new(&world, &chuck, Some("Setup2"), AccessoryPlacement::OnStock).expect("fits");
    let Some(Accessory::ThreeJawChuck(c)) = cmd.params().cloned() else { panic!("chuck") };
    assert!(near(cmd.location().pos.z, 0.0) && (c.grip_diameter - 50.0).abs() < 0.02, "{:?} {c:?}", cmd.location());
    let old = Accessory::ThreeJawChuck(c);
    let cmd = InsertAccessory::new(&world, &old, Some("Setup2"), place(-2.0)).expect("old place");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = SeatFixture::new(&world, &name).expect("seats");
    assert!(cmd.finding().why == Why::RawBlock && near(cmd.finding().up, 2.0), "{:?}", cmd.finding());
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0));
    assert!(seat_check::findings(&world).is_empty());
}

#[test]
fn a_mod_vise_closes_on_the_milled_sides_once_its_plate_is_seated() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    // C3 stands (2.5 in, 2.5 in) in from the corner; its face touches Y -24.
    let inch = 25.4;
    let params = plate::PlateParams::clone(&plate::preset("12 x 12 in").expect("preset").params);
    let corner = at(-3.5 * inch, -24.0 - fixed.face_offset - 2.5 * inch, -2.0);
    let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(corner)).expect("plate");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let why = PlaceModVisePair::new(&world, &name, &fixed, &adj, "C3", 0.0).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("2.000 mm higher"), "the plate is at the raw block: {why}");
    let cmd = SeatFixture::new(&world, &name).expect("seats the plate");
    h.execute(&world, cmd);
    assert!(near(pose(&world, &name).z, 0.0));
    let cmd = PlaceModVisePair::new(&world, &name, &fixed, &adj, "C3", 0.0).expect("fits");
    assert!(near(cmd.fit().opening, 48.0) && near(cmd.fit().fixed_gap, 0.0), "{:?}", cmd.fit());
    h.execute(&world, cmd);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

#[test]
fn mcp_verify_names_the_vise_and_seat_fixture_seats_it() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    let name = vise_on_raw(&world, &mut h, 12.0);
    let mut server = camcraft_app::mcp::Server::new();
    let dir = std::env::temp_dir().join(format!("camcraft-seat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("seat.camproj");
    std::fs::write(&file, project::save_text(&world).expect("save")).expect("write");
    let mut call = |tool: &str, args: serde_json::Value| {
        let msg = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
        server.handle(&msg).expect("a reply")["result"].clone()
    };
    let opened = call("open_project", serde_json::json!({ "path": file }));
    assert_ne!(opened["isError"], serde_json::json!(true), "{opened}");
    let got = call("seat_fixture", serde_json::json!({ "name": name }));
    let body = &got["structuredContent"];
    assert!(near(body["up"].as_f64().unwrap_or_default(), 2.0) && near(body["grip"].as_f64().unwrap_or_default(), 48.0), "{got}");
    let again = call("seat_fixture", serde_json::json!({ "name": name }));
    assert_eq!(again["isError"], serde_json::json!(true), "{again}");
    let _ = std::fs::remove_dir_all(&dir);
}
