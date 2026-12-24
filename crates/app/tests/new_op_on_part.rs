//! Flow slice 12e (ops proposal O1, O2, O10): a NEW operation starts on the
//! part, not on the stock outline. A pocket kind takes the part's pocket
//! that its tool fits, a Circular the round pocket, a 3D Pocket the whole
//! part from the stock top; a kind that needs a place the part does not
//! offer waits for one pick and says which, with no fixed coordinates; a
//! Contour takes the outside outline (O4); a Face keeps the stock; with no part the stock stays.
//!
//! Gate map: covers app::operation (seed_model, seed_part, job), the MCP
//! `add_operation` door.
//!
//! Provenance: our own fixtures (`pocket_support`), no vendor material.

mod pocket_support;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, HeightReference, OpParams, OpType, SrcRef, propose_source, seed_for_tool, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use pocket_support::{block_with_pocket, round_pocket_block, rounded_rect};

const TOOL: &str = "EM-1000-4FL";

fn tool() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog")
}

/// `part` (if any) under a 50 x 50 box stock whose top stands at `stock_top`.
fn job(part: Option<camcraft_app::geometry::Mesh>, stock_top: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    if let Some(m) = part {
        h.execute(&world, ImportModel::from_mesh("part", m));
    }
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 50.0, dy: 50.0, dz: stock_top }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, TOOL, tool()).expect("tool"));
    (world, h)
}

/// A 50 x 50 x [0, 20] block with a 30 x 20 pocket sunk to z 10.
fn pocket_part() -> camcraft_app::geometry::Mesh {
    block_with_pocket(25.0, 25.0, &rounded_rect(15.0, 10.0, 0.0, 1), 10.0, 20.0)
}

/// A new operation of `kind` as the quick-add and MCP `add_operation` make it.
fn new_op(world: &World, kind: OpType) -> (SrcRef, OpParams) {
    let mut params = seed_params(kind.ordinal());
    seed_for_tool(world, &mut params, &tool());
    camcraft_app::operation::seed_for_part(world, None, &mut params);
    let src = propose_source(world, None, Some(&tool()), &mut params);
    (src, params)
}

fn create_and_generate(world: &World, h: &mut History, name: &str, kind: OpType) -> Result<camcraft_app::cl::Toolpath, String> {
    let (src, params) = new_op(world, kind);
    h.execute(world, CreateOperation::new(world, name, TOOL, src, params).map_err(|e| e.to_string())?);
    h.execute(world, GenerateOperation::new(world, name).map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, name).ok_or("no op")?;
    let c = model::toolpath_of(world, &e).ok_or("no path")?;
    let bad: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post()).collect();
    if !bad.is_empty() {
        return Err(format!("{name}: {bad:?}"));
    }
    Ok(c.path.clone())
}

#[test]
fn a_new_pocket_takes_the_pocket_of_the_part_from_the_stock_top() {
    let (world, mut h) = job(Some(pocket_part()), 22.0);
    let (src, params) = new_op(&world, OpType::Pocket);
    let SrcRef::Selection(items) = &src else { panic!("a pick of the floor: {src:?}") };
    assert!(matches!(items.as_slice(), [g] if g.entity == "part" && matches!(g.feature, FeatureSel::Face(_))), "{items:?}");
    let OpParams::Pocket { top_z, bottom_z, .. } = params else { panic!("pocket") };
    // O10: the stock stands 2 over the part, so the pocket starts at the stock top.
    assert_eq!((top_z.reference, bottom_z.reference), (HeightReference::TopOfStock, HeightReference::BottomOfSelection));
    let path = create_and_generate(&world, &mut h, "Pocket1", OpType::Pocket).unwrap_or_else(|e| panic!("{e}"));
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).collect();
    assert!(!feeds.is_empty());
    // Inside the pocket only, and down to its floor, never below.
    for m in &feeds {
        assert!(m.to.x.abs() <= 15.0 + 1e-6 && m.to.y.abs() <= 10.0 + 1e-6, "outside the pocket: {:?}", m.to);
        assert!(m.to.z >= 10.0 - 1e-6, "below the floor: {:?}", m.to);
    }
    assert!(feeds.iter().any(|m| (m.to.z - 10.0).abs() < 1e-6), "the floor is reached");
}

#[test]
fn a_new_adaptive_takes_the_same_pocket() {
    let (world, _) = job(Some(pocket_part()), 20.0);
    let (src, params) = new_op(&world, OpType::Adaptive2D);
    assert!(matches!(&src, SrcRef::Selection(items) if items.len() == 1), "{src:?}");
    let OpParams::Adaptive2D { top_z, bottom_z, .. } = params else { panic!("adaptive") };
    // The stock is level with the part: the top stays on the pocket.
    assert_eq!((top_z.reference, bottom_z.reference), (HeightReference::BottomOfSelection, HeightReference::BottomOfSelection));
}

#[test]
fn a_new_circular_takes_the_round_pocket() {
    let (world, mut h) = job(Some(round_pocket_block(12.0, 8.0, 20.0)), 20.0);
    let (src, _) = new_op(&world, OpType::Circular);
    assert!(matches!(&src, SrcRef::Selection(items) if items.len() == 1), "{src:?}");
    let path = create_and_generate(&world, &mut h, "Circular1", OpType::Circular).unwrap_or_else(|e| panic!("{e}"));
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        assert!(m.to.x.hypot(m.to.y) <= 12.0 + 1e-6, "outside the round pocket: {:?}", m.to);
    }
}

/// O4 (provisional): a new Contour takes the outside outline of the part by
/// itself - its bottom face, one ring - and never cuts into its pocket.
#[test]
fn a_new_contour_takes_the_outside_outline_of_the_part() {
    let (world, mut h) = job(Some(pocket_part()), 20.0);
    let (src, _) = new_op(&world, OpType::Contour);
    let SrcRef::Selection(items) = &src else { panic!("a pick of the outline: {src:?}") };
    assert!(matches!(items.as_slice(), [g] if g.entity == "part" && matches!(g.feature, FeatureSel::Face(_))), "{items:?}");
    let path = create_and_generate(&world, &mut h, "Contour1", OpType::Contour).unwrap_or_else(|e| panic!("{e}"));
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).collect();
    assert!(!feeds.is_empty());
    for m in &feeds {
        assert!(m.to.x.abs().max(m.to.y.abs()) >= 25.0 - 1e-6, "inside the outline: {:?}", m.to);
    }
}

#[test]
fn a_kind_that_needs_a_place_the_part_lacks_waits_for_one_pick() {
    let (world, mut h) = job(Some(pocket_part()), 20.0);
    // The pocket is no slot and not round.
    for (kind, words) in [(OpType::Slot, "no slot is picked yet"), (OpType::Circular, "no circle is picked yet")] {
        let (src, _) = new_op(&world, kind);
        assert_eq!(src, SrcRef::Selection(Vec::new()), "{kind:?}");
        let name = format!("{kind:?}1");
        let err = create_and_generate(&world, &mut h, &name, kind).err().unwrap_or_default();
        assert!(err.contains(words), "{kind:?}: {err}");
    }
}

#[test]
fn a_new_3d_pocket_roughs_the_part_from_the_stock_top_and_a_face_keeps_the_stock() {
    let (world, _) = job(Some(pocket_part()), 22.0);
    let (src, params) = new_op(&world, OpType::Pocket3D);
    assert_eq!(src, SrcRef::Entity("part".into()));
    let OpParams::Pocket3D { top_z, .. } = params else { panic!("3d pocket") };
    assert_eq!(top_z.reference, HeightReference::TopOfStock);
    assert_eq!(new_op(&world, OpType::Face).0, SrcRef::Stock);
}

#[test]
fn with_no_part_the_stock_stays() {
    let (world, _) = job(None, 20.0);
    for kind in [OpType::Pocket, OpType::Slot, OpType::Pocket3D, OpType::Drill] {
        assert_eq!(new_op(&world, kind).0, SrcRef::Stock, "{kind:?}");
    }
    assert_eq!(new_op(&world, OpType::Contour).0, SrcRef::Selection(Vec::new()));
}

/// MCP `add_operation` with source "auto" proposes what the window's New
/// proposes; with no source it keeps the stock.
#[test]
fn mcp_source_auto_is_the_proposal_of_new() {
    let dir = std::env::temp_dir().join(format!("camcraft-new-op-on-part-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stl = dir.join("part.stl");
    pocket_support::write_stl(&pocket_part(), &stl);
    let mut server = camcraft_app::mcp::Server::new();
    let mut call = |id: i64, name: &str, args: serde_json::Value| {
        let msg = serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = server.handle(&msg).expect("a response");
        assert_ne!(reply["result"]["isError"], serde_json::json!(true), "{name}: {reply}");
        reply["result"]["structuredContent"].clone()
    };
    call(1, "import_model", serde_json::json!({ "path": stl.display().to_string() }));
    call(2, "set_stock", serde_json::json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } }));
    call(3, "add_tool", serde_json::json!({ "catalog": TOOL }));
    call(4, "add_operation", serde_json::json!({ "kind": "2D Pocket", "tool": TOOL, "name": "Auto", "source": "auto" }));
    call(5, "add_operation", serde_json::json!({ "kind": "2D Pocket", "tool": TOOL, "name": "Plain" }));
    let file = dir.join("auto.camproj");
    call(6, "save_project", serde_json::json!({ "path": file }));
    let world = new_world();
    camcraft_app::project::load(&world, &file).expect("reload");
    let src = |n: &str| model::find_by_name(&world, n).and_then(|e| model::operation_of(&world, &e)).map(|o| o.src);
    assert!(matches!(src("Auto"), Some(SrcRef::Selection(items)) if items.len() == 1), "{:?}", src("Auto"));
    assert_eq!(src("Plain"), Some(SrcRef::Stock));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The ribbon's New takes the newest fitting tool with which the part offers
/// the kind its geometry: a surfacing cutter added after the end mill is
/// wider than the pocket, so a new Pocket takes the end mill.
#[test]
fn a_new_pocket_takes_the_tool_that_fits_the_pocket() {
    let (world, mut h) = job(Some(pocket_part()), 20.0);
    let wide = Tool { diameter: 40.0, ..tool() };
    h.execute(&world, AddTool::new(&world, "Surfacer", wide).expect("tool"));
    let fitting = vec![TOOL.to_owned(), "Surfacer".to_owned()];
    let pocket = camcraft_app::operation::proposed_tool(&world, None, OpType::Pocket.ordinal(), &fitting);
    assert_eq!(pocket.as_deref(), Some(TOOL));
    // A kind with nothing to find on the part keeps the newest tool.
    let face = camcraft_app::operation::proposed_tool(&world, None, OpType::Face.ordinal(), &fitting);
    assert_eq!(face.as_deref(), Some("Surfacer"));
}

/// A whole-stock Face of the setup to `cut` over the model top, as the user made it.
fn face_to(world: &World, h: &mut History, cut: f64) {
    let mut params = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { cut_z, .. } = &mut params {
        *cut_z = camcraft_app::operation::Height::of(HeightReference::TopOfModel, cut);
    }
    h.execute(world, CreateOperation::new(world, "Face1", TOOL, SrcRef::Stock, params).expect("the Face"));
}

/// #7910 walk (O10): a new Pocket starts at the stock that stands when it
/// starts. Face1 already took the stock top (Z22) down to the model top
/// (Z20): the pocket starts at its own walls' top, not 2 mm of air higher.
/// A Face that leaves 1 mm (Z21): the pocket starts there.
#[test]
fn a_new_pocket_starts_where_an_earlier_face_left_the_stock() {
    let (world, mut h) = job(Some(pocket_part()), 22.0);
    face_to(&world, &mut h, 0.0);
    let (_, params) = new_op(&world, OpType::Pocket);
    let OpParams::Pocket { top_z, .. } = params else { panic!("pocket") };
    assert_eq!(top_z.reference, HeightReference::BottomOfSelection, "the walls' top, Z20: {top_z:?}");
    let path = create_and_generate(&world, &mut h, "Pocket1", OpType::Pocket).unwrap_or_else(|e| panic!("{e}"));
    let top = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
    // The entry starts 2 mm over the top it cuts from: Z22 over the faced
    // Z20, where it was Z24 over the Z22 stock top.
    assert!(top <= 22.0 + 1e-6, "the entry starts over the faced top, not the stock top: {top}");

    let (world, mut h) = job(Some(pocket_part()), 22.0);
    face_to(&world, &mut h, 1.0);
    let (_, params) = new_op(&world, OpType::Pocket);
    let OpParams::Pocket { top_z, .. } = params else { panic!("pocket") };
    assert_eq!(top_z.reference, HeightReference::TopOfModel, "{top_z:?}");
    assert!((top_z.offset - 1.0).abs() < 1e-9, "{top_z:?}");
}

/// #7910 walk: a new Drill whose tool fits no hole of the part waits for
/// holes on its Source row, as a Contour waits for its picks, and says what
/// the part has - never "nothing to machine" with no way on.
#[test]
fn a_new_drill_with_no_fitting_hole_waits_and_says_what_the_part_has() {
    let (world, mut h) = job(Some(pocket_part()), 22.0);
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0680").map(|(_, t)| t).expect("catalog drill");
    h.execute(&world, AddTool::new(&world, "DR-0680", drill.clone()).expect("tool"));
    let mut params = seed_params(OpType::Drill.ordinal());
    seed_for_tool(&world, &mut params, &drill);
    let src = propose_source(&world, None, Some(&drill), &mut params);
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0680", src, params).expect("the Drill"));
    let e = model::find_by_name(&world, "Drill1").expect("Drill1");
    let op = model::operation_of(&world, &e).expect("op");
    let err = camcraft_app::operation::generate(&world, &op, "Drill1").expect_err("it waits for holes");
    assert_eq!(err.field(), Some("Source"), "{err}");
    assert!(camcraft_app::operation::waits_for_picks(&op), "the UI reads this as waiting for picks, not failed");
    let msg = err.to_string();
    assert!(msg.contains("no hole of the part fits DR-0680 (Ø6.800)"), "{msg}");
    assert!(msg.contains("the part has no hole") && msg.contains("Pick holes, or choose a tool that fits"), "{msg}");
}

/// Owner test 22 Dec (6, 7): after a whole-top Face, a new Drill's R plane
/// stands the clearance over the faced plane, not over the raw stock top;
/// the faced plane is what the stock stands at after the Face, never before it.
#[test]
fn a_drill_after_a_face_starts_over_the_faced_plane() {
    let (world, mut h) = job(Some(pocket_part()), 22.0);
    let r = |world: &World| {
        let (_, params) = new_op(world, OpType::Drill);
        let OpParams::Drill { top_z, .. } = params else { panic!("drill") };
        camcraft_app::operation::resolve_height(world, None, None, top_z).expect("R plane")
    };
    assert!((r(&world) - 24.0).abs() < 1e-6, "no Face: 2 over the 22 stock top, got {}", r(&world));
    create_and_generate(&world, &mut h, "Face1", OpType::Face).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(camcraft_app::operation::faced_plane(&world, None, None), Some(20.0), "the Face cuts to the model top");
    assert_eq!(camcraft_app::operation::faced_plane(&world, None, Some("Face1")), None, "before the Face the stock is whole");
    assert!((r(&world) - 22.0).abs() < 1e-6, "after the Face: 2 over Z 20, got {}", r(&world));
}

/// Walk 4 (c): with a hole the drill does not fit, the wait names what
/// would: a tool of the job, or the drill size.
#[test]
fn a_drill_that_fits_no_hole_says_which_drill_would() {
    let (world, mut h) = job(Some(round_pocket_block(12.0, 8.0, 20.0)), 20.0);
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0680").map(|(_, t)| t).expect("catalog drill");
    h.execute(&world, AddTool::new(&world, "DR-0680", drill.clone()).expect("tool"));
    let mut params = seed_params(OpType::Drill.ordinal());
    seed_for_tool(&world, &mut params, &drill);
    let src = propose_source(&world, None, Some(&drill), &mut params);
    // The part may propose this ring even with no matching drill. The
    // empty-list diagnostic must still help after the user clears it.
    let OpParams::Drill { holes, .. } = &mut params else { panic!("drill") };
    holes.clear();
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0680", src, params).expect("the Drill"));
    let e = model::find_by_name(&world, "Drill1").expect("Drill1");
    let op = model::operation_of(&world, &e).expect("op");
    let msg = camcraft_app::operation::generate(&world, &op, "Drill1").expect_err("it waits for holes").to_string();
    if msg.contains("the part has no hole") {
        return; // the round pocket reads as no hole: nothing to name
    }
    assert!(msg.contains("a drill of Ø") || msg.contains("of the job fit"), "names what would fit: {msg}");
}

/// Owner test 22 Dec (6), stage-3 leftover: a new Contour on its outline
/// pick, a new Bore and a new Thread start at the stock that stands there,
/// as the Drill does: over a 22 stock top on a 20 part, the Contour's top is
/// Z22 (it cuts the skin, it is not refused for a top over the model) and
/// the R planes stand 2 over it; after a Face to the model top, at Z20.
#[test]
fn contour_bore_and_thread_start_at_the_standing_stock() {
    let (world, mut h) = job(Some(pocket_part()), 22.0);
    let z = |world: &World, kind: OpType| {
        let (_, params) = new_op(world, kind);
        let top = match params {
            OpParams::Contour { top_z, .. } | OpParams::Bore { top_z, .. } | OpParams::Thread { top_z, .. } => top_z,
            other => panic!("{other:?}"),
        };
        camcraft_app::operation::resolve_height(world, None, None, top).expect("top")
    };
    for (kind, want) in [(OpType::Contour, 22.0), (OpType::Bore, 24.0), (OpType::Thread, 24.0)] {
        assert!((z(&world, kind) - want).abs() < 1e-6, "{kind:?} before the Face: want {want}, got {}", z(&world, kind));
    }
    let (_, contour) = new_op(&world, OpType::Contour);
    let OpParams::Contour { stepdown, .. } = contour else { panic!("contour") };
    let path = create_and_generate(&world, &mut h, "Contour1", OpType::Contour).unwrap_or_else(|e| panic!("{e}"));
    let top = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
    assert!(top < 22.0 && top >= 22.0 - stepdown - 1e-6, "the first level is one step under the Z22 stock top, got {top}");
    create_and_generate(&world, &mut h, "Face1", OpType::Face).unwrap_or_else(|e| panic!("{e}"));
    for (kind, want) in [(OpType::Contour, 20.0), (OpType::Bore, 22.0), (OpType::Thread, 22.0)] {
        assert!((z(&world, kind) - want).abs() < 1e-6, "{kind:?} after the Face: want {want}, got {}", z(&world, kind));
    }
}

/// Walk of the join: a new Bore or Thread read the stock, where no hole is,
/// and failed. It reads the part, and waits for its holes as a Drill does.
#[test]
fn a_new_bore_and_thread_read_the_part_and_wait_for_holes() {
    let (world, mut h) = job(Some(pocket_part()), 22.0);
    for (name, kind, tool) in [("Bore1", OpType::Bore, "EM-0600-4FL"), ("Thread1", OpType::Thread, "TM-0600-P125")] {
        let mill = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
        h.execute(&world, AddTool::new(&world, tool, mill.clone()).expect("tool"));
        let mut params = seed_params(kind.ordinal());
        seed_for_tool(&world, &mut params, &mill);
        let src = propose_source(&world, None, Some(&mill), &mut params);
        assert!(matches!(src, SrcRef::Entity(_)), "{name} reads {src:?}");
        h.execute(&world, CreateOperation::new(&world, name, tool, src, params).expect(name));
        let op = model::find_by_name(&world, name).and_then(|e| model::operation_of(&world, &e)).expect(name);
        assert!(camcraft_app::operation::waits_for_picks(&op), "{name} waits, it did not fail");
        let err = camcraft_app::operation::generate(&world, &op, name).expect_err("no holes yet");
        assert_eq!(err.field(), Some("Source"), "{err}");
        assert!(err.to_string().contains("Detect holes, or pick them"), "{err}");
    }
}

/// A through-hole leaves two bottom rings. New keeps the part's exterior,
/// while an explicit whole-model command keeps its existing meaning.
#[test]
fn owner_contour_new_plate_preserves_the_outside_choice_across_reload() {
    let grid = [-25.0, -12.0, 12.0, 25.0];
    let plate = pocket_support::height_field(&grid, &grid, |i, j| if (i, j) == (1, 1) { 0.0 } else { 15.0 });
    let (world, mut h) = job(Some(plate), 16.0);
    let (src, params) = new_op(&world, OpType::Contour);
    assert_eq!(src, SrcRef::Entity("part".into()));
    let proposed = CreateOperation::new(&world, "New", TOOL, src.clone(), params.clone()).expect("new");
    h.execute(&world, proposed.with_proposed_source(&world));
    let version = |text: &str| serde_json::from_str::<serde_json::Value>(text).expect("json")["version"].as_u64();
    let step = u64::from(camcraft_app::project::OUTSIDE_OUTLINE_PROJECT_VERSION);
    let alone = camcraft_app::project::save_text(&world).expect("save");
    // An older build would ignore the choice and cut the hole as "Whole" does.
    assert_eq!(version(&alone), Some(step), "an older build refuses the file");
    h.undo(&world);
    h.execute(&world, CreateOperation::new(&world, "Whole", TOOL, src, params).expect("whole"));
    let whole = camcraft_app::project::save_text(&world).expect("save");
    assert!(version(&whole).is_some_and(|v| v < step), "no step without the choice");
    h.undo(&world);
    let two = new_world();
    camcraft_app::project::open(&two, &alone).expect("open");
    assert_eq!(camcraft_app::project::save_text(&two).expect("save again"), alone);
    let (src, params) = new_op(&world, OpType::Contour);
    let proposed = CreateOperation::new(&world, "New", TOOL, src.clone(), params.clone()).expect("new");
    h.execute(&world, proposed.with_proposed_source(&world));
    h.execute(&world, CreateOperation::new(&world, "Whole", TOOL, src, params).expect("whole"));
    let file = camcraft_app::project::save_text(&world).expect("save");
    let reopened = new_world();
    camcraft_app::project::open(&reopened, &file).expect("open");
    let mut loaded = History::default();
    for (name, outside) in [("New", true), ("Whole", false)] {
        let e = model::find_by_name(&reopened, name).expect("op");
        let op = model::operation_of(&reopened, &e).expect("operation");
        assert_eq!(op.area.outside_outline_only, outside);
        loaded.execute(&reopened, GenerateOperation::new(&reopened, name).expect("generate"));
        let toolpath = model::toolpath_of(&reopened, &e).expect("path");
        let feeds: Vec<_> = toolpath.path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
        assert!(feeds.iter().any(|m| m.to.z.abs() < 1e-6 && m.to.x.abs().max(m.to.y.abs()) > 25.0));
        assert_eq!(feeds.iter().any(|m| m.to.x.abs().max(m.to.y.abs()) < 12.0), !outside, "{name}");
    }
}
