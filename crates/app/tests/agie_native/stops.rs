//! Gate map: covers app::operation::agie_profile (the stop refusal) and
//! app::posting::agie (the written geometry file).
//! Provenance: flow slice 53c-2 and the 23 Dec audit of the native Agie
//! job: on this control the stop before a separation cut is the job's
//! own event, never a program stop in the geometry file (an imported
//! ISO with M00 or M01 draws no path on the emulated control), so no
//! road may write M00, M01, M0 or M1 into the native .ISO.

use super::{punch, separation};
use camcraft_app::commands::{EditOperationParams, History};
use camcraft_app::operation::AfterOperation;
use camcraft_app::posting;
use std::fs;

/// Any program stop word in `text`: M0 or M1 with any leading zeros.
fn stop_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.strip_prefix('M').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && matches!(n.trim_start_matches('0'), "" | "1")))
        .map(str::to_owned)
        .collect()
}

#[test]
fn an_operation_stop_on_a_wire_op_is_refused_on_the_agie_job() {
    for after in [AfterOperation::ProgramStop, AfterOperation::OptionalStop] {
        let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
        let tmp = tempfile::tempdir().expect("temp");
        let dest = tmp.path().join("STOPS");
        if let Ok(cmd) = EditOperationParams::with_after(&world, "wire1", after) {
            History::default().execute(&world, cmd);
            let why = posting::post_mounts_with_script_options(&world, &dest, Some(&separation(1.0))).expect_err("refused");
            assert!(why.contains("Agie Wire EDM jobs do not support additional stops"), "{after:?}: {why}");
        }
        assert!(!dest.exists(), "{after:?}: no job is written");
    }
}

#[test]
fn the_written_agie_geometry_file_holds_no_program_stop() {
    assert_eq!(stop_words("M00 M01 M0 M1 M02 M30 M10 X1.0"), ["M00", "M01", "M0", "M1"], "the scan itself");
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    let tmp = tempfile::tempdir().expect("temp");
    let dest = tmp.path().join("NOSTOP");
    posting::post_mounts_with_script_options(&world, &dest, Some(&separation(1.0))).expect("the native job posts");
    let iso = fs::read_to_string(dest.join("NOSTOP.ISO")).expect("iso");
    assert!(stop_words(&iso).is_empty(), "{iso}");
    // And every control-checked golden geometry file.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/nc/agie-native");
    for e in fs::read_dir(&dir).expect("goldens") {
        let p = e.expect("entry").path();
        if p.extension().is_some_and(|x| x == "ISO") {
            let text = String::from_utf8_lossy(&fs::read(&p).expect("read")).into_owned();
            assert!(stop_words(&text).is_empty(), "{}: {:?}", p.display(), stop_words(&text));
        }
    }
}
