//! #4095: a hole made by the deep-hole pecking group reaches every post as the plain
//! moves of its chain - no cycle record, so no post writes a canned peck cycle that would
//! run a different motion than the one that was verified. The audit runs one such hole
//! through each shipped mill post and asserts, for each, that the program holds the chain's
//! depths and no canned-cycle word, or that the post refuses by name (the list of those is
//! pinned and empty).
//!
//! Provenance: our own audit over the shipped posts; the cycle words are the public RS-274 /
//! ISO 6983 canned cycles, Siemens CYCLE8x calls and the Klartext CYCL DEF / CYCL CALL words.
//!
//! Gate map: covers assets/posts/*.cps (the chain of a hole), camcraft_post::post::dump,
//! camcraft_post::post::engine.

use camcraft_post::cl::{Cycle, CycleKind, DeepPeck, MoveKind, PathBuilder, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{cnc, dump, engine, Dump};
use std::path::Path;

const R: f64 = 0.0;
const HOP: f64 = 5.0;
/// The depths of the chain below: the deepened start, then each peck, then the bottom.
const DEPTHS: [f64; 5] = [-3.0, -8.0, -13.0, -18.0, -20.0];

/// Posts that post no mill drilling at all (EDM, wire, plasma, waterjet, laser, lathes).
const NO_MILL_DRILLING: [&str; 14] = [
    "agie-native",
    "brother-hs-wire",
    "centroid-lathe",
    "fanuc-lathe",
    "g-edm",
    "grbl-laser",
    "haas-lathe",
    "sinker-iso",
    "sodick-ln2w",
    "sodick-wire",
    "tormach-lathe",
    "tormach-plasma",
    "waterjet-iso",
    "wire-iso",
];

/// The mill posts that refuse the chain by name. None: every one writes it.
const REFUSE_THE_CHAIN: [&str; 0] = [];

fn read(rel: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
        .replace("\r\n", "\n")
}

/// One hole of the chain of the group (start 3, peck 5, advance stop 1), as motion makes it.
fn program() -> Toolpath {
    let at = |z: f64| Point3::new(10.0, 10.0, z);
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
        xy: Point2::new(10.0, 10.0),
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
    let d = Dump {
        op_name: "Deep",
        tool_number: 4,
        tool_name: "DRILL 6",
        tool_diameter: 6.0,
        rpm: 900.0,
        clearance_z: HOP,
        retract_z: HOP,
        top_z: 0.0,
        ..Dump::default()
    };
    cnc::serialize(&dump(&program(), &d))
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
fn z_words(text: &str) -> Vec<f64> {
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
            if banned.iter().any(|b| w == *b) {
                found.push(format!("{w} in `{line}`"));
            }
        }
        if code.contains("CYCL DEF") || code.contains("CYCL CALL") || code.contains("CYCLE8") || code.contains("CYCLE 8") {
            found.push(format!("a cycle call in `{line}`"));
        }
    }
    found
}

#[test]
fn every_mill_post_writes_the_chain_as_plain_moves_or_refuses_by_name() {
    let mch = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine json");
    let text = stream();
    assert!(!text.contains("CYCLE"), "the dump hands no cycle record to a post for this hole:\n{text}");
    let mut refused: Vec<String> = Vec::new();
    for stem in posts() {
        if NO_MILL_DRILLING.contains(&stem.as_str()) {
            continue;
        }
        let cps = read(&format!("assets/posts/{stem}.cps"));
        let out = match engine::run(&cps, &mch, &text) {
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
        assert!(cycle_words(&out.program).is_empty(), "{stem} wrote a canned cycle: {:?}\n{}", cycle_words(&out.program), out.program);
        let zs = z_words(&out.program);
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

/// The two Heidenhain dialects write the chain as their own linear blocks, from R to the bottom.
#[test]
fn the_heidenhain_posts_write_linear_blocks_for_the_chain() {
    let mch = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine json");
    for (stem, linear) in [("heidenhain-klartext", "L "), ("heidenhain", "G1")] {
        let out = engine::run(&read(&format!("assets/posts/{stem}.cps")), &mch, &stream()).expect("runs");
        let blocks = out.program.lines().filter(|l| l.contains(linear) && l.contains("Z-")).count();
        assert!(blocks >= DEPTHS.len(), "{stem}: {blocks} cutting blocks:\n{}", out.program);
    }
}
