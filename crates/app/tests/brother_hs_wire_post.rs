//! The Brother HS wire post (#7518): Wire Contour operations on the shipped
//! Brother HS-70A machine file, posted through `brother-hs-wire.cps` by the
//! app's own gate, to goldens; the post options; the refusals by name.
//! Provenance: the words asserted here are the Brother words named in the
//! HS-70A operation manual (M02 / M30 end, start point workflow), the
//! HS-50A maintenance manual's alarm list (128 characters and one M code
//! in a block, G40 at the threading point, G210 U condition call) and the
//! HS-300 user's guide (G01 / G02 / G03 with I J from the arc start, M00
//! hold, M02 end), as `docs/decisions/7518-brother-hs-wire-post.md` lists
//! them; G92 and G21 / G20 are RS-274 / ISO 6983 words. Behaviour only. The
//! output was not run on a control.
//!
//! Regenerate the goldens after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-app --test files_a_to_b brother_hs_wire`
//!
//! Gate map (#7518): covers app::posting (BUILTINS, MACHINES, WIRE_POSTS,
//! post_serves, post_script), the brother-hs-wire.cps script, the
//! brother-hs70a.mch machine file.

use flecs_ecs::prelude::World;
use serde_json::json;

use camcraft_app::commands::{CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{parse_mch, Kind};
use camcraft_app::operation::{self, AfterOperation, Height, OpParams, SrcRef, WireContourOp, WireSide, WireSkim};
use camcraft_app::post::{self, cnc};
use camcraft_app::posting::{self, WIRE_POSTS};
use camcraft_app::world::new_world;

const BROTHER: &str = "Brother HS Wire EDM";
const MACHINE: &str = "Brother HS-70A";
const PUNCH_GOLDEN: &str = "tests/golden/nc/brother-hs-wire/punch.nc";
const DIE_GOLDEN: &str = "tests/golden/nc/brother-hs-wire/die.nc";
const CAVITIES_GOLDEN: &str = "tests/golden/nc/brother-hs-wire/two_cavities.nc";
const SKIMS_GOLDEN: &str = "tests/golden/nc/brother-hs-wire/punch_skim.nc";

fn cps() -> &'static str {
    posting::builtin_post_text(BROTHER).expect("registered")
}

fn machine_text() -> &'static str {
    posting::builtin_machine_text(MACHINE).expect("the machine file is in the library")
}

/// The CCW outline `pts` around `(cx, cy)` extruded from z = 0 to 12.
fn prism(cx: f64, cy: f64, pts: &[(f64, f64)]) -> Mesh {
    let p = |(x, y): (f64, f64), z: f64| Point3::new(cx + x, cy + y, z);
    let mut f = Vec::new();
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(p((0.0, 0.0), 12.0), p(a, 12.0), p(b, 12.0)));
        f.push(Triangle::new(p((0.0, 0.0), 0.0), p(b, 0.0), p(a, 0.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 12.0), p(a, 12.0)));
    }
    Mesh::from_facets(f)
}

/// A sharp 20 x 20 square slug (the first test part of the doc).
fn square() -> Mesh {
    prism(0.0, 0.0, &[(10.0, 10.0), (-10.0, 10.0), (-10.0, -10.0), (10.0, -10.0)])
}

/// A 20 x 12 die opening with 2 mm corners (3-degree facets) around
/// `(cx, cy)` - a die cannot cut a sharp inside corner.
fn opening(cx: f64, cy: f64) -> Mesh {
    let (r, hx, hy) = (2.0, 8.0, 4.0);
    let mut pts = Vec::new();
    for (ox, oy, a0) in [(hx, hy, 0.0_f64), (-hx, hy, 90.0), (-hx, -hy, 180.0), (hx, -hy, 270.0)] {
        for s in 0..=30 {
            let t = (a0 + 3.0 * f64::from(s)).to_radians();
            pts.push((ox + r * t.cos(), oy + r * t.sin()));
        }
    }
    prism(cx, cy, &pts)
}

struct Cut {
    name: &'static str,
    model: &'static str,
    side: WireSide,
    start: (f64, f64),
    lead_arc: Option<f64>,
    skims: Vec<WireSkim>,
    after: AfterOperation,
}

fn cut(name: &'static str, model: &'static str, side: WireSide, start: (f64, f64)) -> Cut {
    Cut { name, model, side, start, lead_arc: None, skims: Vec::new(), after: AfterOperation::None }
}

/// The shipped HS-70A mounted, the models imported, each cut created and
/// generated on example condition 1.
fn doc(models: Vec<(&'static str, Mesh)>, cuts: Vec<Cut>) -> World {
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(machine_text()).expect("the machine file parses");
    h.execute(&world, LoadMachine::new(&world, "brother-hs70a.mch".into(), Some(m)).expect("mount"));
    h.execute(
        &world,
        camcraft_app::commands::AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25))
            .expect("wire"),
    );
    for (name, mesh) in models {
        h.execute(&world, ImportModel::from_mesh(name, mesh));
    }
    for c in cuts {
        let op = WireContourOp {
            overlap: 0.0,
            lead_arc_radius: c.lead_arc,
            compensation: Default::default(),
            top_z: Height::fixed(12.0),
            bottom_z: Height::fixed(0.0),
            condition: "1".into(),
            side: c.side,
            picks: camcraft_app::path_picks::PathPicks {
                start: vec![camcraft_app::path_picks::PathPick::xy(camcraft_app::geo2d::Point2::new(c.start.0, c.start.1))],
                exit: Vec::new(),
            },
            tabs: None,
            capture: true,
            both_pieces_restrained: false,
            stock_centered_in_xy_travel: false,
            taper_deg: 0.0,
            four_axis: None,
            burnout: None,
            clearance: operation::DEFAULT_CLEARANCE,
            skims: c.skims,
            sharp_corners: false,
        };
        let made = CreateOperation::new(&world, c.name, "EDM-W025", SrcRef::Entity(c.model.into()), OpParams::WireContour(op))
            .expect("op");
        h.execute(&world, made);
        if !matches!(c.after, AfterOperation::None) {
            h.execute(&world, EditOperationParams::with_after(&world, c.name, c.after).expect("after operation"));
        }
        h.execute(&world, GenerateOperation::new(&world, c.name).expect("generates"));
    }
    world
}

fn punch_doc() -> World {
    doc(vec![("square", square())], vec![cut("Punch1", "square", WireSide::Punch, (-20.0, 0.0))])
}

/// The program that the app's gate writes for `world`, compared with (or,
/// with WRITE_GOLDEN, written to) `golden`.
fn posts_golden(world: &World, golden: &str, tag: &str) -> String {
    let out = std::env::temp_dir().join(format!("camcraft-brother-{tag}-{}.nc", std::process::id()));
    let posted = posting::post_script(world, &out, cps()).expect("the wire program posts");
    let written = std::fs::read_to_string(&out);
    let _ = std::fs::remove_file(&out);
    let text = posted.program;
    assert_eq!(written.ok().as_deref(), Some(text.as_str()), "the program is written");
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        if let Some(dir) = std::path::Path::new(golden).parent() {
            std::fs::create_dir_all(dir).expect("golden dir");
        }
        std::fs::write(golden, &text).expect("write golden");
    }
    let want = std::fs::read_to_string(golden).expect("golden present");
    assert_eq!(text, want, "{golden} drifted");
    text
}

/// The block laws of the Brother control, on every line of a program.
fn obeys_block_laws(text: &str) {
    for l in text.lines() {
        assert!(l.len() <= 128, "more than 128 characters: {l}");
        let code = l.split('(').next().unwrap_or_default();
        let ms = code.split_whitespace().filter(|w| w.starts_with('M')).count();
        assert!(ms <= 1, "two M codes in one block: {l}");
        let words: Vec<&str> = code.split_whitespace().collect();
        for banned in ["G41", "G42", "M01", "M30", "G17"] {
            assert!(!words.contains(&banned), "{banned} in {l}");
        }
        assert!(!words.iter().any(|w| w.starts_with(['F', 'S', 'T', 'R', 'U', 'V', 'Z', 'N'])), "{l}");
        if l.contains('(') {
            assert!(l.ends_with(')') && l.matches('(').count() == l.matches(')').count(), "comment closes in its block: {l}");
        }
    }
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

fn count(text: &str, w: &str) -> usize {
    text.lines().filter(|l| l.split('(').next().unwrap_or_default().split_whitespace().any(|x| x == w)).count()
}

/// Done means: a square punch posts its golden: `%`, the O line, G21 G90,
/// G92 at the start point, a stop to thread and load the condition, G40,
/// the cut, a stop to cut the wire, M02, `%`.
#[test]
fn brother_punch_posts_its_golden() {
    let text = posts_golden(&punch_doc(), PUNCH_GOLDEN, "punch");
    obeys_block_laws(&text);
    let ls = lines(&text);
    let at = |w: &str| ls.iter().position(|l| *l == w).unwrap_or_else(|| panic!("no {w} in\n{text}"));
    assert_eq!(ls.first(), Some(&"%"), "{text}");
    assert_eq!(ls.last(), Some(&"%"), "{text}");
    assert_eq!(ls.get(1), Some(&"O0001"), "{text}");
    let (modes, g92, stop, g40, end) = (at("G21 G90"), at("G92 X-20. Y0."), at("M00"), at("G40"), at("M02"));
    assert!(modes < g92 && g92 < stop && stop < g40 && g40 < end, "{text}");
    assert_eq!(end, ls.len() - 2, "M02 ends the program:\n{text}");
    let first_cut = ls.iter().position(|l| l.starts_with("G1 ")).expect("a cut");
    assert!(g40 < first_cut, "G40 before the first cut:\n{text}");
    assert_eq!(count(&text, "G92"), 1, "{text}");
    assert_eq!(count(&text, "M00"), 2, "one stop to thread, one to cut:\n{text}");
    assert!(!text.contains("G0 "), "the wire stands on the start point - no G0:\n{text}");
    for said in [
        "(BEFORE START PUT THE WIRE ON X-20. Y0. - WIRE VERTICAL)",
        "(THREAD THE WIRE AT THE START HOLE)",
        "(LOAD CONDITION 1 AT THE CONTROL)",
        "(CUT THE WIRE - REMOVE THE SLUG)",
        "(BROTHER HS WIRE POST - NOT VERIFIED ON A CONTROL - CHECK BEFORE CUTTING)",
    ] {
        assert!(ls.contains(&said), "{said}:\n{text}");
    }
}

/// Done means: a die cut from its start hole inside the opening, with a
/// straight lead-in and lead-out, posts its golden.
#[test]
fn brother_die_posts_its_golden() {
    let world = doc(vec![("opening", opening(0.0, 0.0))], vec![cut("Die1", "opening", WireSide::Die, (0.0, 0.0))]);
    let text = posts_golden(&world, DIE_GOLDEN, "die");
    obeys_block_laws(&text);
    let ls = lines(&text);
    let is_cut = |l: &&str| l.starts_with("G1 ") || l.starts_with("G2 ") || l.starts_with("G3 ");
    let g92 = ls.iter().position(|l| *l == "G92 X0. Y0.").unwrap_or_else(|| panic!("{text}"));
    let first = ls.iter().position(is_cut).expect("a cut");
    let last = ls.iter().rposition(is_cut).expect("a cut");
    assert!(g92 < first, "{text}");
    assert_eq!(ls[last], "G1 X0. Y0.", "the lead-out ends at the start hole:\n{text}");
}

/// An arc is G2 / G3 with I J measured from the arc's start (the Brother
/// rule), in both number formats.
#[test]
fn brother_arc_words_are_increments_from_the_start() {
    let mut recs = records();
    let mut made = false;
    for r in &mut recs {
        if let cnc::Record::Move(m) = r
            && m.kind == camcraft_app::cl::MoveKind::Feed
            && (m.x - 10.165).abs() < 1e-6
            && (m.y - 10.165).abs() < 1e-6
        {
            m.center = Some((10.165, 0.0));
            m.ccw = true;
            made = true;
        }
    }
    assert!(made, "the punch has its right side");
    let out = run_with(&recs, &serde_json::Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(lines(&out.program).contains(&"G3 X10.165 Y10.165 I0. J10.165"), "{}", out.program);
    let um = run_with(&recs, &json!({ "numberFormat": "micron" }));
    assert!(um.warnings.is_empty(), "{:?}", um.warnings);
    assert!(lines(&um.program).contains(&"G3 X10165 Y10165 I0 J10165"), "{}", um.program);
}

/// Done means: two cavities in one program - the wire is cut after the
/// first and threaded again at the second start hole, with a stop for
/// each; the operator stop of the first operation is an M00.
#[test]
fn brother_two_cavities_stop_to_cut_and_thread() {
    let mut first = cut("Die1", "left", WireSide::Die, (-20.0, 0.0));
    first.after = AfterOperation::OptionalStop;
    let second = cut("Die2", "right", WireSide::Die, (20.0, 0.0));
    let world = doc(vec![("left", opening(-20.0, 0.0)), ("right", opening(20.0, 0.0))], vec![first, second]);
    let text = posts_golden(&world, CAVITIES_GOLDEN, "cavities");
    obeys_block_laws(&text);
    let ls = lines(&text);
    let at = |w: &str| ls.iter().position(|l| *l == w).unwrap_or_else(|| panic!("no {w} in\n{text}"));
    let (g92, g0) = (at("G92 X-20. Y0."), at("G0 X20. Y0."));
    assert!(g92 < g0, "{text}");
    assert_eq!(count(&text, "G92"), 1, "one start point:\n{text}");
    assert_eq!(count(&text, "G40"), 2, "G40 at each threading point:\n{text}");
    // Thread + cut for each cavity, and the operator stop.
    assert_eq!(count(&text, "M00"), 5, "{text}");
    let cut_wire = ls.iter().position(|l| *l == "(CUT THE WIRE - REMOVE THE SLUG)").expect("cut the wire");
    let operator = at("(OPERATOR STOP)");
    let thread2 = ls.iter().rposition(|l| *l == "(THREAD THE WIRE AT THE START HOLE)").expect("thread again");
    assert!(cut_wire < operator && operator < g0 && g0 < thread2, "the wire is cut before the move to the second hole:\n{text}");
    let between = &ls[cut_wire..thread2];
    assert!(!between.iter().any(|l| l.starts_with("G1 ") || l.starts_with("G2 ") || l.starts_with("G3 ")), "no cut while the wire is out:\n{text}");
}

/// A skim keeps the wire threaded and stops for the skim's condition.
#[test]
fn brother_skim_stops_for_its_condition() {
    let mut c = cut("Punch1", "square", WireSide::Punch, (-20.0, 0.0));
    c.skims = vec![WireSkim { condition: "2".into(), reverse: false }];
    let world = doc(vec![("square", square())], vec![c]);
    let text = posts_golden(&world, SKIMS_GOLDEN, "skim");
    obeys_block_laws(&text);
    let ls = lines(&text);
    let skim = ls.iter().position(|l| *l == "(SKIM 1)").expect("the skim note");
    let load = ls.iter().position(|l| *l == "(LOAD CONDITION 2 AT THE CONTROL)").expect("the skim condition");
    assert!(skim < load && ls[load + 1] == "M00" && ls[load + 2] == "G40", "{text}");
    assert_eq!(count(&text, "M00"), 3, "thread, skim condition, cut:\n{text}");
}

fn records() -> Vec<cnc::Record> {
    posting::stream_records(&punch_doc()).expect("the wire section streams")
}

fn run_with(recs: &[cnc::Record], options: &serde_json::Value) -> post::engine::PostOutput {
    let m = parse_mch(machine_text()).expect("parses");
    post::engine::run_with(cps(), &post::machine::mirror(&m), &cnc::serialize(recs), options).expect("the engine runs")
}

fn with_param(mut recs: Vec<cnc::Record>, name: &str, value: serde_json::Value) -> Vec<cnc::Record> {
    let at = recs
        .iter()
        .position(|r| matches!(r, cnc::Record::Param { name, .. } if name == "EdmCondition"))
        .expect("the stream states its EDM condition");
    recs.insert(at + 1, cnc::Record::Param { name: name.into(), value });
    recs
}

fn cuts(program: &str) -> usize {
    program.lines().filter(|l| ["G1 ", "G2 ", "G3 "].iter().any(|g| l.starts_with(g))).count()
}

/// The declared options: integer micrometres, the work offset form, the
/// G210 condition call, no unit word, no O line, CR LF.
#[test]
fn brother_options_change_only_their_own_words() {
    let recs = records();
    let plain = run_with(&recs, &serde_json::Value::Null);
    assert!(plain.warnings.is_empty(), "{:?}", plain.warnings);

    let um = run_with(&recs, &json!({ "numberFormat": "micron" }));
    assert!(um.warnings.is_empty(), "{:?}", um.warnings);
    assert!(lines(&um.program).contains(&"G92 X-20000 Y0"), "{}", um.program);
    assert!(!um.program.lines().filter(|l| !l.starts_with('(')).any(|l| l.contains('.')), "no decimal point:\n{}", um.program);
    assert_eq!(cuts(&um.program), cuts(&plain.program));

    let inch_um = run_with(&recs, &json!({ "numberFormat": "micron", "Units": "inch" }));
    assert!(inch_um.warnings.iter().any(|w| w.contains("Integer um")), "{:?}", inch_um.warnings);
    assert_eq!(cuts(&inch_um.program), 0, "{}", inch_um.program);

    let wo = run_with(&recs, &json!({ "startPoint": "work-offset" }));
    assert!(wo.warnings.is_empty(), "{:?}", wo.warnings);
    assert!(lines(&wo.program).contains(&"G54") && lines(&wo.program).contains(&"G0 X-20. Y0."), "{}", wo.program);
    assert_eq!(count(&wo.program, "G92"), 0, "{}", wo.program);

    let g210 = run_with(&recs, &json!({ "conditionCall": "g210" }));
    assert!(g210.warnings.is_empty(), "{:?}", g210.warnings);
    assert!(lines(&g210.program).contains(&"G210 U1"), "{}", g210.program);
    assert!(!g210.program.contains("LOAD CONDITION"), "{}", g210.program);

    let bare = run_with(&recs, &json!({ "unitWord": false, "programNumber": false, "lineEnding": "crlf" }));
    assert!(bare.warnings.is_empty(), "{:?}", bare.warnings);
    assert!(lines(&bare.program).contains(&"G90") && !bare.program.contains("O0001"), "{}", bare.program);
}

/// A G210 call needs a stored condition number; a word id is refused.
#[test]
fn brother_g210_refuses_a_condition_that_is_not_a_number() {
    let mut recs = records();
    for r in &mut recs {
        if let cnc::Record::Param { name, value } = r
            && name == "EdmCondition"
        {
            *value = json!("R1");
        }
    }
    let out = run_with(&recs, &json!({ "conditionCall": "g210" }));
    assert!(out.warnings.iter().any(|w| w.contains("Punch1") && w.contains("condition number")), "{:?}", out.warnings);
    assert_eq!(cuts(&out.program), 0, "{}", out.program);
}

/// Done means: taper, 4-axis, an angle word and a leaning move refuse by
/// name; no U V word is written.
#[test]
fn brother_refuses_taper_by_name() {
    let recs = records();
    for (name, value, said) in [
        ("WireTaper", json!(3.0), "is tapered"),
        ("WireFourAxis", json!("arc-length"), "4-axis"),
        ("WireTaperDialect", json!("angle"), "is tapered"),
    ] {
        let out = run_with(&with_param(recs.clone(), name, value), &serde_json::Value::Null);
        assert!(out.warnings.iter().any(|w| w.contains("Punch1") && w.contains(said) && w.contains("taper code is not confirmed")), "{name}: {:?}", out.warnings);
        assert_eq!(cuts(&out.program), 0, "{name}: {}", out.program);
    }
    let mut lean = recs;
    let m = lean.iter().rposition(|r| matches!(r, cnc::Record::Move(m) if m.kind == camcraft_app::cl::MoveKind::Feed)).expect("a cut");
    lean.insert(m, cnc::Record::Param { name: "WireU".into(), value: json!(0.5) });
    lean.insert(m + 1, cnc::Record::Param { name: "WireV".into(), value: json!(0.0) });
    let out = run_with(&lean, &serde_json::Value::Null);
    assert!(out.warnings.iter().any(|w| w.contains("a leaning move")), "{:?}", out.warnings);
    let code = |l: &str| l.split('(').next().unwrap_or_default().to_owned();
    assert!(!out.program.lines().any(|l| code(l).split_whitespace().any(|w| w.starts_with(['U', 'V']))), "{}", out.program);
}

/// A trip home, a spindle and a non-wire machine refuse by name.
#[test]
fn brother_refuses_home_spindle_and_a_mill() {
    let recs = records();
    let home = run_with(&with_param(recs.clone(), "AfterOperation", json!("home")), &serde_json::Value::Null);
    assert!(home.warnings.iter().any(|w| w.contains("Punch1") && w.contains("trip home")), "{:?}", home.warnings);
    let rpm = run_with(&with_param(recs.clone(), "SpindleSpeed", json!(1000)), &serde_json::Value::Null);
    assert!(rpm.warnings.iter().any(|w| w.contains("rpm")), "{:?}", rpm.warnings);
    let mill = std::fs::read_to_string("../../assets/machines/3axis-vmc.mch").expect("the vmc");
    let m = parse_mch(&mill).expect("parses");
    let out = post::engine::run_with(cps(), &post::machine::mirror(&m), &cnc::serialize(&recs), &serde_json::Value::Null).expect("runs");
    assert!(out.warnings.iter().any(|w| w.contains("is not declared kind wire_edm")), "{:?}", out.warnings);
    assert_eq!(cuts(&out.program), 0, "{}", out.program);
}

#[test]
fn brother_post_serves_wire_edms_only_and_is_never_the_default() {
    assert!(WIRE_POSTS.contains(&BROTHER));
    assert!(posting::post_serves(BROTHER, Kind::WireEdm));
    for k in [Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma, Kind::SinkerEdm] {
        assert!(!posting::post_serves(BROTHER, k), "{k:?}");
    }
    assert_eq!(WIRE_POSTS.first(), Some(&"Generic ISO Wire EDM"), "the generic post stays the default");
}

/// The shipped HS-70A: a wire EDM that names the Brother post, states no
/// travel that no manual gives, and marks its conditions EXAMPLE.
#[test]
fn the_brother_hs70a_machine_validates_and_states_no_invented_travel() {
    use camcraft_app::machine::{library, validate::validate_text};
    let entry = library::builtins().into_iter().find(|e| e.name == MACHINE).expect("the machine is in the library");
    assert_eq!(entry.kind, Some(Kind::WireEdm));
    let text = machine_text();
    assert_eq!(validate_text(text), vec![], "the machine file validates clean");
    let m = parse_mch(text).expect("parses");
    assert!(m.axes.iter().all(|a| a.travel.is_none() && a.rapid.is_none()), "no invented travel or rapid: {:?}", m.axes);
    assert_eq!(m.post.as_deref(), Some(BROTHER), "the machine names the Brother post");
    let edm = m.edm.as_ref().expect("an EDM section");
    assert_eq!(edm.awt, Some(false));
    assert_eq!(edm.max_taper_deg, None, "no taper limit invented");
    let raw: serde_json::Value = serde_json::from_str(text).expect("json");
    for c in raw["edm"]["conditions"].as_array().expect("conditions") {
        assert!(c["notes"].as_str().unwrap_or_default().starts_with("EXAMPLE"), "{c}");
    }
}
