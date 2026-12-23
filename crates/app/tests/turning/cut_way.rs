//! #8351: a turning operation cuts the way its tool points, from the
//! document to the posted program. The default insert (orientation 2)
//! starts in front of the free end and feeds toward the chuck; orientation
//! 1 cuts away from it; a tool that cannot follow the profile is refused by
//! name, and the post refuses a path of the wrong way whoever made it. The
//! first rapid of an operation never goes from the tool before it to a
//! point beside the bar. #8352: the fixture check reads the insert from its
//! real nose and turning steel revolved.
//!
//! Gate map (M4.4): covers camcraft_app::operation (generate, turning_stock,
//! turning_pick_steel, stamp_tool), camcraft_app::posting (nose,
//! lathe_approach), camcraft_app::fixture_struck.
//! Lane shape (M4.4): all tests here run in seconds.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::chuck::Grip;
use camcraft_app::accessory::{Accessory, JawChuck};
use camcraft_app::cl::{Move, MoveKind, PathBuilder, Toolpath};
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, ChangeTool, CreateOperation, GenerateOperation, History, ImportModel, InsertAccessory, LoadMachine,
    SelectPost, SetStock, SetWcsOrigin,
};
use camcraft_app::geometry::{Mesh, Point3, IDENTITY_Q};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::posting::{self, nose};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

use super::common::bore::*;

const INSERT: &str = "TN-1600-0R8";
/// The program's Z0: the front face of the part.
const ZERO: f64 = 40.0;

fn h(v: f64) -> Height {
    Height::fixed(v)
}

/// Diameter 40 for 20 mm, then diameter 30 to the front face.
fn step() -> Mesh {
    revolve(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (15.0, 20.0), (15.0, ZERO), (0.0, ZERO)])
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: IDENTITY_Q }
}

/// `part` in a 44 mm bar from `bottom` to 2 mm past its front face, on a
/// lathe with the Fanuc lathe post, G54 on the axis at that face.
fn doc(part: Mesh, bottom: f64) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let stock = StockShape::Cylinder { diameter: 44.0, height: ZERO + 2.0 - bottom };
    history.execute(&world, SetStock::new(&world, stock, at(0.0, 0.0, bottom)).expect("bar"));
    history.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(machine("lathe"))).expect("lathe"));
    history.execute(&world, SelectPost::new(&world, PostRef::Named("Fanuc Lathe".into())).expect("lathe post"));
    add_tool(&world, &mut history, INSERT);
    history.execute(&world, ImportModel::from_mesh("part", part));
    history.execute(&world, SetWcsOrigin::new(&world, at(0.0, 0.0, ZERO)).expect("G54"));
    (world, history)
}

fn orient(world: &World, history: &mut History, tool: &str, q: u8) {
    let mut t = model::tool_of(world, &model::find_by_name(world, tool).expect("tool")).expect("a tool");
    t.orientation = Some(q);
    history.execute(world, ChangeTool::new(world, tool, t).expect("an orientation"));
}

fn rough() -> OpParams {
    OpParams::ProfileRough {
        tolerance: 0.05, clearance_z: h(67.0), top_z: h(ZERO), bottom_z: h(0.0), stepdown: 0.5, stock_to_leave: 0.25,
        feed: 1200.0, plunge_feed: 300.0, picks: Default::default(),
    }
}

fn finish() -> OpParams {
    OpParams::ProfileFinish {
        tolerance: 0.05, clearance_z: h(67.0), top_z: h(ZERO), bottom_z: h(0.0), feed: 1200.0, plunge_feed: 300.0, picks: Default::default(),
    }
}

fn multi() -> OpParams {
    OpParams::MultiPassTurning {
        tolerance: 0.05, clearance_z: h(67.0), top_z: h(ZERO), bottom_z: h(0.0), stepdown: 0.5, stock_to_leave: 0.25, passes: 3,
        feed: 1200.0, plunge_feed: 300.0, picks: Default::default(),
    }
}

fn run(world: &World, history: &mut History, name: &str, tool: &str, params: OpParams) -> Result<(), String> {
    history.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("part".into()), params).expect("create"));
    history.execute(world, GenerateOperation::new(world, name).map_err(|e| e.to_string())?);
    match status(world, name) {
        OpStatus::Ok => Ok(()),
        other => Err(format!("{other:?}")),
    }
}

fn post(world: &World, tag: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft-8351-{tag}-{}.nc", std::process::id()));
    let r = posting::post_setup(world, &out).map(|p| p.program);
    let _ = std::fs::remove_file(&out);
    r
}

/// The motion lines of a program as (G word, X, Z), modal X and Z kept.
fn motion(text: &str) -> Vec<(String, f64, f64)> {
    let (mut x, mut z) = (f64::NAN, f64::NAN);
    let mut out = Vec::new();
    for l in text.lines().filter(|l| l.starts_with("G00 ") || l.starts_with("G01 ")) {
        let word = |c: char| l.split(' ').find_map(|w| w.strip_prefix(c)).and_then(|v| v.trim_end_matches('.').parse::<f64>().ok());
        x = word('X').unwrap_or(x);
        z = word('Z').unwrap_or(z);
        out.push((l[..3].to_owned(), x, z));
    }
    out
}

/// The feed of a program toward the free end and toward the chuck (mm).
fn feeds(text: &str) -> (f64, f64) {
    let m = motion(text);
    let dz: Vec<f64> = m.windows(2).filter(|w| w[1].0 == "G01").map(|w| w[1].2 - w[0].2).collect();
    (dz.iter().filter(|d| **d > 0.0).sum(), -dz.iter().filter(|d| **d < 0.0).sum::<f64>())
}

#[test]
fn the_default_insert_posts_every_pass_toward_the_chuck() {
    for (name, params) in [("rough", rough()), ("finish", finish()), ("multi", multi())] {
        let (world, mut history) = doc(step(), -2.0);
        run(&world, &mut history, "R1", INSERT, params).expect("generates");
        assert_eq!(cache(&world, "R1").expect("cached").warnings, vec![], "{name}");
        let text = post(&world, name).expect("posts");
        let (up, down) = feeds(&text);
        assert!(up == 0.0 && down > 40.0, "{name}: {up} mm toward the free end, {down} toward the chuck\n{text}");
        let m = motion(&text);
        assert!(m[0].0 == "G00" && m[0].1 >= 44.0 && m[0].2 >= 2.0, "{name}: the first rapid ends in front of the bar and outside it: {:?}", m[0]);
        // A rapid behind the bar's front face stays outside its radius.
        for w in m.windows(2).filter(|w| w[1].0 == "G00") {
            assert!(w[0].2.min(w[1].2) >= 2.0 || w[0].1.min(w[1].1) > 44.0 || w[0].2 == w[1].2 && w[1].1 > w[0].1, "{name}: {w:?}\n{text}");
        }
    }
}

#[test]
fn a_left_hand_tool_cuts_the_other_way_and_only_a_part_it_can_follow() {
    // The big end at the front: a tool that cuts away from the chuck climbs it.
    let (world, mut history) = doc(revolve(&[(0.0, 0.0), (15.0, 0.0), (15.0, 20.0), (20.0, 20.0), (20.0, ZERO), (0.0, ZERO)]), -2.0);
    orient(&world, &mut history, INSERT, 1);
    run(&world, &mut history, "R1", INSERT, rough()).expect("generates");
    let (up, down) = feeds(&post(&world, "left").expect("posts"));
    assert!(up > 40.0 && down == 0.0, "{up} up, {down} down");

    let (world, mut history) = doc(step(), -2.0);
    orient(&world, &mut history, INSERT, 1);
    let e = run(&world, &mut history, "R1", INSERT, rough()).expect_err("the shoulder falls away from it");
    assert!(e.contains("toward the free end") && e.contains("orientation 2"), "{e}");
}

#[test]
fn an_orientation_that_states_no_way_is_refused_by_name() {
    for (q, word) in [(9, "names the nose centre"), (3, "cannot cut an outside diameter")] {
        let (world, mut history) = doc(step(), -2.0);
        orient(&world, &mut history, INSERT, q);
        let e = run(&world, &mut history, "F1", INSERT, finish()).expect_err("no way to cut");
        assert!(e.contains(INSERT) && e.contains(&format!("orientation {q}")) && e.contains(word), "{e}");
    }
}

#[test]
fn an_edit_of_the_orientation_makes_the_path_out_of_date() {
    let (world, mut history) = doc(step(), -2.0);
    run(&world, &mut history, "F1", INSERT, finish()).expect("generates");
    orient(&world, &mut history, INSERT, 6);
    assert_eq!(status(&world, "F1"), OpStatus::Stale);
    assert!(history.undo(&world));
    assert_eq!(status(&world, "F1"), OpStatus::Ok);
}

#[test]
fn the_post_check_refuses_a_path_of_the_wrong_way() {
    let ride = |up: bool| -> Toolpath {
        let p = |r, z| Point3::new(0.0, r, z);
        let (a, b) = if up { (0.0, 40.0) } else { (40.0, 0.0) };
        let mut t = PathBuilder::new(p(26.6, 67.0));
        t.push(MoveKind::Rapid, p(26.6, a), None);
        t.push(MoveKind::Feed, p(15.8, a), Some(300.0));
        t.push(MoveKind::Feed, p(15.8, b), Some(1200.0));
        t.push(MoveKind::Rapid, p(26.6, b), None);
        t.finish()
    };
    let mut tool = catalog_tool(INSERT);
    for (q, up, down) in [(1, true, false), (2, false, true), (5, true, false), (6, true, true), (7, false, true), (9, false, false)] {
        tool.orientation = Some(q);
        for (path_up, want) in [(true, up), (false, down)] {
            let got = nose::checked_orientation(&finish(), INSERT, &tool, &ride(path_up), [0.0; 3]);
            assert_eq!(got.is_ok(), want, "orientation {q}, toward the free end {path_up}: {got:?}");
            if let Err(e) = got {
                assert!(e.contains(if path_up { "[1, 5, 6]" } else { "[2, 6, 7]" }), "{e}");
            }
        }
    }
}

#[test]
fn a_boring_bar_enters_at_the_mouth_and_cuts_toward_the_chuck() {
    let (world, mut history) = bore_world();
    pilot(&world, &mut history);
    create(&world, &mut history, "BR1", bore_params());
    let c = cache(&world, "BR1").expect("cached");
    assert_eq!(c.warnings, vec![]);
    let cuts: Vec<&Move> = c.path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(cuts.iter().all(|m| m.to.z <= m.from.z + 1e-9), "{cuts:?}");
    assert!(c.path.moves[0].to.z > 50.0, "in front of the bar's end at Z 50: {:?}", c.path.moves[0]);
}

/// A chuck on the 44 mm bar with its jaws ending at program Z `jaws`.
fn chucked(world: &World, history: &mut History, jaws: f64) {
    let chuck = Accessory::ThreeJawChuck(JawChuck {
        body_diameter: 160.0, body_length: 70.0, bore_diameter: 46.0, grip_diameter: 44.0, jaw_length: 35.0, jaw_width: 20.0,
        jaw_height: 30.0, grip: Grip::Outside, step_height: 0.0, step_depth: 0.0,
    });
    let place = AccessoryPlacement::At(at(0.0, 0.0, ZERO + jaws - 30.0));
    history.execute(world, InsertAccessory::new(world, &chuck, None, place).expect("a sane chuck"));
}

#[test]
fn the_jaws_are_read_from_the_real_nose() {
    // The nose centre ends at Z-40, its edge at Z-40.8.
    for (jaws, clear) in [(-39.9, false), (-40.1, false), (-40.5, false), (-40.7, false), (-40.9, true)] {
        let (world, mut history) = doc(step(), -34.0);
        chucked(&world, &mut history, jaws);
        run(&world, &mut history, "R1", INSERT, rough()).expect("generates");
        let hits: Vec<usize> = cache(&world, "R1").expect("cached").warnings.iter()
            .filter_map(|w| if let Warning::FixtureHit { at, .. } = w { Some(*at) } else { None }).collect();
        let posted = post(&world, "jaws");
        if clear {
            assert!(hits.is_empty() && posted.is_ok(), "jaws at Z{jaws}: {hits:?} {posted:?}");
        } else {
            assert!(!hits.is_empty(), "jaws at Z{jaws} went unnamed");
            assert!(hits.windows(2).all(|w| w[0] != w[1]), "one finding for each move: {hits:?}");
            let e = posted.expect_err("the tip in the jaws posted");
            assert!(e.contains("post blocked") && e.contains("3-jaw chuck"), "{e}");
        }
    }
}

#[test]
fn a_block_that_turns_with_the_part_is_struck_on_every_side() {
    for (side, x, y) in [("+X", 63.6, 0.0), ("-X", -63.6, 0.0), ("+Y", 0.0, 50.9), ("-Y", 0.0, -50.9)] {
        let (world, mut history) = doc(step(), -2.0);
        let block = Accessory::default_of("block").expect("a block");
        history.execute(&world, InsertAccessory::new(&world, &block, None, AccessoryPlacement::At(at(x, y, 15.0))).expect("placed"));
        run(&world, &mut history, "R1", INSERT, rough()).expect("generates");
        let e = post(&world, "block").expect_err(side);
        assert!(e.contains("post blocked") && e.contains("1-2-3 block"), "{side}: {e}");
    }
}

#[test]
fn the_rapid_after_a_drill_on_the_axis_goes_out_in_front_of_the_bar_first() {
    // A drill leaves the tool on the axis. A left-hand finish and a groove
    // both start beside the bar.
    let big_front = || revolve(&[(0.0, 0.0), (15.0, 0.0), (15.0, 20.0), (20.0, 20.0), (20.0, ZERO), (2.05, ZERO), (2.05, 30.0), (0.0, 30.0)]);
    let grooved = || revolve(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (16.0, 10.0), (16.0, 14.0), (20.0, 14.0), (20.0, ZERO), (2.05, ZERO), (2.05, 30.0), (0.0, 30.0)]);
    let groove = OpParams::GrooveFinish {
        tolerance: 0.05, clearance_z: h(67.0), top_z: h(14.0), bottom_z: h(10.0), feed: 150.0, plunge_feed: 60.0, picks: Default::default(),
    };
    for (name, part, tool, q, params) in [("left", big_front(), INSERT, Some(1), finish()), ("groove", grooved(), "GT-0200", None, groove)] {
        let (world, mut history) = doc(part, -2.0);
        add_tool(&world, &mut history, "DR-0400");
        if tool != INSERT {
            history.execute(&world, AddTool::new(&world, tool, catalog_tool(tool)).expect("a blade"));
        }
        if let Some(q) = q {
            orient(&world, &mut history, tool, q);
        }
        let hole = camcraft_app::drilling::Hole {
            xy: camcraft_app::geo2d::Point2::new(0.0, 0.0), radius: 2.05, entry_z: ZERO, floor_z: 30.0, through: false, stepped: false,
        };
        let drill = OpParams::Drill {
            break_through: None, break_through_from: Default::default(), clearance_z: h(50.0), retract_z: None, top_z: h(42.0), bottom_z: None,
            cycle: camcraft_app::drilling::CycleChoice::Auto, peck: 0.0, dwell: 0.0, feed: 120.0, plunge_feed: 80.0, holes: vec![hole],
            cross: vec![], picks: Default::default(),
        };
        run(&world, &mut history, "A0", "DR-0400", drill).expect("drills");
        run(&world, &mut history, "R1", tool, params).expect("generates");
        // The stream itself: the drill's own verdict is not this test's.
        let records = posting::stream_records(&world).expect("a stream");
        let text = camcraft_app::post::engine::run(
            include_str!("../../../../assets/posts/fanuc-lathe.cps"), &posting::machine_value(&world), &camcraft_app::post::cnc::serialize(&records),
        ).expect("the lathe script runs").program;
        let m = motion(&text);
        let k = m.windows(2).position(|w| w[0].1 == 0.0 && w[1].1 > 40.0).unwrap_or_else(|| panic!("{name}: no rapid off the axis\n{text}"));
        assert!(m[k + 1].0 == "G00" && m[k].2 > 2.0 && m[k + 1].2 > 2.0, "{name}: off the axis in front of the bar: {:?}\n{text}", &m[k..k + 2]);
        assert!(m[k + 2].0 == "G00" && m[k + 2].1 == m[k + 1].1 && m[k + 2].2 < 0.0, "{name}: then along it: {:?}", m[k + 2]);
    }
}
