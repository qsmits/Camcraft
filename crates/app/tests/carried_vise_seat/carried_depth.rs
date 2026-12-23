//! Raw-stock review 5 and 6. The same incoming piece that the vise sees.
//! Provenance: CamCraft's face and contour commands and a DXF circle in mm.

use super::*;
use camcraft_app::commands::{DxfOptions, ImportDxf, SetSetupStockSource};
use camcraft_app::setup_stock::StockSource;
use serde_json::{Value, json};

/// Centre the part on the blank's mid-plane so FlipX turns about the raw centre.
fn blank(dz: f64, flip: bool) -> (World, History) {
    let mesh = cube(Point3::new(-45.0, -25.0, 2.0), Point3::new(45.0, 25.0, dz - 2.0));
    let stock = StockShape::Box { dx: 100.0, dy: 60.0, dz };
    let (world, mut h) = bare(Some(mesh), None, stock);
    if flip {
        // V-Carve refuses an aligned setup. Turn in Setup1 and come
        // back to the model frame in Setup2, the same relative flip.
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup1", AlignPreset::FlipX).expect("turn"));
    } else {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    }
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Face", SrcRef::Stock, face(dz - 2.0));
    if dz == 20.0 {
        op(&world, &mut h, "Rim", part(), contour(18.0, 0.0));
    }
    activate(&world, &mut h, "Setup2");
    let b = held_stock::held(&world, Some("Setup2")).expect("known").expect("carried").whole().expect("piece");
    assert!(near(b.min.z, if flip { 2.0 } else { 0.0 }) && near(b.max.z, if flip { dz } else { dz - 2.0 }), "{b:?}");
    (world, h)
}

fn tool(world: &World, h: &mut History, name: &str) {
    let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
    h.execute(world, AddTool::new(world, name, t).expect("tool"));
}

fn stale(world: &World, h: &mut History) {
    activate(world, h, "Setup1");
    h.execute(world, EditOperationParams::new(world, "Face", face(2.5)).expect("deeper"));
    activate(world, h, "Setup2");
}

fn carve(world: &World, h: &mut History, top: f64, bottom: f64) -> Result<f64, String> {
    const DXF: &[u8] = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
        0\nCIRCLE\n8\nclosed\n10\n0\n20\n0\n40\n10\n0\nENDSEC\n0\nEOF\n";
    let profile = ImportDxf::from_bytes(world, None, "mark.dxf", DXF, &DxfOptions::default()).expect("profile");
    let src = SrcRef::Entity(profile.name().into());
    h.execute(world, profile);
    let bit = "CM-1000-90";
    tool(world, h, bit);
    let params = OpParams::VCarve {
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown: 5.0,
        feed: 800.0,
        plunge_feed: 200.0,
        flat_clear: false,
        flat_stepover: 0.25,
        tilt: None,
        picks: Default::default(),
    };
    h.execute(world, CreateOperation::new(world, "Carve", bit, src, params).map_err(|e| e.to_string())?);
    h.execute(world, GenerateOperation::new(world, "Carve").map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, "Carve").expect("operation");
    let tp = model::toolpath_of(world, &e).ok_or("no cached path")?;
    tp.path.moves.iter().map(|m| m.to.z).reduce(f64::min).ok_or_else(|| tp.path.notes.join("\n"))
}

#[test]
fn rank5_carve_cannot_break_through_the_faced_side() {
    let (world, mut h) = blank(5.0, true);
    let why = carve(&world, &mut h, 5.0, 1.0).expect_err("the tip would cross the faced bottom Z2");
    assert!(why.contains("stock bottom") && why.contains("2.000"), "{why}");
    assert!(posting::post_setup_unwritten(&world).is_err());
}

#[test]
fn rank5_carve_accepts_a_safe_depth_both_ways_up() {
    for (flip, top) in [(true, 5.0), (false, 3.0)] {
        let (world, mut h) = blank(5.0, flip);
        let floor = carve(&world, &mut h, top, 2.5).expect("valid top and bottom");
        assert!(near(floor, 2.5), "tip reached Z{floor}");
    }
}

#[test]
fn rank5_carve_needs_the_faced_bottom_to_be_known() {
    let (world, mut h) = blank(5.0, true);
    stale(&world, &mut h);
    let why = carve(&world, &mut h, 5.0, 2.5).expect_err("stale face");
    assert!(why.contains("Setup1"), "{why}");
}

fn pattern(world: &World, h: &mut History, top: Option<f64>) -> Value {
    let mut args = json!({
        "kind": "Drill", "name": "Blind", "tool": "DR-0600", "diameter": 6.0,
        "pattern": { "points": [[0.0, 0.0], [48.0, 0.0]] }, "depth": 5.0,
        "spot": { "tool": "DR-0400", "depth": 1.0 }
    });
    if let Some(top) = top {
        args["top"] = json!(top);
    }
    let req = json!({"jsonrpc":"2.0", "id":1, "method":"tools/call", "params":{"name":"add_hole_pattern","arguments":args}});
    let reply = camcraft_app::mcp::answer_live(world, h, None, &req.to_string()).reply.expect("reply");
    serde_json::from_str::<Value>(&reply).expect("JSON")["result"].clone()
}

#[test]
fn rank6_spot_and_blind_hole_start_on_the_remaining_top() {
    for (flip, top) in [(false, 18.0), (true, 20.0)] {
        let (world, mut h) = blank(20.0, flip);
        tool(&world, &mut h, "DR-0600");
        tool(&world, &mut h, "DR-0400");
        let reply = pattern(&world, &mut h, None);
        let made = &reply["structuredContent"];
        assert!(made["top"].as_f64().is_some_and(|z| (z - top).abs() < 1e-8), "expected Z{top}: {reply}");
        for (name, depth) in [("Blind spot", 1.0), ("Blind", 5.0)] {
            let e = model::find_by_name(&world, name).expect("operation");
            let op = model::operation_of(&world, &e).expect("parameters");
            let fields = project::params_to_json(&op.params);
            let first = &fields["drill"]["holes"][0];
            assert!(first["entry_z"].as_f64().is_some_and(|z| (z - top).abs() < 1e-8), "{fields}");
            assert!(first["floor_z"].as_f64().is_some_and(|z| (z - (top - depth)).abs() < 1e-8), "{fields}");
        }
        assert!(made["warning"].as_str().is_some_and(|s| s.contains("48.000")), "{reply}");
    }
}

#[test]
fn rank6_stale_face_requires_a_typed_mouth() {
    let (world, mut h) = blank(20.0, false);
    tool(&world, &mut h, "DR-0600");
    tool(&world, &mut h, "DR-0400");
    stale(&world, &mut h);
    let reply = pattern(&world, &mut h, None);
    assert_eq!(reply["isError"], json!(true), "{reply}");
    assert!(reply.to_string().contains("top"), "{reply}");
    assert!(model::find_by_name(&world, "Blind spot").is_none());
    let typed = pattern(&world, &mut h, Some(16.0));
    assert_eq!(typed["structuredContent"]["top"], json!(16.0), "{typed}");
}

#[test]
fn own_and_uncut_stock_keep_the_original_heights() {
    // The part centre differs from the blank centre. Keep the exact old
    // top on a copy, including when a flipped setup has no cuts ahead.
    let top = 20.125;
    for carry in [false, true] {
        let mesh = cube(Point3::new(-45.0, -25.0, 0.0), Point3::new(45.0, 25.0, 18.0));
        let raw = StockShape::Box { dx: 100.0, dy: 60.0, dz: top };
        let (world, mut h) = bare(Some(mesh), None, raw);
        if carry {
            h.execute(&world, AlignPartToSetup::preset(&world, "Setup1", AlignPreset::FlipX).expect("turn"));
        }
        activate(&world, &mut h, "Setup2");
        let raw_top = model::stock_world_aabb_for(&world, Some("Setup2")).expect("copy").max.z;
        tool(&world, &mut h, "DR-0600");
        tool(&world, &mut h, "DR-0400");
        let reply = pattern(&world, &mut h, None);
        let made = &reply["structuredContent"];
        assert_eq!(made["top"], json!(raw_top), "{reply}");
        assert!(made.get("warning").is_none(), "{reply}");
        assert!(h.undo(&world));
        let floor = carve(&world, &mut h, raw_top, raw_top - 0.5).expect("shallow carve");
        assert!(near(floor, raw_top - 0.5), "tip reached Z{floor}");
    }
}

#[test]
fn a_new_faced_bottom_invalidates_the_cached_carve() {
    use camcraft_app::operation::{OpStatus, status_of};

    let (world, mut h) = blank(5.0, true);
    carve(&world, &mut h, 5.0, 2.5).expect("initially safe");
    let e = model::find_by_name(&world, "Carve").expect("carve");
    assert_eq!(status_of(&world, &e), OpStatus::Ok);
    activate(&world, &mut h, "Setup1");
    h.execute(&world, EditOperationParams::new(&world, "Face", face(2.25)).expect("deeper"));
    h.execute(&world, GenerateOperation::new(&world, "Face").expect("generate"));
    activate(&world, &mut h, "Setup2");
    assert_eq!(status_of(&world, &e), OpStatus::Stale);
    let why = GenerateOperation::new(&world, "Carve").err().expect("new bottom Z2.75").to_string();
    assert!(why.contains("2.750"), "{why}");
}

#[test]
fn the_alignment_refusal_still_stops_a_carve_in_an_aligned_setup() {
    // Turning the receiving setup instead is a different case. Its
    // alignment guard already refuses the generation on the base.
    let stock = StockShape::Box { dx: 100.0, dy: 60.0, dz: 5.0 };
    let mesh = cube(Point3::new(-45.0, -25.0, 2.0), Point3::new(45.0, 25.0, 3.0));
    let (world, mut h) = bare(Some(mesh), Some(AlignPreset::FlipX), stock);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Face", SrcRef::Stock, face(3.0));
    activate(&world, &mut h, "Setup2");
    let why = carve(&world, &mut h, 5.0, 1.0).expect_err("aligned V-Carve");
    assert!(why.contains("V-Carve") && why.contains("aligned setup"), "{why}");
}
