//! #4350: the Doosan DNM post's rigid tap option, as the Fanuc post has it
//! (#2603). Off by default: a control whose rigid-tap parameter is set
//! taps rigid on G84 alone, and every existing Doosan program stays as it
//! posts today. On, the block right before each G84 block that opens a
//! cycle group is `M29 S<rpm>`, with the tap section's own spindle speed.
//! A bare X Y hole inside an open group needs none: rigid mode holds to G80.
//!
//! Provenance: FANUC Series 0i-MODEL F operator's manual (B-64604EN-2/01),
//! rigid tapping: M29 S before G84 selects rigid mode, G80 ends it. Behaviour
//! only. The goldens in `tests/golden/rigid_tap/` are our mapping's
//! regression record, not a reading taken on a control.
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_cycles doosan_rigid_tap::`
//!
//! Gate map: covers assets/posts/doosan-dnm.cps, camcraft_post::post::engine.

use crate::recorded;

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
        .replace("\r\n", "\n")
}

/// The shipped plain 3-axis DNM 5700, in the grammar the app hands the engine.
fn dnm() -> Value {
    let rel = "assets/machines/doosan-dnm-3axis.mch";
    machine::mirror(&parse_mch(&read(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")))
}

/// The tap's spindle speed, and a different drill speed after it: the M29
/// S word must carry the tap's own speed.
const TAP_RPM: u32 = 450;

/// An M10x1.5 tap section with three holes (the third at a new depth, so
/// it opens its own group), then a drill section (no M29).
const STREAM: &str = r#"; HSMW-CL v1 scale=0.001mm moves=20
PARAM WorkOffset 1
TOOL 15 "TAP M10X1.5"
PARAM SpindleSpeed 450
PARAM OperationName Tap
PARAM ClearancePlane 50
PARAM RetractPlane 10
SECTION
Rapid 14000 14000 10000
Rapid 14000 14000 2000
CYCLE TAP X14000 Y14000 Z-13000 R2000 F675000
Plunge 14000 14000 -13000 F675000
Rapid 14000 14000 2000
CYCLE TAP X30000 Y14000 Z-13000 R2000 F675000
Rapid 30000 14000 2000
Plunge 30000 14000 -13000 F675000
Rapid 30000 14000 2000
Rapid 30000 14000 10000
Rapid 50000 14000 10000
Rapid 50000 14000 2000
CYCLE TAP X50000 Y14000 Z-8000 R2000 F675000
Plunge 50000 14000 -8000 F675000
Rapid 50000 14000 2000
Rapid 50000 14000 10000
ENDSECTION
TOOL 14 "DRILL D8.5"
PARAM SpindleSpeed 3200
PARAM OperationName Drill
PARAM ClearancePlane 50
PARAM RetractPlane 10
SECTION
Rapid 20000 10000 10000
Rapid 20000 10000 2000
CYCLE DRILL X20000 Y10000 Z-5000 R2000 F200000
Plunge 20000 10000 -5000 F200000
Rapid 20000 10000 2000
Rapid 20000 10000 10000
ENDSECTION
"#;

fn post(stream: &str, options: Value) -> engine::PostOutput {
    engine::run_with(&read("assets/posts/doosan-dnm.cps"), &dnm(), stream, &options)
        .unwrap_or_else(|e| panic!("post engine: {e}"))
}

fn lines(p: &str) -> Vec<&str> {
    p.lines().map(str::trim).collect()
}

#[test]
fn doosan_rigid_tap_m29_s_precedes_each_g84_group_with_the_tap_speed() {
    let out = post(STREAM, json!({ "rigidTapM29": true }));
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    let lines = lines(&out.program);
    let g84: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("G84 ")).map(|(i, _)| i).collect();
    // The hop law (#994) ends each group with G80, which ends rigid mode, so
    // each of the three holes opens its own G84 group.
    assert_eq!(g84.len(), 3, "three G84 groups:\n{}", out.program);
    let want = format!("M29 S{TAP_RPM}");
    for &i in &g84 {
        assert!(i > 0 && lines[i - 1] == want, "{want} on the block right before G84:\n{}", out.program);
    }
    let m29 = lines.iter().filter(|l| l.starts_with("M29")).count();
    assert_eq!(m29, 3, "one M29 per G84 group, none on the drill:\n{}", out.program);
}

#[test]
fn doosan_rigid_tap_m29_is_off_by_default_and_off_posts_as_before() {
    let default = post(STREAM, Value::Null);
    let off = post(STREAM, json!({ "rigidTapM29": false }));
    assert!(default.warnings.is_empty(), "{:?}\n{}", default.warnings, default.program);
    assert!(default.program.contains("\nG84 "), "the tap posts:\n{}", default.program);
    assert!(!default.program.contains("M29"), "no M29 unless asked:\n{}", default.program);
    assert_eq!(off.program, default.program, "the option off posts as no option at all");
    golden("crates/post/tests/golden/rigid_tap/doosan-dnm_off.nc", &default.program);
}

#[test]
fn doosan_rigid_tap_m29_matches_its_golden() {
    let out = post(STREAM, json!({ "rigidTapM29": true }));
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    golden("crates/post/tests/golden/rigid_tap/doosan-dnm.nc", &out.program);
}

/// The off pin over every recorded edge-case stream of the Doosan suite:
/// none taps, so the option on or off posts each of them as the default.
/// The default itself is pinned by `script_goldens::script_doosan_dnm`.
#[test]
fn doosan_rigid_tap_option_leaves_every_recorded_stream_as_posted() {
    for case in ["arcs", "drill_full_diameter", "drill_retract", "empty_section", "extreme_coords", "full_circle", "full_circle_raw", "probe"] {
        let stream = read(&format!("crates/post/tests/recorded/streams/{case}.cnc"));
        let base = post(&stream, Value::Null);
        for v in [false, true] {
            let got = post(&stream, json!({ "rigidTapM29": v }));
            assert_eq!(got.program, base.program, "{case} with rigidTapM29={v}");
            assert_eq!(got.warnings, base.warnings, "{case} with rigidTapM29={v}");
        }
    }
}

/// A section with no spindle speed (a touch probe's 0 rpm) that asks a
/// tap: the cycle is not posted with `M29 S0`.
const NO_RPM: &str = r#"; HSMW-CL v1 scale=0.001mm moves=4
PARAM WorkOffset 1
PARAM ToolKind touch probe
PARAM SpindleSpeed 0
PARAM OperationName Tap
PARAM ClearancePlane 50
PARAM RetractPlane 10
TOOL 1 "PROBE"
SECTION
Rapid 14000 14000 10000
Rapid 14000 14000 2000
CYCLE TAP X14000 Y14000 Z-13000 R2000 F600000
Rapid 14000 14000 10000
ENDSECTION
"#;

#[test]
fn doosan_rigid_tap_m29_without_spindle_speed_is_refused_by_name() {
    let out = post(NO_RPM, json!({ "rigidTapM29": true }));
    assert!(
        out.warnings.iter().any(|w| w.contains("rigid tap M29 needs the section's spindle speed")),
        "{:?}\n{}",
        out.warnings,
        out.program
    );
    assert!(!out.program.contains("M29") && !out.program.contains("G84"), "{}", out.program);
}

#[test]
fn doosan_rigid_tap_m29_option_is_declared_off() {
    use camcraft_post::post::options::{declared_options, OptionValue};
    let schema = declared_options(&read("assets/posts/doosan-dnm.cps")).expect("schema");
    let o = schema.iter().find(|o| o.key == "rigidTapM29").expect("rigidTapM29 declared");
    assert_eq!(o.default, OptionValue::Bool(false));
    assert_eq!(o.title, "Rigid tap M29 before G84");
}

fn golden(rel: &str, program: &str) {
    let out = recorded::with_synthetic_marker("doosan-dnm", program);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        let p = repo(rel);
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{rel}: {e}"));
        }
        std::fs::write(p, &out).unwrap_or_else(|e| panic!("{rel}: {e}"));
        return;
    }
    assert_eq!(out, read(rel), "{rel} is stale; regenerate with WRITE_GOLDEN=1");
}
