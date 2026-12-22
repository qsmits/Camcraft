//! #7966: `camcraft-sim check` names a cut made with the spindle stopped.
//! Provenance: the issue's fanuc program. No vendor material.

use super::args::{self, Parsed};
use super::judge;
use crate::{EXIT_FAILED, EXIT_NOT_JUDGED};

fn judge_text(tag: &str, text: &str, tools: &str) -> super::report::Report {
    let path = std::env::temp_dir().join(format!("camcraft-7966-{tag}-{}.nc", std::process::id()));
    std::fs::write(&path, text).expect("write program");
    let args = vec![
        path.display().to_string(),
        "--dialect".into(),
        "fanuc".into(),
        "--stock".into(),
        "-40,-20,-10,40,20,0".into(),
        "--tools".into(),
        tools.into(),
        "--wcs".into(),
        "G54=0,0,50".into(),
        "--start".into(),
        "-30,0,100".into(),
    ];
    let parsed = args::parse(&args).expect("arguments");
    let Parsed::Run(a) = parsed else {
        panic!("help");
    };
    let report = judge(&a).unwrap_or_else(|e| panic!("judge: {e}"));
    let _ = std::fs::remove_file(&path);
    report
}

const CUT: &str = "\
G21
G90 G17 G94 G54 G40 G49 G80
T1 M6
G43 H1
G0 X-30. Y0. Z10.
G0 Z2.
G1 Z-2. F300.
G1 X30. F600.
G0 Z10.
M30
";

#[test]
fn a_stopped_spindle_cut_fails_on_the_nc_line() {
    let report = judge_text("cut", CUT, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(
        text.contains("line 7") && text.to_ascii_lowercase().contains("spindle"),
        "{text}"
    );
    assert!(
        text.contains("line 8") && text.to_ascii_lowercase().contains("spindle"),
        "{text}"
    );
    assert!(text.contains("PASS        stock"), "{text}");
    assert_eq!(report.exit_code(), EXIT_FAILED, "{text}");
}

const SPINNING: &str = "\
G21
G90 G17 G94 G54 G40 G49 G80
T1 M6
S8000 M3
G43 H1
G0 X-30. Y0. Z10.
G0 Z2.
G1 Z-2. F300.
G1 X30. F600.
G0 Z10.
M30
";

#[test]
fn a_running_spindle_is_not_a_stopped_cut() {
    let report = judge_text("run", SPINNING, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(text.contains("PASS        spindle"), "{text}");
    assert!(!text.contains("FAIL        spindle"), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}

/// The spindle lines of a report that name NC line `n`.
fn spindle_lines(text: &str, n: usize) -> Vec<&str> {
    let needle = format!("line {n}:");
    text.lines().filter(|l| l.contains("spindle") && l.contains(&needle)).collect()
}

/// The program `CUT` with other cut lines 5 to 8 (the approach, the plunge and the feed).
fn cut_with(approach: &str, plunge: &str, feed: &str) -> String {
    format!("G21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\n{approach}\nG0 Z2.\n{plunge}\n{feed}\nG0 Z10.\nM30\n")
}

/// Review of #7979: a cut thinner than the rapid probe's tolerance (one cell, 0.625 mm
/// for this tool) is never `PASS spindle`. It is a finding, or it is named not judged.
fn assert_never_passes(tag: &str, nc: &str, lines: &[usize], exit: u8) {
    let report = judge_text(tag, nc, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(!text.contains("PASS        spindle"), "{text}");
    for &n in lines {
        let named = spindle_lines(&text, n);
        assert!(named.iter().any(|l| l.starts_with("FAIL") || l.starts_with("NOT JUDGED")), "line {n}: {text}");
    }
    assert_eq!(report.exit_code(), exit, "{text}");
}

#[test]
fn a_half_millimetre_slot_with_the_spindle_stopped_never_passes() {
    let nc = cut_with("G0 X-30. Y0. Z10.", "G1 Z-0.5 F300.", "G1 X30. F600.");
    // 0.5 mm is under one cell: the field reads the centre of a cell and cannot prove the
    // cut, so each line is named not judged.
    assert_never_passes("shallow", &nc, &[7, 8], EXIT_NOT_JUDGED);
}

#[test]
fn a_one_millimetre_side_cut_with_the_spindle_stopped_never_passes() {
    // Y-24 puts 1 mm of the 10 mm tool in the stock (its edge is at Y-20). The plunge
    // at X-30 is in the stock too: the stock starts at X-40.
    let nc = cut_with("G0 X-30. Y-24. Z10.", "G1 Z-5. F300.", "G1 X30. F600.");
    // The rim reads a cell whose centre is 1.5 cells in the stock: a finding.
    assert_never_passes("side", &nc, &[7, 8], EXIT_FAILED);
}

#[test]
fn a_cut_below_the_stock_resolution_is_not_judged_on_its_line() {
    // 0.05 mm of the tool in the stock: the field cannot tell it from a touch.
    let nc = cut_with("G0 X-50. Y-24.95 Z10.", "G1 Z-5. F300.", "G1 X30. F600.");
    let report = judge_text("sliver", &nc, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(!text.contains("PASS        spindle"), "{text}");
    assert!(spindle_lines(&text, 8).iter().any(|l| l.starts_with("NOT JUDGED")), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}

#[test]
fn a_feed_clear_of_the_stock_with_the_spindle_stopped_passes() {
    // The feed runs 2 mm over the stock top: more than one cell clear.
    let nc = cut_with("G0 X-30. Y0. Z10.", "G1 Z2. F300.", "G1 X30. F600.");
    let report = judge_text("air", &nc, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(text.contains("PASS        spindle"), "{text}");
    assert!(!text.contains("NOT JUDGED  spindle"), "{text}");
}

/// RS-274/NGC §3.7.3: the spindle is stopped after a tool change.
#[test]
fn a_cut_after_a_tool_change_with_no_new_spindle_word_fails() {
    let nc = CUT.replace("T1 M6\n", "S8000 M3\nT1 M6\n");
    let report = judge_text("m6", &nc, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(spindle_lines(&text, 9).iter().any(|l| l.starts_with("FAIL")), "{text}");
    assert_eq!(report.exit_code(), EXIT_FAILED, "{text}");
}

#[test]
fn a_touch_probe_with_the_spindle_stopped_is_exempt() {
    let report = judge_text("probe", CUT, "T1=10:probe:flute=20:holder=40x50");
    let text = report.text();
    assert!(text.contains("PASS        spindle"), "{text}");
    assert!(!text.contains("FAIL        spindle"), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}
