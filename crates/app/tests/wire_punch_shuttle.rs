//! #538 x #539 (flow slice 53c-2): a punch held by ONE tab, its main cut
//! and two skims cut back and forth between the tab's edges, the tab cut
//! last (the owner's sketch of 22 Dec). The program is one section, the
//! wire threaded once; each skim's condition stands before its first
//! move; before the tab cut the post must stop with the wire kept in so
//! the operator secures the punch (coordinator's Q-a). No source of the
//! generic wire ISO or the Sodick post states that its program stop
//! (M00) keeps the wire with the machining power off, so both refuse the
//! tab cut by name; with that stop declared proven (the scripts'
//! `TAB_STOP_KEEPS_WIRE`, set here in a test copy only) they write it,
//! and the order is pinned. Two tabs (R1), a reversed skim (R2), the
//! other wire posts (R6), the control's compensation, a skim added after
//! generation and a saved project are each pinned too.
//! The fixture's conditions are SYNTHETIC (invented numbers, #290 D10);
//! not exercised on a real EDM control.
//!
//! Gate map (flow slice 53c-2): covers app::operation::wire_op
//! (skims_refusal R1), app::posting_wire (the held line),
//! posting_wire_passes and posting_wire_shuttle (the one section, the
//! marks), sim::verify::wire (passes_tabbed punch order, the hold law
//! per pass), post::engine::param_doors (WirePass), and the wire-iso.cps
//! and sodick-wire.cps scripts (wireTabCut).
//! Provenance: our own tests over our own synthetic fixture.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::parse_mch;
use camcraft_app::model;
use camcraft_app::operation::{wire_verify, Height, OpParams, SrcRef, WireContourOp, WireSide, WireSkim, WireTabs};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

const FIXTURE: &str = include_str!("edm/wire-iso-fixture.mch");
/// The refusal both posts give until their stop is proven.
const NO_STOP: &str = "the stop before the tab cut must keep the wire in with the power off; this is not yet proven for this control - test it on the machine first";
/// The proof switch of both scripts (module head).
const UNPROVEN: &str = "var TAB_STOP_KEEPS_WIRE = false;";

/// The fixture with the cut-off's SYNTHETIC condition (the rough's wire
/// and gap); `sodick` names the conditions the LN way.
fn machine(sodick: bool) -> String {
    let mut v: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let conds = v["edm"]["conditions"].as_array_mut().expect("conditions");
    conds.push(serde_json::json!({ "id": "C120", "name": "synthetic cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough", "notes": "SYNTHETIC" }));
    if sodick {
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

/// The 40 x 20 punch, 12 mm high.
fn punch_body() -> Mesh {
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

/// One tab of 4 mm mid-bottom (or `n` along the bottom and the top).
fn tabs(cutoff: &str, n: usize) -> WireTabs {
    let at = [[0.0, -10.0], [0.0, 10.0]];
    WireTabs { count: Some(n as u32), width: Some(4.0), at: at[..n].to_vec(), cutoff_condition: cutoff.into() }
}

fn skims(ids: &[&str]) -> Vec<WireSkim> {
    ids.iter().map(|c| WireSkim { condition: (*c).into(), reverse: false }).collect()
}

/// The sketch: the punch, one tab, the start hole beside it, and the
/// skims `skim_ids`.
fn punch(sodick: bool, skim_ids: &[&str]) -> WireContourOp {
    let [rough, off, ..] = ids(sodick);
    let start = camcraft_app::geo2d::Point2::new(-2.165, -16.0);
    WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: rough.into(),
        side: WireSide::Punch,
        picks: camcraft_app::path_picks::PathPicks { start: vec![camcraft_app::path_picks::PathPick::xy(start)], exit: Vec::new(), tabs: Vec::new() },
        tabs: Some(tabs(off, 1)),
        capture: false,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: camcraft_app::operation::DEFAULT_CLEARANCE,
        skims: skims(skim_ids),
        sharp_corners: false,
    }
}

/// The machine mounted, the punch in a 60 x 60 x 12 plate.
fn doc(sodick: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(&machine(sodick)).expect("the fixture parses");
    h.execute(&world, LoadMachine::new(&world, "wire.mch".into(), Some(m)).expect("mount"));
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("punch", punch_body()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 12.0 }, Location::default()).expect("stock"));
    (world, h)
}

fn create(world: &World, h: &mut History, op: WireContourOp) -> Result<(), String> {
    let c = CreateOperation::new(world, "Punch1", "EDM-W025", SrcRef::Entity("punch".into()), OpParams::WireContour(op)).map_err(|e| e.to_string())?;
    h.execute(world, c);
    Ok(())
}

fn generate(world: &World, h: &mut History) -> Result<(), String> {
    let g = GenerateOperation::new(world, "Punch1").map_err(|e| e.to_string())?;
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

fn post_text(world: &World, cps: &str, tag: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft-53c2-{tag}-{}.nc", std::process::id()));
    let r = posting::post_script(world, &out, cps).map(|p| p.program);
    let _ = std::fs::remove_file(&out);
    r
}

fn post(world: &World, name: &str, tag: &str) -> Result<String, String> {
    post_text(world, posting::builtin_post_text(name).expect("registered"), tag)
}

/// A test copy of the post `name` with its tab stop declared proven.
fn proven(name: &str) -> String {
    let cps = posting::builtin_post_text(name).expect("registered");
    assert!(cps.contains(UNPROVEN), "{name} ships its tab stop unproven");
    cps.replace(UNPROVEN, "var TAB_STOP_KEEPS_WIRE = true;")
}

/// Each word of `want` on a later line than the one before.
fn in_order(text: &str, want: &[&str]) {
    let lines: Vec<&str> = text.lines().collect();
    let mut from = 0;
    for w in want {
        let at = lines[from..].iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("no {w:?} after line {from} in\n{text}"));
        from += at + 1;
    }
}

fn count(text: &str, line: &str) -> usize {
    text.lines().filter(|l| *l == line).count()
}

/// Done means (design 1, 16, 19): the punch generates, the wire laws
/// judge it held by its tab through every pass, and both posts that
/// read the tab cut refuse it by name, for want of a proven stop.
#[test]
fn a_punch_with_one_tab_and_two_skims_is_held_and_both_posts_refuse_the_unproven_stop() {
    for (sodick, post_name) in [(false, "Generic ISO Wire EDM"), (true, "Sodick Wire EDM (Mark 21)")] {
        let [_, _, skim, finish] = ids(sodick);
        let world = generated(sodick, punch(sodick, &[skim, finish]));
        let c = posting::wire_clause(&world);
        assert!(c.problems.is_empty(), "{:?}", c.problems);
        let line = c.line.expect("judged");
        assert!(line.contains("Punch1 holds the punch by one tab through every pass; the tab cut, last, frees"), "{line}");
        let err = post(&world, post_name, "refused").expect_err("no program without the stop");
        assert!(err.contains(NO_STOP) && err.contains("secure the punch"), "{post_name}: {err}");
    }
}

/// Design 19, the order with the stop proven (generic ISO): one
/// section, threaded once, C110 / S21 / S31, the stop that keeps the
/// wire, the tab cut on C120, the wire cut once at the end in the kerf.
#[test]
fn with_its_stop_proven_the_iso_program_is_one_section_with_the_stop_before_the_tab_cut() {
    let world = generated(false, punch(false, &["S21", "S31"]));
    let text = post_text(&world, &proven("Generic ISO Wire EDM"), "iso").expect("posts with the stop proven");
    println!("--- 53c-2 ISO, stop proven ---\n{}", text.lines().take(40).collect::<Vec<_>>().join("\n"));
    in_order(&text, &["FX-THREAD", "FX-COND C110", "(SKIM 1)", "FX-COND S21", "(SKIM 2)", "FX-COND S31", "(SECURE THE PUNCH)", "(CHECK THAT THE POWER IS OFF)", "M00", "TAB CUT", "FX-COND C120", "FX-CUT", "M30"]);
    assert_eq!((count(&text, "FX-THREAD"), count(&text, "FX-CUT"), count(&text, "M00")), (1, 1, 1), "{text}");
    assert!(text.contains("(SECURE THE PUNCH)\n(CHECK THAT THE POWER IS OFF)\nM00\n"), "the stop, alone on its line: {text}");
    assert!(!text.contains("(SKIM 3)") && text.matches("(SKIM").count() == 2, "one section, two skims: {text}");
    // Nothing moves between the stop and the tab cut's condition.
    let stop = text.find("\nM00\n").expect("the stop");
    let cond = text.find("FX-COND C120").expect("the tab cut's condition");
    assert!(!text[stop..cond].contains("G1"), "{text}");
}

/// The same on the Sodick Mark 21 post: its C words, T91 once, the
/// rough's flushing for the tab cut (Q-d), T90 once at the end.
#[test]
fn with_its_stop_proven_the_sodick_program_is_one_section_with_the_stop_before_the_tab_cut() {
    let [_, off, skim, finish] = ids(true);
    let world = generated(true, punch(true, &[skim, finish]));
    let text = post_text(&world, &proven("Sodick Wire EDM (Mark 21)"), "sodick").expect("posts with the stop proven");
    println!("--- 53c-2 Sodick, stop proven ---\n{}", text.lines().take(40).collect::<Vec<_>>().join("\n"));
    in_order(&text, &["T91", "C001", "SKIM 1 - CONDITION C002", "T85", "C002", "SKIM 2 - CONDITION C903", "T85", "C903", "(SECURE THE PUNCH)", "(CHECK THAT THE POWER IS OFF)", "M00", "TAB CUT - CONDITION C011", "T84", off, "T90", "M02"]);
    assert_eq!((count(&text, "T91"), count(&text, "T90"), count(&text, "M00")), (1, 1, 1), "{text}");
    assert!(text.contains("(SECURE THE PUNCH)\n(CHECK THAT THE POWER IS OFF)\nM00\n"), "M00 alone, no T90 / T91 at the stop: {text}");
    assert!(!text.contains("SKIM 3"), "{text}");
}

/// R6: every other wire post refuses the tab cut by name (the engine's
/// door: it does not declare wireTabCut).
#[test]
fn the_other_wire_posts_refuse_the_tab_cut_by_name() {
    let world = generated(true, punch(true, &["C002"]));
    for name in ["Sodick Wire EDM (LN2W)", "G-EDM Wire EDM", "Brother HS Wire EDM"] {
        let err = post(&world, name, "other").expect_err("refused");
        assert!(err.contains("is a punch cut back and forth from one tab, but this post script does not declare wireTabCut"), "{name}: {err}");
    }
}

/// R1, R2 and the neighbours (design 8, 9, 21): two tabs with skims, a
/// reversed skim, the control's or wear compensation with a tab - each
/// refused by name; one tab with skims passes the door.
#[test]
fn two_tabs_a_reversed_skim_or_the_controls_compensation_stay_refused() {
    let op = || punch(false, &["S21", "S31"]);
    assert_eq!(camcraft_app::operation::wire_op::skims_refusal(&op()), None, "one tab with skims passes the door");
    let two = WireContourOp { tabs: Some(tabs("C120", 2)), ..op() };
    let e = refused(two);
    assert!(e.contains("wire contour: a punch held by 2 tabs is stated with 2 skim pass(es) - the passes of a tabbed punch go back and forth"), "{e}");
    let mut rev = op();
    rev.skims[1].reverse = true;
    let e = refused(rev);
    assert!(e.contains("skim 2 (condition S31) is stated reversed on a punch held by a tab"), "{e}");
    for comp in [camcraft_app::links::Compensation::Control, camcraft_app::links::Compensation::Wear] {
        let e = refused(WireContourOp { compensation: comp, ..op() });
        assert!(e.contains("tabs - the tab cut-off has no straight lead-in"), "{comp:?}: {e}");
    }
}

/// Design 23: a skim added after generation - the marks no longer state
/// the passes, so the verify and the post both say "regenerate".
#[test]
fn a_skim_added_after_generation_reads_regenerate() {
    let (world, mut h) = doc(false);
    create(&world, &mut h, punch(false, &["S21"])).expect("created");
    generate(&world, &mut h).expect("generates");
    let more = punch(false, &["S21", "S31"]);
    let path = model::toolpath_of(&world, &model::find_by_name(&world, "Punch1").expect("op")).expect("generated").path;
    let why = wire_verify::cutoff_from(&more, &path).expect_err("the marks do not split");
    assert!(why.contains("2 skim pass(es)") && why.contains("regenerate"), "{why}");
    h.execute(&world, EditOperationParams::new(&world, "Punch1", OpParams::WireContour(more)).expect("edit"));
    let c = posting::wire_clause(&world);
    assert!(c.problems.iter().any(|p| p.starts_with("Punch1:") && p.contains("regenerate")), "{:?}", c.problems);
    let err = post(&world, "Generic ISO Wire EDM", "stale").expect_err("no program");
    assert!(err.contains("regenerate"), "{err}");
}

/// Design 24 and Q-f: the marks ride the path's notes, so a saved punch
/// saves byte-identical after a load and is judged the same; a punch
/// with one tab and no skims still posts as before (both stops).
#[test]
fn a_saved_punch_reloads_byte_identical_and_without_skims_posts_as_before() {
    let world = generated(false, punch(false, &["S21", "S31"]));
    let dir = tempfile::tempdir().expect("temp dir");
    let (a, b) = (dir.path().join("a.ccam"), dir.path().join("b.ccam"));
    project::save(&world, &a).expect("save");
    let back = new_world();
    project::load(&back, &a).expect("load");
    project::save(&back, &b).expect("save again");
    assert_eq!(std::fs::read_to_string(&a).expect("read"), std::fs::read_to_string(&b).expect("read"), "byte-identical");
    assert!(posting::wire_clause(&back).problems.is_empty(), "{:?}", posting::wire_clause(&back).problems);
    let plain = generated(false, punch(false, &[]));
    let text = post(&plain, "Generic ISO Wire EDM", "plain").expect("a tabbed punch without skims posts");
    in_order(&text, &["FX-COND C110", "FX-CUT", "M00", "tab cut-off", "FX-COND C120", "FX-CUT"]);
    assert!(!text.contains("TAB CUT") && !text.contains("SECURE THE PUNCH"), "{text}");
}
