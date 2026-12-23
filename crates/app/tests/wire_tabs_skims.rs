//! #538 x #539 (flow slice 53b): a die cut with tabs AND skims. The main
//! cut leaves the tabs and stops (the slug secured), the tab cut-off
//! frees the slug and stops again (the slug taken out, provisional owner
//! answer Q5), then each skim cuts a full lap with its own condition
//! before its first move. Generic ISO and Sodick goldens pin the order;
//! a skim added after generation reads "regenerate"; every neighbouring
//! refusal stands by name (a punch held by two tabs with skims, R1 of
//! flow 53c; tabs with skims on an open run, a taper, a 4-axis cut, a burnout, an overlap, the
//! control's compensation); a hand-edited project loads and generates,
//! and a project without skims saves byte-identical.
//! The fixture's conditions are SYNTHETIC (invented numbers, #290 D10);
//! not exercised on a real EDM control.
//!
//! Regenerate the goldens after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-app --test wire_tabs_skims`
//!
//! Gate map (flow slice 53b): covers app::operation::{wire_op
//! (skims_refusal), wire_verify (cutoff_from)}, sim::verify::wire
//! (passes_tabbed, the hold law), app::posting_wire and
//! posting_wire_passes (the die's sections and stops), motion::wire_edm
//! (plan), and the wire-iso.cps and sodick-wire.cps scripts.
//! Provenance: our own tests over our own synthetic fixture.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::parse_mch;
use camcraft_app::model;
use camcraft_app::operation::{wire_op::skims_refusal, wire_verify, Height, OpParams, SrcRef, WireContourOp, WireFourAxis, WireSide, WireSkim, WireTabs};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

const FIXTURE: &str = include_str!("edm/wire-iso-fixture.mch");
const ISO_GOLDEN: &str = "tests/golden/nc/wire-iso/wire_die_tabs_skims.nc";
const SODICK_GOLDEN: &str = "tests/golden/nc/sodick-wire/wire_die_tabs_skims.nc";

/// The fixture with the cut-off's SYNTHETIC condition (the rough's
/// wire and gap); `sodick` names the conditions the LN way.
fn machine(sodick: bool) -> String {
    let mut v: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let conds = v["edm"]["conditions"].as_array_mut().expect("conditions");
    conds.push(serde_json::json!({ "id": "C120", "name": "synthetic cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough", "notes": "SYNTHETIC" }));
    if sodick {
        // The rough cuts' flushing and the skims' own, as the Sodick post writes them.
        v["edm"]["flushing"] = serde_json::json!("high");
        v["edm"]["skim_flushing"] = serde_json::json!("low");
    }
    let text = v.to_string();
    if !sodick {
        return text;
    }
    text.replace("\"C110\"", "\"C001\"").replace("\"S21\"", "\"C002\"").replace("\"S31\"", "\"C903\"").replace("\"C120\"", "\"C011\"")
}

/// Condition ids by post: rough, cut-off, skim, finish.
fn ids(sodick: bool) -> [&'static str; 4] {
    if sodick { ["C001", "C011", "C002", "C903"] } else { ["C110", "C120", "S21", "S31"] }
}

/// A sharp 40 x 20 opening through a 12 mm plate.
fn opening() -> Mesh {
    let pts = [(20.0, 10.0), (-20.0, 10.0), (-20.0, -10.0), (20.0, -10.0)];
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(Point3::new(0.0, 0.0, 12.0), p(a, 12.0), p(b, 12.0)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), p(b, 0.0), p(a, 0.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 12.0), p(a, 12.0)));
    }
    Mesh::from_facets(f)
}

fn tabs(cutoff: &str) -> WireTabs {
    WireTabs { count: Some(2), width: Some(1.0), at: vec![[0.0, 10.0], [0.0, -10.0]], cutoff_condition: cutoff.into() }
}

fn skims(ids: &[&str]) -> Vec<WireSkim> {
    ids.iter().map(|c| WireSkim { condition: (*c).into(), reverse: false }).collect()
}

/// A die opening cut with two tabs and the skims `skim_ids`.
fn die(sodick: bool, skim_ids: &[&str]) -> WireContourOp {
    let [rough, off, ..] = ids(sodick);
    WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: rough.into(),
        side: WireSide::Die,
        picks: camcraft_app::path_picks::PathPicks { start: vec![camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(0.0, 0.0))], exit: Vec::new(), tabs: Vec::new() },
        tabs: Some(tabs(off)),
        capture: false,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: camcraft_app::operation::DEFAULT_CLEARANCE,
        skims: skims(skim_ids),
        sharp_corners: true,
    }
}

/// The skims section of a posted program: from its section comment on.
fn skims_part(text: &str) -> &str {
    text.find("skims, the slug out").map_or("", |i| &text[i..])
}

/// The machine mounted, the opening in a 60 x 60 x 12 plate.
fn doc(sodick: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(&machine(sodick)).expect("the fixture parses");
    h.execute(&world, LoadMachine::new(&world, "wire.mch".into(), Some(m)).expect("mount"));
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("opening", opening()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 12.0 }, Location::default()).expect("stock"));
    (world, h)
}

fn create(world: &World, h: &mut History, op: WireContourOp) -> Result<(), String> {
    let c = CreateOperation::new(world, "Die1", "EDM-W025", SrcRef::Entity("opening".into()), OpParams::WireContour(op)).map_err(|e| e.to_string())?;
    h.execute(world, c);
    Ok(())
}

fn generate(world: &World, h: &mut History) -> Result<(), String> {
    let g = GenerateOperation::new(world, "Die1").map_err(|e| e.to_string())?;
    h.execute(world, g);
    Ok(())
}

fn generated(sodick: bool, op: WireContourOp) -> World {
    let (world, mut h) = doc(sodick);
    create(&world, &mut h, op).expect("created");
    generate(&world, &mut h).expect("generates");
    world
}

/// The refusal of `op` at creation, or else at generation.
fn refused(op: WireContourOp) -> String {
    let (world, mut h) = doc(false);
    match create(&world, &mut h, op) {
        Err(e) => e,
        Ok(()) => generate(&world, &mut h).expect_err("refused at generation"),
    }
}

fn post(world: &World, post: &str, tag: &str) -> Result<String, String> {
    let cps = posting::builtin_post_text(post).expect("registered");
    let out = std::env::temp_dir().join(format!("camcraft-53b-{tag}-{}.nc", std::process::id()));
    let r = posting::post_script(world, &out, cps).map(|p| p.program);
    let _ = std::fs::remove_file(&out);
    r
}

fn golden(path: &str, text: &str) {
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(path, text).expect("write golden");
    }
    assert_eq!(text, std::fs::read_to_string(path).expect("golden present"), "{path} drifted");
}

/// The line index of each word in `want`, in the order given.
fn in_order(text: &str, want: &[&str]) {
    let lines: Vec<&str> = text.lines().collect();
    let mut from = 0;
    for w in want {
        let at = lines[from..].iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("no {w:?} after line {from} in\n{text}"));
        from += at + 1;
    }
}

/// Done means: the die posts main, stop, cut-off, stop, then each skim
/// on its own condition (generic ISO), and the wire laws judge it held.
#[test]
fn a_die_with_tabs_and_two_skims_posts_both_stops_and_each_skims_condition_iso() {
    let world = generated(false, die(false, &["S21", "S31"]));
    let c = posting::wire_clause(&world);
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    let line = c.line.expect("judged");
    assert!(line.contains("Die1 holds its slug by tabs through the main cut; the tab cut-off frees"), "{line}");
    let text = post(&world, "Generic ISO Wire EDM", "iso").expect("the die posts");
    golden(ISO_GOLDEN, &text);
    in_order(&text, &["FX-COND C110", "M00", "tab cut-off", "FX-COND C120", "M00", "(SKIM 1)", "FX-COND S21", "(SKIM 2)", "FX-COND S31", "M30"]);
    assert_eq!(text.lines().filter(|l| *l == "M00").count(), 2, "{text}");
    // Each skim is named by its own number, once.
    let part = skims_part(&text);
    assert_eq!((part.matches("(SKIM 1)").count(), part.matches("(SKIM 2)").count()), (1, 1), "{part}");
}

/// The same die on the Sodick Mark 21 post: its LN condition words in cut order.
#[test]
fn a_die_with_tabs_and_two_skims_posts_both_stops_and_each_skims_condition_sodick() {
    let [_, _, skim, finish] = ids(true);
    let world = generated(true, die(true, &[skim, finish]));
    let text = post(&world, "Sodick Wire EDM (Mark 21)", "sodick").expect("the die posts");
    golden(SODICK_GOLDEN, &text);
    in_order(&text, &["C001", "M00", "C011", "M00", "SKIM 1 - CONDITION C002", "T85", "C002", "SKIM 2 - CONDITION C903", "T85", "C903"]);
    // As in an untabbed cut: the rough cuts burn on T84, each skim on its
    // own flushing word before its C word; skim 1 is never cut on T84.
    let part = skims_part(&text);
    assert_eq!((part.matches("\nT85\n").count(), part.matches("\nT84\n").count()), (2, 0), "{part}");
    assert_eq!(text.lines().filter(|l| *l == "T84").count(), 2, "main cut and cut-off: {text}");
    assert_eq!(part.matches("SKIM 1 -").count(), 1, "{part}");
}

/// A wire post that cannot number a section that opens on a skim refuses
/// it by name - never posts skim 1 as a rough pass.
#[test]
fn the_other_wire_posts_refuse_a_section_that_opens_on_a_skim() {
    let world = generated(true, die(true, &["C002"]));
    for name in ["Sodick Wire EDM (LN2W)", "G-EDM Wire EDM", "Brother HS Wire EDM"] {
        let err = post(&world, name, "other").expect_err("refused");
        assert!(err.contains("does not post a section that opens on a skim yet"), "{name}: {err}");
    }
}

/// A skim added after generation: the path no longer holds the passes
/// the op states, so the verify and the post both say "regenerate".
#[test]
fn a_skim_added_after_generation_reads_regenerate() {
    let (world, mut h) = doc(false);
    create(&world, &mut h, die(false, &["S21"])).expect("created");
    generate(&world, &mut h).expect("generates");
    let more = die(false, &["S21", "S31"]);
    let path = model::toolpath_of(&world, &model::find_by_name(&world, "Die1").expect("op")).expect("generated").path;
    let why = wire_verify::cutoff_from(&more, &path).expect_err("the passes do not split");
    assert!(why.contains("2 skim pass(es)") && why.contains("regenerate"), "{why}");
    h.execute(&world, EditOperationParams::new(&world, "Die1", OpParams::WireContour(more)).expect("edit"));
    let c = posting::wire_clause(&world);
    assert!(c.problems.iter().any(|p| p.starts_with("Die1:") && p.contains("regenerate")), "{:?}", c.problems);
    let err = post(&world, "Generic ISO Wire EDM", "stale").expect_err("no program");
    assert!(err.contains("regenerate"), "{err}");
}

/// Every arm of the skims door, pinned by name: a die's tabs pass (a
/// punch's one tab too: `wire_punch_shuttle`).
#[test]
fn the_skims_door_refuses_every_other_pairing_by_name() {
    let op = die(false, &["S21"]);
    assert_eq!(skims_refusal(&op), None, "a die's tabs with skims pass the door");
    assert_eq!(skims_refusal(&WireContourOp { skims: Vec::new(), taper_deg: 2.0, ..op.clone() }), None, "no skims, nothing to refuse");
    let say = |o: WireContourOp| skims_refusal(&o).unwrap_or_default();
    let four = say(WireContourOp { four_axis: Some(WireFourAxis::default()), ..op.clone() });
    assert!(four.contains("1 skim pass(es) are stated with a 4-axis cut"), "{four}");
    let burn = say(WireContourOp { burnout: Some(1.0), ..op.clone() });
    assert!(burn.contains("stated with a no-core burnout"), "{burn}");
    let taper = say(WireContourOp { taper_deg: 2.0, ..op.clone() });
    assert!(taper.contains("stated with a 2.000 degree taper"), "{taper}");
    let untabbed_taper = say(WireContourOp { taper_deg: 2.0, tabs: None, ..op.clone() });
    assert!(untabbed_taper.contains("stated with a 2.000 degree taper"), "{untabbed_taper}");
    for side in [WireSide::Left, WireSide::Right, WireSide::Centre] {
        let why = say(WireContourOp { side, ..op.clone() });
        assert!(why.contains(&format!("stated with tabs on a {} cut", side.word())), "{why}");
    }
    let punch = say(WireContourOp { side: WireSide::Punch, ..op.clone() });
    // Flow 53c-2: a punch is skimmed back and forth from ONE tab; two are R1.
    assert!(punch.contains("wire contour: a punch held by 2 tabs is stated with 1 skim pass(es) - the passes of a tabbed punch go back and forth"), "{punch}");
    assert_eq!(skims_refusal(&WireContourOp { side: WireSide::Punch, tabs: None, ..op }), None, "an untabbed punch takes skims");
}

/// The same pairings refused at the command door or at generation, by
/// name - never cut as something else.
#[test]
fn tabs_with_skims_beside_anything_else_stay_refused_at_the_door() {
    let op = || die(false, &["S21"]);
    for (o, want) in [
        (WireContourOp { side: WireSide::Punch, picks: camcraft_app::path_picks::PathPicks { start: vec![camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(-30.0, 0.0))], exit: Vec::new(), tabs: Vec::new() }, ..op() }, "a punch held by 2 tabs is stated with 1 skim pass(es)"),
        (WireContourOp { taper_deg: 2.0, ..op() }, "degree taper"),
        (WireContourOp { burnout: Some(1.0), ..op() }, "burnout"),
        (WireContourOp { four_axis: Some(WireFourAxis::default()), ..op() }, "4-axis"),
        (WireContourOp { overlap: 1.0, ..op() }, "a closing overlap is stated with tabs"),
        (WireContourOp { compensation: camcraft_app::links::Compensation::Control, ..op() }, "tabs - the tab cut-off has no straight lead-in"),
        (WireContourOp { side: WireSide::Left, ..op() }, "tabs"),
    ] {
        let err = refused(o);
        assert!(err.contains(want), "want {want:?}, got: {err}");
    }
}

/// A project file that states tabs and skims by hand (no command door)
/// loads, generates and posts; a project without skims saves
/// byte-identical.
#[test]
fn a_hand_edited_project_with_tabs_and_skims_loads_and_generates() {
    let world = generated(false, die(false, &[]));
    let dir = tempfile::tempdir().expect("temp dir");
    let (a, b) = (dir.path().join("a.ccam"), dir.path().join("b.ccam"));
    project::save(&world, &a).expect("save");
    let back = new_world();
    project::load(&back, &a).expect("load");
    project::save(&back, &b).expect("save again");
    let text = std::fs::read_to_string(&a).expect("read");
    assert_eq!(text, std::fs::read_to_string(&b).expect("read"), "a tabbed die without skims saves byte-identical");
    assert!(!text.contains("\"skims\""), "no skims key is written");
    let mut v: serde_json::Value = serde_json::from_str(&text).expect("project json");
    fn skim(v: &mut serde_json::Value) -> bool {
        match v {
            serde_json::Value::Object(m) => match m.get_mut("wire_contour") {
                Some(w) => {
                    w["skims"] = serde_json::json!([{ "condition": "S21" }]);
                    true
                }
                None => m.values_mut().any(skim),
            },
            serde_json::Value::Array(a) => a.iter_mut().any(skim),
            _ => false,
        }
    }
    assert!(skim(&mut v), "the file states the wire contour");
    std::fs::write(&a, v.to_string()).expect("write");
    let edited = new_world();
    project::load(&edited, &a).expect("the hand-edited project loads");
    let mut h = History::default();
    generate(&edited, &mut h).expect("the hand-edited die generates");
    assert!(posting::wire_clause(&edited).problems.is_empty());
    post(&edited, "Generic ISO Wire EDM", "edited").expect("and posts");
}
