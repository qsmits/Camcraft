//! The owner's second drill on the public interface plate.
//! Gate map: covers app::mcp, app::commands, app::operation::hole_proposal, app::cutting_law, app::project.
//! Provenance: CamCraft's own STEP fixture and operation commands.

use super::{Client, holes, num, wall_point};
use camcraft_app::commands::{ChangeTool, History, ImportModel, PasteOperation, turn_places::Places};
use camcraft_app::mcp::answer_live;
use camcraft_app::operation::OpParams;
use camcraft_app::{model, project, world::new_world};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};
use std::path::Path;

const PLATE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/models/plate/interface_plate_y.step");

fn plate() -> Client {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": PLATE, "name": "plate" }));
    c.ok("add_setup", json!({}));
    for tool in ["DR-0550", "DR-0800"] {
        c.ok("add_tool", json!({ "catalog": tool }));
    }
    c
}

#[test]
fn second_drill_gets_only_the_next_size() {
    let mut c = plate();
    let first = c.ok("add_operation", json!({ "kind": "Drill", "name": "H1", "source": "plate", "tool": "DR-0550" }));
    let second = c.ok("add_operation", json!({ "kind": "Drill", "name": "H2", "source": "plate", "tool": "DR-0800" }));
    let small = holes(&mut c, "drill");
    assert_eq!(small.len(), 8, "{first}, {second}");
    assert!(small.iter().all(|h| (num(h, "radius") * 2.0 - 5.5).abs() < 0.02));
    assert_eq!(first["hole_proposal"]["count"], small.len());
    let job = c.ok("get_job", json!({}));
    let other = job["operations"].as_array().unwrap().iter().find(|o| o["name"] == "H2").unwrap();
    let large = other["params"]["drill"]["holes"].as_array().unwrap();
    assert_eq!(large.len(), 4, "{second}");
    assert_eq!(second["hole_proposal"]["count"], large.len());
    let size = num(&second["hole_proposal"], "diameter_mm");
    assert!((size - 8.0).abs() < 0.02 && large.iter().all(|h| (num(h, "radius") * 2.0 - size).abs() < 0.02));
}

#[test]
fn spots_pilots_and_suppressed_operations_do_not_reserve_places() {
    let mut c = plate();
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    c.ok("add_operation", json!({ "kind": "Drill", "name": "H1", "source": "plate", "tool": "DR-0550" }));
    let small = holes(&mut c, "drill");
    assert_eq!(small.len(), 8);
    c.ok("set_operation_suppressed", json!({ "name": "H1", "suppressed": true }));
    for (name, tool, cycle) in [("Spot", "DR-0550", "spot"), ("Pilot", "DR-0400", "drill")] {
        c.ok(
            "add_operation",
            json!({
                "kind": "Drill", "name": name, "source": "plate", "tool": tool,
                "params": { "cycle": cycle, "holes": small }
            }),
        );
    }
    let cut = c.ok("add_operation", json!({ "kind": "Drill", "name": "Cut", "source": "auto", "tool": "DR-0550" }));
    assert_eq!(cut["hole_proposal"]["count"], 8, "{cut}");
    c.ok("edit_operation", json!({ "name": "Cut", "params": { "holes": [small[0]] } }));
    let partial = c.ok("add_operation", json!({ "kind": "Drill", "name": "Rest", "source": "plate", "tool": "DR-0550" }));
    assert_eq!(partial["hole_proposal"]["count"], 7, "exclude just one place: {partial}");
    c.ok("add_setup", json!({}));
    let other = c.ok("add_operation", json!({ "kind": "Drill", "name": "Other", "tool": "DR-0550" }));
    assert_eq!(other["hole_proposal"]["count"], 8, "{other}");
}

#[test]
fn all_made_leaves_the_next_drill_empty() {
    let mut c = plate();
    for (name, tool) in [("Small", "DR-0550"), ("Large", "DR-0800")] {
        c.ok("add_operation", json!({ "kind": "Drill", "tool": tool, "source": "plate", "name": name }));
    }
    // Leave only the two M8 minor bores. Each kind can claim them.
    for (kind, tool) in [("Thread", "TM-0600-P125"), ("Drill", "TAP-M8"), ("Bore", "EM-0300-2FL")] {
        c.ok("add_tool", json!({ "catalog": tool }));
        let out = c.ok("add_operation", json!({ "kind": kind, "tool": tool, "source": "plate", "name": "Last" }));
        assert_eq!(out["hole_proposal"]["count"], 2, "{tool}: {out}");
        let done = c.ok("add_operation", json!({ "kind": "Drill", "tool": "DR-0800", "source": "plate", "name": "H1" }));
        assert_eq!(done["hole_proposal"]["count"], 0, "{tool}: {done}");
        assert_eq!(done["hole_proposal"]["message"], "All holes have an operation. Pick holes in the view.");
        assert!(holes(&mut c, "drill").is_empty());
        c.ok("undo", json!({}));
        c.ok("undo", json!({}));
    }
}

#[test]
fn only_untouched_lists_follow_a_tool_swap_and_undo_restores_the_origin() {
    let mut c = plate();
    c.ok("add_operation", json!({ "kind": "Drill", "name": "H1", "source": "plate", "tool": "DR-0550" }));
    let small = holes(&mut c, "drill");
    assert_eq!(small.len(), 8);
    // Editing another field must not claim the proposal.
    c.ok("edit_operation", json!({ "name": "H1", "params": { "dwell": 0.1 } }));
    let change = json!({ "operation": "H1", "tool": "DR-0800" });
    c.ok("set_tool", change.clone());
    let large = holes(&mut c, "drill");
    assert_eq!(large.len(), 4);
    assert!(large.iter().all(|h| (num(h, "radius") - 4.0).abs() < 0.01));
    c.ok("undo", json!({}));
    assert_eq!(holes(&mut c, "drill"), small);
    for (action, patch) in [
        ("remove_picked_hole", json!({ "name": "H1", "at": wall_point(&small[0]) })),
        ("add_picked_hole", json!({ "name": "H1", "at": wall_point(&large[0]) })),
        ("edit_operation", json!({ "name": "H1", "params": { "holes": small } })),
        ("edit_operation", json!({ "name": "H1", "params": { "holes": [] } })),
        ("edit_operation", json!({ "name": "H1", "params": { "cross": [] } })),
    ] {
        c.ok(action, patch);
        let picked = holes(&mut c, "drill");
        c.ok("set_tool", change.clone());
        assert_eq!(holes(&mut c, "drill"), picked, "{action}");
        c.ok("undo", json!({}));
        c.ok("undo", json!({}));
        assert_eq!(holes(&mut c, "drill"), small, "{action}");
        c.ok("set_tool", change.clone());
        assert_eq!(holes(&mut c, "drill"), large, "{action}");
        c.ok("undo", json!({}));
    }
    c.ok("undo", json!({})); // dwell
    c.ok("undo", json!({})); // new operation
    for stated in [json!([]), json!([small[1], small[0]])] {
        let out = c.ok(
            "add_operation",
            json!({
                "kind": "Drill", "name": "H1", "source": "plate", "tool": "DR-0550", "params": { "holes": stated }
            }),
        );
        assert!(out.get("hole_proposal").is_none(), "{out}");
        c.ok("set_tool", change.clone());
        assert_eq!(json!(holes(&mut c, "drill")), stated);
        c.ok("undo", json!({}));
        c.ok("undo", json!({}));
    }
}

fn call(world: &World, history: &mut History, name: &str, args: Value) -> Value {
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let wire = answer_live(world, history, None, &line.to_string()).reply.expect("reply");
    let reply: Value = serde_json::from_str(&wire).expect("json");
    assert_eq!(reply["result"]["isError"], false, "{name}: {wire}");
    reply["result"]["structuredContent"].clone()
}

fn live_plate() -> (World, History) {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, ImportModel::new(Path::new(PLATE)).unwrap().renamed("plate"));
    call(&w, &mut h, "add_setup", json!({}));
    for tool in ["DR-0550", "DR-0800"] {
        call(&w, &mut h, "add_tool", json!({ "catalog": tool }));
    }
    call(&w, &mut h, "add_operation", json!({ "kind": "Drill", "name": "H1", "source": "plate", "tool": "DR-0550" }));
    (w, h)
}

fn list(world: &World, name: &str) -> Vec<camcraft_app::drilling::Hole> {
    let e = model::find_by_name(world, name).unwrap();
    let OpParams::Drill { holes, .. } = model::operation_of(world, &e).unwrap().params else { panic!("drill") };
    holes
}

#[test]
fn turn_paste_edit_and_undo_never_reuse_the_other_operations_list() {
    let (w, mut h) = live_plate();
    let small = list(&w, "H1");
    assert_eq!(small.len(), 8);
    call(&w, &mut h, "add_operation", json!({ "kind": "Drill", "name": "H2", "source": "plate", "tool": "DR-0800" }));
    let large = list(&w, "H2");
    assert_eq!(large.len(), 4);
    call(&w, &mut h, "remove_picked_hole", json!({ "name": "H2", "at": [10.0, 151.0, 7.5] }));
    let chosen = list(&w, "H2");
    assert_eq!(chosen.len(), 3);
    assert_eq!(list(&w, "H1"), small);
    let op = model::operation_of(&w, &model::find_by_name(&w, "H2").unwrap()).unwrap();
    let mut copy = camcraft_app::cutting_law::remembered(&w, &op);
    let places = Places::copy(&w, &copy);
    call(&w, &mut h, "turn_part", json!({ "deg": [0, 0, 90], "pivot": "part_centre" }));
    let first = list(&w, "H1");
    let second = list(&w, "H2");
    for (before, after) in [(&small, &first), (&chosen, &second)] {
        assert_eq!(before.len(), after.len());
        for (src, dst) in before.iter().zip(after) {
            assert!((dst.xy.x - (111.5 - src.xy.y)).abs() < 1e-5);
            assert!((dst.xy.y - (67.5 + src.xy.x)).abs() < 1e-5);
        }
    }
    let mut notes = Vec::new();
    places.place(&w, "Copy", &mut copy, &mut notes).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    h.execute(&w, PasteOperation::new(&w, "Copy", copy, notes).unwrap());
    assert_eq!(list(&w, "Copy"), second);
    call(&w, &mut h, "edit_operation", json!({ "name": "Copy", "params": { "holes": [] } }));
    assert!(list(&w, "Copy").is_empty());
    assert_eq!(list(&w, "H1"), first);
    assert_eq!(list(&w, "H2"), second);
    assert!(h.undo(&w));
    assert_eq!(list(&w, "Copy"), second);
    assert!(h.undo(&w));
    assert!(model::find_by_name(&w, "Copy").is_none());
    assert_eq!(list(&w, "H1"), first);
    assert_eq!(list(&w, "H2"), second);
    assert!(h.undo(&w));
    assert_eq!(list(&w, "H2"), chosen);
    assert_eq!(list(&w, "H1"), small);
    assert!(h.undo(&w));
    assert_eq!(list(&w, "H2"), large);
    assert_eq!(list(&w, "H1"), small);
}

#[test]
fn a_saved_proposal_follows_but_a_legacy_list_is_owned() {
    let (w, _) = live_plate();
    let mut file: Value = serde_json::from_str(&project::save_text(&w).unwrap()).unwrap();
    for legacy in [false, true] {
        if legacy {
            let item = file["entities"].as_array_mut().unwrap().iter_mut().find(|e| e["name"] == "H1").unwrap();
            item["operation"].as_object_mut().unwrap().remove("origins");
        }
        let reopened = new_world();
        project::open(&reopened, &file.to_string()).unwrap();
        call(&reopened, &mut History::default(), "set_tool", json!({ "operation": "H1", "tool": "DR-0800" }));
        assert_eq!(list(&reopened, "H1").len(), if legacy { 8 } else { 4 });
    }
}

#[test]
fn replacing_a_drill_in_place_changes_only_proposals_in_one_undo_step() {
    let (w, mut h) = live_plate();
    let small = list(&w, "H1");
    assert_eq!(small.len(), 8);
    let larger = model::tool_of(&w, &model::find_by_name(&w, "DR-0800").unwrap()).unwrap();
    for picked in [false, true] {
        if picked {
            let at = &small[0];
            call(
                &w,
                &mut h,
                "remove_picked_hole",
                json!({
                    "name": "H1", "at": [at.xy.x + at.radius, at.xy.y, 0.5 * (at.entry_z + at.floor_z)]
                }),
            );
        }
        let before = list(&w, "H1");
        h.execute(&w, ChangeTool::new(&w, "DR-0550", larger.clone()).unwrap());
        let next = list(&w, "H1");
        if picked {
            assert_eq!(next, before);
        } else {
            assert_eq!(next.len(), 4);
            assert!(next.iter().all(|hole| (hole.radius - 4.0).abs() < 0.01));
        }
        assert!(h.undo(&w));
        assert_eq!(list(&w, "H1"), before);
        let tool = model::tool_of(&w, &model::find_by_name(&w, "DR-0550").unwrap()).unwrap();
        assert_eq!(tool.diameter, 5.5);
    }
}

#[test]
fn resizing_a_shared_drill_never_assigns_the_same_holes_twice() {
    let (w, mut h) = live_plate();
    call(&w, &mut h, "add_operation", json!({ "kind": "Drill", "name": "H2", "source": "plate", "tool": "DR-0550" }));
    let small = list(&w, "H1");
    let pilot = list(&w, "H2");
    assert_eq!((small.len(), pilot.len()), (8, 4));
    assert!(pilot.iter().all(|hole| (hole.radius - 4.0).abs() < 0.01));
    let larger = model::tool_of(&w, &model::find_by_name(&w, "DR-0800").unwrap()).unwrap();
    h.execute(&w, ChangeTool::new(&w, "DR-0550", larger).unwrap());
    let lists = [list(&w, "H1"), list(&w, "H2")];
    let mut counts = lists.each_ref().map(Vec::len);
    counts.sort_unstable();
    assert_eq!(counts, [0, 4]);
    assert_eq!(lists[1], pilot, "the former pilot now makes these four holes");
    assert!(h.undo(&w));
    assert_eq!(list(&w, "H1"), small);
    assert_eq!(list(&w, "H2"), pilot);
}

#[test]
fn the_flipped_plates_counterbores_are_available_over_the_small_drilled_holes() {
    let mut c = plate();
    c.ok("turn_part", json!({ "deg": [180, 0, 0], "pivot": "part_centre" }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    let drill = c.ok("add_operation", json!({ "kind": "Drill", "name": "Open", "source": "plate", "tool": "DR-0550" }));
    assert_eq!(drill["hole_proposal"]["count"], 8);
    assert!((num(&drill["hole_proposal"], "diameter_mm") - 5.5).abs() < 0.02);
    let bore = c.ok("add_operation", json!({ "kind": "Bore", "name": "H1", "source": "plate", "tool": "EM-0600-4FL" }));
    assert_eq!(bore["hole_proposal"]["count"], 8, "{bore}");
    let rings = holes(&mut c, "bore");
    assert_eq!(rings.len(), 8);
    for ring in rings {
        assert!((num(&ring, "radius") - 4.5).abs() < 0.02, "{ring}");
        assert!((num(&ring, "entry_z") - num(&ring, "floor_z") - 5.0).abs() < 0.02, "{ring}");
        assert_eq!(ring["through"], false);
    }
}

#[path = "owner_sizes.rs"]
mod owner_sizes;
