//! #3183: a tabbed wire cut in a plate that an earlier setup drilled. A through
//! hole between the tab and the plate takes the steel that holds the tab away,
//! so the post is refused; a small spot leaves it; a drilling without a
//! toolpath is refused by name, for its holes have no known place.
//! The fixture's conditions are SYNTHETIC (invented numbers, #290 D10).
//!
//! Gate map: covers app::operation (wire_verify), app::start_hole_tie.
//! Provenance: our own tests over our own synthetic fixture.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupMachine, SetSetupStockSource, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{Height, OpParams, SrcRef, WireContourOp, WireSide, WireTabs};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

fn machine() -> String {
    let mut v: serde_json::Value = serde_json::from_str(include_str!("edm/wire-iso-fixture.mch")).expect("fixture json");
    let conds = v["edm"]["conditions"].as_array_mut().expect("conditions");
    conds.push(serde_json::json!({ "id": "C120", "name": "synthetic cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough", "notes": "SYNTHETIC" }));
    v.to_string()
}

/// A punch of 40 x 20 in a plate of 60 x 40 x 12 with one 2 mm tab at X0 Y-10.
/// Setup1 drills an 8 mm hole at X0 Y-14.05 to `floor` (`None`: no drilling);
/// Setup2 cuts the punch in a block of its own.
fn refusals(floor: Option<f64>, generate: bool) -> Vec<String> {
    let w: World = new_world();
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("shape", cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0))));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, Location::default()).expect("stock"));
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    if let Some(floor) = floor {
        let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0800").expect("a drill").1;
        h.execute(&w, AddTool::new(&w, "DR-0800", t).expect("drill"));
        let drill = OpParams::Drill {
            deep_peck: None,
            break_through: None,
            break_through_from: Default::default(),
            clearance_z: Height::fixed(22.0),
            retract_z: None,
            top_z: Height::fixed(12.0),
            bottom_z: Some(Height::fixed(floor)),
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 120.0,
            plunge_feed: 80.0,
            holes: vec![Hole { xy: Point2::new(0.0, -14.05), radius: 4.0, entry_z: 12.0, floor_z: floor, through: floor < 0.0, stepped: false }],
            cross: vec![],
            picks: Default::default(),
        };
        h.execute(&w, CreateOperation::new(&w, "Drill1", "DR-0800", SrcRef::Stock, drill).expect("Drill1"));
        if generate {
            h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("drills"));
        }
    }
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupMachine::new(&w, "Setup2", Some(("wire-iso.mch".into(), Some(parse_mch(&machine()).expect("mch"))))).expect("wire machine"));
    h.execute(&w, AddTool::new(&w, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    if let Ok(own) = SetSetupStockSource::new(&w, "Setup2", StockSource::Own) {
        h.execute(&w, own);
    }
    let punch = OpParams::WireContour(WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side: WireSide::Punch,
        picks: PathPicks { start: vec![PathPick::xy(Point2::new(-25.0, 0.0))], exit: Vec::new(), tabs: Vec::new() },
        tabs: Some(WireTabs { count: Some(1), width: Some(2.0), at: vec![[0.0, -10.0]], cutoff_condition: "C120".into() }),
        capture: false,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: camcraft_app::operation::DEFAULT_CLEARANCE,
        skims: Vec::new(),
        sharp_corners: true,
    });
    h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), punch).expect("Punch1"));
    h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("generates"));
    posting::wire_clause(&w).problems
}

#[test]
fn a_drilled_hole_beside_the_tab_takes_its_hold_away() {
    assert!(refusals(None, true).is_empty(), "the full plate holds: {:?}", refusals(None, true));
    // Through, and to Z6 of 12: a blind hole is taken out at every height.
    for floor in [-3.0, 6.0] {
        let said = refusals(Some(floor), true).join("\n");
        assert!(said.contains("Punch1: wire slug:") && said.contains("the tabs do not hold it"), "to Z{floor}: {said}");
    }
    // A spot of 0.6 mm is a cone of 2 mm.
    assert!(refusals(Some(11.4), true).is_empty(), "{:?}", refusals(Some(11.4), true));
}

#[test]
fn a_drilling_without_a_toolpath_leaves_the_hold_not_judged() {
    let said = refusals(Some(-3.0), false).join("\n");
    assert!(said.contains("the hold of the tabs is not judged: the holes of Drill1 cannot be placed"), "{said}");
}
