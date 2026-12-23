//! #4095: a hole made by the deep-hole pecking group reaches every post as the plain
//! moves of its chain - no cycle record, so no post writes a canned peck cycle that would
//! run a different motion than the one that was verified. The audit runs one such hole
//! through each shipped mill post and asserts, for each, that the program holds the chain's
//! depths and no canned-cycle word, or that the post refuses by name (the list of those is
//! pinned and empty). The two Heidenhain posts are the one exception, and it is pinned too: on a
//! control that makes this chain itself they write cycle 205 for the hole, after they compared
//! each chain move with the cycle's own (`deep_peck_native`).
//!
//! Provenance: our own audit over the shipped posts; the cycle words are the public RS-274 /
//! ISO 6983 canned cycles, Siemens CYCLE8x calls and the Klartext CYCL DEF / CYCL CALL words.
//!
//! Gate map: covers assets/posts/*.cps (the chain of a hole), camcraft_post::post::dump,
//! camcraft_post::post::engine.

use camcraft_post::cl::{Cycle, CycleKind, DeepPeck, MoveKind, PathBuilder, Toolpath, DEEP_PECK_MIN_LENGTH};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{cnc, dump, engine, Dump};
use std::path::Path;

const R: f64 = 0.0;
const HOP: f64 = 5.0;
/// The depths of the chain below: the deepened start, then each peck, then the bottom.
const DEPTHS: [f64; 5] = [-3.0, -8.0, -13.0, -18.0, -20.0];

/// Posts that post no mill drilling at all (EDM, wire, plasma, waterjet, laser).
const NO_MILL_DRILLING: [&str; 10] = [
    "agie-native",
    "brother-hs-wire",
    "g-edm",
    "grbl-laser",
    "sinker-iso",
    "sodick-ln2w",
    "sodick-wire",
    "tormach-plasma",
    "waterjet-iso",
    "wire-iso",
];

/// The lathe posts. The group is refused on a lathe machine by name (command door and
/// generator), so a chain should never reach them; the audit below still runs one through
/// each, so that what they do with it is known and pinned.
const LATHE_POSTS: [&str; 4] = ["centroid-lathe", "fanuc-lathe", "haas-lathe", "tormach-lathe"];

/// The mill posts that refuse the chain by name. None: every one writes it.
const REFUSE_THE_CHAIN: [&str; 0] = [];

/// The posts that write cycle 205 (DIN/ISO: G205) for the hole on the control of the Picomax 55 file.
const WRITE_CYCLE_205: [&str; 2] = ["heidenhain", "heidenhain-klartext"];

pub(super) fn read(rel: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
        .replace("\r\n", "\n")
}

/// One hole of the chain of the group (start 3, peck 5, advance stop 1), as motion makes it.
fn program(xy: f64) -> Toolpath {
    let at = |z: f64| Point3::new(xy, xy, z);
    let mut b = PathBuilder::new(at(HOP));
    b.push(MoveKind::Rapid, at(R), None);
    let fm = b.moves_len();
    b.push(MoveKind::Plunge, at(-3.0), Some(40.0));
    b.push(MoveKind::Plunge, at(-8.0), Some(100.0));
    for (down, to) in [(-7.0, -13.0), (-12.0, -18.0), (-17.0, -20.0)] {
        b.push(MoveKind::Rapid, at(R), None);
        b.push(MoveKind::Rapid, at(down), None);
        b.push(MoveKind::Plunge, at(to), Some(100.0));
    }
    let deep = DeepPeck {
        decrement: 0.0,
        min_peck: 0.0,
        chip_break_depth: 0.0,
        chip_break_retract: 0.0,
        advance_stop: 1.0,
        start_depth: 3.0,
        preposition_feed: Some(40.0),
    };
    b.push_cycle(Cycle {
        kind: CycleKind::Deep,
        xy: Point2::new(xy, xy),
        r_z: R,
        bottom_z: -20.0,
        entry_z: 0.0,
        peck: 5.0,
        dwell: 0.0,
        first_move: fm,
        deep: Some(deep),
    });
    b.push(MoveKind::Rapid, at(HOP), None);
    b.finish()
}

fn stream() -> String {
    stream_at(10.0)
}

/// The same hole over (`xy`, `xy`); a lathe's axial hole is on the spindle axis (0, 0).
fn stream_at(xy: f64) -> String {
    stream_of(&program(xy))
}

fn stream_of(t: &Toolpath) -> String {
    let d = Dump {
        op_name: "Deep",
        tool_number: 4,
        tool_name: "DRILL 6",
        tool_kind: "drill",
        tool_diameter: 6.0,
        rpm: 900.0,
        clearance_z: HOP,
        retract_z: HOP,
        top_z: 0.0,
        stock: [-50.0, 50.0, -50.0, 50.0],
        stock_top_z: 0.0,
        stock_bottom_z: Some(-30.0),
        ..Dump::default()
    };
    cnc::serialize(&dump(t, &d))
}

/// The 3-axis mill (the lathe file for a lathe post); the HEIDENHAIN posts take the Picomax 55 file, which states its control (iTNC 530, NC 340490-03).
fn mill(stem: &str) -> serde_json::Value {
    if stem.starts_with("heidenhain") {
        let parsed = camcraft_post::machine::parse_mch(&read("assets/machines/fehlmann-picomax55.mch")).expect("the Picomax file");
        return camcraft_post::post::machine::mirror(&parsed);
    }
    let file = if LATHE_POSTS.contains(&stem) { "lathe.mch" } else { "3axis-vmc.mch" };
    serde_json::from_str(&read(&format!("assets/machines/{file}"))).expect("machine json")
}

fn posts() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts"))
        .expect("the post folder")
        .filter_map(|e| e.ok()?.path().file_stem()?.to_str().map(str::to_owned))
        .collect();
    v.retain(|s| !s.eq_ignore_ascii_case("agents"));
    v.sort();
    v.dedup();
    v
}

/// The numbers that follow a `Z` in the program text.
pub(super) fn z_words(text: &str) -> Vec<f64> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    for (i, c) in b.iter().enumerate() {
        if *c != b'Z' || (i > 0 && b[i - 1].is_ascii_alphabetic()) {
            continue;
        }
        let rest = &text[i + 1..];
        let end = rest.find(|ch: char| !(ch.is_ascii_digit() || ch == '-' || ch == '+' || ch == '.')).unwrap_or(rest.len());
        if let Ok(v) = rest[..end].parse::<f64>() {
            out.push(v);
        }
    }
    out
}

fn cycle_words(text: &str) -> Vec<String> {
    let banned = ["G73", "G74", "G76", "G81", "G82", "G83", "G84", "G85", "G86", "G87", "G88", "G89"];
    let mut found = Vec::new();
    for line in text.lines() {
        let code = line.split(['(', ';']).next().unwrap_or("");
        for w in code.split_whitespace() {
            if banned.contains(&w) {
                found.push(format!("{w} in `{line}`"));
            }
        }
        if ["CYCL DEF 20", "CYCL DEF 21", "CYCL DEF 26"].iter().any(|d| code.contains(d)) || code.contains("CYCL CALL") || code.contains("CYCLE8") || code.contains("CYCLE 8") {
            found.push(format!("a cycle call in `{line}`"));
        }
    }
    found
}

#[test]
fn every_mill_post_writes_the_chain_as_plain_moves_or_refuses_by_name() {
    let text = stream();
    assert!(!text.contains("CYCLE"), "the dump hands no cycle record to a post for this hole:\n{text}");
    let mut refused: Vec<String> = Vec::new();
    for stem in posts() {
        if NO_MILL_DRILLING.contains(&stem.as_str()) || LATHE_POSTS.contains(&stem.as_str()) {
            continue;
        }
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let out = match engine::run(&cps, &mill(&stem), &text) {
            Ok(o) => o,
            Err(e) => {
                refused.push(format!("{stem}: {e}"));
                continue;
            }
        };
        if !out.warnings.is_empty() {
            refused.push(format!("{stem}: {:?}", out.warnings));
            continue;
        }
        let zs = z_words(&out.program);
        if WRITE_CYCLE_205.contains(&stem.as_str()) {
            // The iTNC 530 of the Picomax file makes this chain itself (start 3 at feed 40): one cycle, one call, no chain move.
            let calls = out.program.lines().filter(|l| l.ends_with("CYCL CALL") || l.contains(" M99")).count();
            assert!(out.program.contains("Q379=+3") && out.program.contains("Q253=+40") && calls == 1, "{stem}:\n{}", out.program);
            assert!(!DEPTHS.iter().any(|want| zs.iter().any(|z| (z - want).abs() < 1e-3)), "{stem} writes the chain too: {zs:?}\n{}", out.program);
            continue;
        }
        assert!(cycle_words(&out.program).is_empty(), "{stem} wrote a canned cycle: {:?}\n{}", cycle_words(&out.program), out.program);
        for want in DEPTHS {
            assert!(
                zs.iter().any(|z| (z - want).abs() < 1e-3 || (z - want / 25.4).abs() < 1e-3),
                "{stem} does not write the depth {want}: {zs:?}\n{}",
                out.program
            );
        }
    }
    let names: Vec<&str> = refused.iter().map(|r| r.split(':').next().unwrap_or("")).collect();
    assert_eq!(names, REFUSE_THE_CHAIN, "posts that refuse the chain, with their words: {refused:#?}");
}

/// The two Heidenhain dialects write the chain as their own linear blocks, from R to the bottom, on a control that does not
/// make this chain itself (a TNC 640: its deepened start is not the chain's).
#[test]
fn the_heidenhain_posts_write_linear_blocks_for_the_chain() {
    for stem in ["heidenhain-klartext", "heidenhain"] {
        let tnc640 = super::deep_peck_native::machine("TNC 640", "340595-18");
        let out = engine::run(&read(&format!("assets/posts/{stem}.cps")), &tnc640, &stream()).expect("runs");
        assert!(out.warnings.is_empty() && cycle_words(&out.program).is_empty(), "{stem}: {:?}\n{}", out.warnings, out.program);
        let linear = |l: &&str| l.starts_with("L ") || l.split_whitespace().any(|w| w == "L" || w == "G01" || w == "G1");
        let blocks = out.program.lines().filter(linear).filter(|l| l.contains("Z-")).count();
        assert!(blocks >= DEPTHS.len(), "{stem}: {blocks} cutting blocks:\n{}", out.program);
    }
}

/// The lathe posts are audited too (#4095 review): each one either writes the chain's depths
/// with no canned-cycle word, or refuses by name. Which of the two is pinned.
/// (The hole stands on the spindle axis, where a lathe's axial hole is.)
#[test]
fn every_lathe_post_is_audited_for_the_chain() {
    let text = stream_at(0.0);
    let mut seen: Vec<String> = Vec::new();
    for stem in LATHE_POSTS {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        match engine::run(&cps, &mill(stem), &text) {
            Err(e) => seen.push(format!("{stem}: refuses: {e}")),
            Ok(o) if !o.warnings.is_empty() => seen.push(format!("{stem}: warns: {:?}", o.warnings)),
            Ok(o) => {
                assert!(cycle_words(&o.program).is_empty(), "{stem} wrote a canned cycle: {:?}\n{}", cycle_words(&o.program), o.program);
                let zs = z_words(&o.program);
                let all = DEPTHS.iter().all(|want| zs.iter().any(|z| (z - want).abs() < 1e-3 || (z - want / 25.4).abs() < 1e-3));
                seen.push(format!("{stem}: {}", if all { "writes the chain" } else { "writes some other motion" }));
            }
        }
    }
    // On the spindle axis each lathe post writes the chain; a hole off the axis is the posts' own milling refusal.
    let want: Vec<String> = LATHE_POSTS.iter().map(|s| format!("{s}: writes the chain")).collect();
    assert_eq!(seen, want);
}

/// Holes with an advance stop at the floor of the group (`DEEP_PECK_MIN_LENGTH`), each cut to its own
/// depth: from -5 down in steps of 0.0013 mm, so that the depths fall anywhere between the posted steps.
fn floor_program(holes: usize) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, HOP));
    for i in 0..holes {
        let x = i as f64;
        let cut = -5.0 - 0.0013 * i as f64;
        let at = |z: f64| Point3::new(x, 0.0, z);
        b.push(MoveKind::Rapid, at(HOP), None);
        b.push(MoveKind::Rapid, at(R), None);
        b.push(MoveKind::Plunge, at(cut), Some(100.0));
        b.push(MoveKind::Rapid, at(R), None);
        b.push(MoveKind::Rapid, at(cut + DEEP_PECK_MIN_LENGTH), None);
        b.push(MoveKind::Plunge, at(cut - 5.0), Some(100.0));
        b.push(MoveKind::Rapid, at(HOP), None);
    }
    b.finish()
}

/// Review of #8022: the rapid back into the hole must end above the depth already cut in the program as
/// written, not only in the chain. An inch post writes 0.0001 in = 0.00254 mm steps, and the stream rounds
/// to 0.001 mm before that: at a floor of 0.001 mm the two words were the same in many depths.
#[test]
fn the_smallest_advance_stop_is_written_above_the_cut_depth_in_each_program_unit() {
    const HOLES: usize = 40;
    let text = stream_of(&floor_program(HOLES));
    let (mut checked, mut wrong) = (Vec::new(), Vec::new());
    for stem in posts() {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let mill_post = !NO_MILL_DRILLING.contains(&stem.as_str()) && !LATHE_POSTS.contains(&stem.as_str());
        if !mill_post || !cps.contains("programUnits = \"mm inch\"") {
            continue;
        }
        for unit in ["mm", "inch"] {
            let out = engine::run_with(&cps, &mill(&stem), &text, &serde_json::json!({ "Units": unit })).unwrap_or_else(|e| panic!("{stem} {unit}: {e}"));
            assert!(out.warnings.is_empty(), "{stem} {unit}: {:?}", out.warnings);
            let zs = z_words(&out.program);
            // The cut, the rapid to R (Z0), the rapid back into the hole.
            let back: Vec<_> = zs.windows(3).filter(|w| w[0] < 0.0 && w[1] == 0.0 && w[2] < 0.0).collect();
            assert_eq!(back.len(), HOLES, "{stem} {unit}: {zs:?}");
            let on_the_cut = back.iter().filter(|w| w[2] <= w[0]).count();
            if on_the_cut > 0 {
                wrong.push(format!("{stem} {unit}: {on_the_cut} of {HOLES} rapids end on the cut depth"));
            }
        }
        checked.push(stem);
    }
    assert!(checked.len() >= 5 && checked.iter().any(|s| s == "fanuc"), "the mill posts that write inch: {checked:?}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
