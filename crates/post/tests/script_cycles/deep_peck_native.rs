//! #4095: the two Heidenhain posts write cycle 205 UNIVERSAL PECKING (DIN/ISO: G205) for a hole of
//! the deep-hole pecking group where the stated control makes the hole's chain itself, and keep the
//! chain for every other hole. Before a cycle replaces a chain, the post builds the control's moves
//! from the Q values that it writes and compares each chain move with them; a difference is a
//! refusal by name (`refusals`).
//!
//! The four holes of `cases` are the station cases of docs/decisions/4095-native-205.md (chip
//! breaking off and on, the deepened start off and on). Their programs are the goldens `deep_205_*`
//! (the cycle) and `deep_chain_*` (the same stream without the section's numbers: the chain).
//!
//! Provenance: our own fixtures and our own second writing of the chain law of
//! `camcraft_motion::drilling::deep_peck`; the Q lists are those of the public HEIDENHAIN manuals
//! that `crates/post/src/post/deep_chain/c205.rs` names (behaviour only). No vendor material.
//!
//! Gate map: covers camcraft_post::post::deep_chain (mark, numbers, c205::C205_JS),
//! assets/posts/heidenhain-klartext.cps and assets/posts/heidenhain.cps (deepMove, deepCycle).

use super::deep_peck_chain::{read, z_words};
use super::recorded;
use camcraft_post::cl::{Cycle, CycleKind, DeepPeck, MoveKind, PathBuilder, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{cnc, dump, engine, Dump};
use serde_json::{json, Value};

#[path = "deep_peck_native/refusals.rs"]
mod refusals;

const HOP: f64 = 5.0;
pub(super) const KLARTEXT: &str = "heidenhain-klartext";
pub(super) const ISO: &str = "heidenhain";
const POSTS: [&str; 2] = [KLARTEXT, ISO];

/// One hole of the group: X, the R plane, the bottom, the first peck, the group and the feed.
#[derive(Clone, Copy)]
struct Hole {
    x: f64,
    r: f64,
    bottom: f64,
    p0: f64,
    g: DeepPeck,
    f: f64,
}

/// The hole of station case A: R at Z+2, bottom Z-30, pecks 10, 7, 4, 4, 4 and the rest.
fn hole() -> Hole {
    let g = DeepPeck {
        decrement: 3.0,
        min_peck: 4.0,
        chip_break_depth: 0.0,
        chip_break_retract: 0.2,
        advance_stop: 1.5,
        start_depth: 0.0,
        preposition_feed: None,
    };
    Hole { x: 0.0, r: 2.0, bottom: -30.0, p0: 10.0, g, f: 30.0 }
}

fn breaks(h: Hole) -> Hole {
    Hole { g: DeepPeck { chip_break_depth: 3.2, chip_break_retract: 2.0, ..h.g }, ..h }
}

fn start(h: Hole) -> Hole {
    Hole { g: DeepPeck { start_depth: 12.0, preposition_feed: Some(120.0), ..h.g }, ..h }
}

/// The four station cases, in the order of the `native` column of `CONTROLS`.
fn cases() -> [(&'static str, Hole); 4] {
    [("plain", hole()), ("breaks", breaks(hole())), ("start", start(hole())), ("start_breaks", start(breaks(hole())))]
}

/// (model, NC software, the resolver's cycle 205 level, which of `cases` are cycle 205 there).
/// A deepened start is the cycle on an iTNC 530 only; chip breaking on the iTNC 530 60642x-04
/// (proved on the station) and on the releases whose manuals state it ("q373").
const CONTROLS: [(&str, &str, &str, [bool; 4]); 7] = [
    ("iTNC 530", "340420-05", "q257", [true, false, false, false]),
    ("TNC 426", "280474-01", "q257", [true, false, false, false]),
    ("iTNC 530", "340490-03", "q379", [true, false, true, false]),
    ("iTNC 530", "606425-04", "q208", [true, true, true, true]),
    ("TNC 640", "340590-02", "q379", [true, false, false, false]),
    ("TNC 640", "340595-08", "q208", [true, false, false, false]),
    ("TNC 640", "340595-18", "q373", [true, true, false, false]),
];

/// The chain of one hole as `camcraft_motion::drilling::deep_peck` makes it (written a second time
/// here): the moves below R, ending on the bottom.
fn chain(h: &Hole) -> Vec<(MoveKind, f64, Option<f64>)> {
    let g = h.g;
    let mut out = Vec::new();
    let mut prev = h.r - g.start_depth;
    if g.start_depth > 0.0 {
        out.push((MoveKind::Plunge, prev, Some(g.preposition_feed.unwrap_or(h.f))));
    }
    let mut peck = h.p0;
    for k in 1..4096 {
        if k >= 2 && g.decrement > 0.0 {
            peck = (peck - g.decrement).max(g.min_peck);
        }
        let target = (prev - peck).max(h.bottom);
        let c = g.chip_break_depth;
        if c > 0.0 && c < prev - target - 1e-9 {
            let mut cut = prev;
            while cut - c > target + 1e-9 {
                cut -= c;
                out.push((MoveKind::Plunge, cut, Some(h.f)));
                out.push((MoveKind::Rapid, (cut + g.chip_break_retract).min(h.r), None));
            }
        }
        out.push((MoveKind::Plunge, target, Some(h.f)));
        if target <= h.bottom + 1e-9 {
            return out;
        }
        out.push((MoveKind::Rapid, h.r, None));
        out.push((MoveKind::Rapid, target + g.advance_stop, None));
        prev = target;
    }
    panic!("the chain does not end");
}

/// The holes as the Drill operation hands them over: to R, the chain, straight up to the hop plane.
fn path(holes: &[Hole]) -> Toolpath {
    let at = |h: &Hole, z: f64| Point3::new(h.x, 0.0, z);
    let mut b = PathBuilder::new(at(&holes[0], HOP));
    for (i, h) in holes.iter().enumerate() {
        if i > 0 {
            b.push(MoveKind::Rapid, at(h, HOP), None);
        }
        b.push(MoveKind::Rapid, at(h, h.r), None);
        let first_move = b.moves_len();
        for (kind, z, feed) in chain(h) {
            b.push(kind, at(h, z), feed);
        }
        b.push_cycle(Cycle {
            kind: CycleKind::Deep,
            xy: Point2::new(h.x, 0.0),
            r_z: h.r,
            bottom_z: h.bottom,
            entry_z: 0.0,
            peck: h.p0,
            dwell: 0.0,
            first_move,
            deep: Some(h.g),
        });
        b.push(MoveKind::Rapid, at(h, HOP), None);
    }
    b.finish()
}

fn stream(holes: &[Hole]) -> String {
    stream_at(holes, 1500.0)
}

fn stream_at(holes: &[Hole], rpm: f64) -> String {
    let d = Dump {
        op_name: "Deep",
        tool_number: 3,
        tool_name: "DRILL-6",
        tool_kind: "drill",
        tool_diameter: 6.0,
        rpm,
        clearance_z: HOP,
        retract_z: HOP,
        top_z: 0.0,
        stock: [-20.0, 20.0, -20.0, 20.0],
        stock_top_z: 0.0,
        stock_bottom_z: Some(-60.0),
        ..Dump::default()
    };
    cnc::serialize(&dump(&path(holes), &d))
}

/// The numbers that the dump states for the section's holes, if it states them.
fn numbers(stream: &str) -> Option<&str> {
    stream.lines().find_map(|l| l.strip_prefix("PARAM DeepPeck "))
}

/// The same stream without the numbers: the section of chains as #4095's first step posts it.
fn without_numbers(stream: &str) -> String {
    let line = format!("PARAM DeepPeck {}\n", numbers(stream).expect("the numbers"));
    stream.replacen(&line, "", 1)
}

/// The Picomax 55 file with another control stated.
pub(super) fn machine(model: &str, nc: &str) -> Value {
    let mut raw: Value = serde_json::from_str(&read("assets/machines/fehlmann-picomax55.mch")).expect("machine json");
    raw["controller"]["identity"] = json!({ "model": model, "nc_software": nc });
    let parsed = camcraft_post::machine::parse_mch(&raw.to_string()).expect("the machine file");
    camcraft_post::post::machine::mirror(&parsed)
}

/// The plain 3-axis mill file (no preset table), with a control stated or with none.
fn vmc(control: Option<(&str, &str)>) -> Value {
    let mut m: Value = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine json");
    if let Some((model, nc)) = control {
        m["controller"]["identity"] = json!({ "model": model, "nc_software": nc });
    }
    m
}

/// The programming station of the proof: iTNC 530, NC 606425-04.
fn station() -> Value {
    machine("iTNC 530", "606425-04")
}

/// The program, or the refusal: the script's thrown text, or its warnings (such a program is never released).
fn post_script(cps: &str, machine: &Value, stream: &str) -> Result<String, String> {
    let out = engine::run(cps, machine, stream).map_err(|e| e.to_string())?;
    if out.warnings.is_empty() {
        Ok(out.program)
    } else {
        Err(out.warnings.join("\n"))
    }
}

fn post(stem: &str, machine: &Value, stream: &str) -> Result<String, String> {
    post_script(&read(&format!("assets/posts/{stem}.cps")), machine, stream)
}

/// A number as both posts write a Q value: signed, at most three decimals, no trailing zero.
fn signed(v: f64) -> String {
    let mut s = format!("{v:+.3}");
    while s.ends_with('0') {
        s.pop();
    }
    s.trim_end_matches('.').to_string()
}

/// The Q words of cycle 205 for `h` on a level, in the order of the manuals.
fn want_qs(h: &Hole, level: &str) -> Vec<(u16, String)> {
    let g = h.g;
    let hop = if g.chip_break_depth > 0.0 { g.chip_break_retract } else { 0.2 };
    let mut q = vec![
        (200, 0.0),
        (201, h.bottom - h.r),
        (206, h.f),
        (202, h.p0),
        (203, h.r),
        (204, 0.0),
        (212, g.decrement),
        (205, g.min_peck),
        (258, g.advance_stop),
        (259, g.advance_stop),
        (257, g.chip_break_depth),
        (256, hop),
        (211, 0.0),
    ];
    if level != "q257" {
        q.push((379, g.start_depth));
        q.push((253, if g.start_depth > 0.0 { g.preposition_feed.unwrap_or(h.f) } else { h.f }));
    }
    if level == "q208" || level == "q373" {
        q.push((208, 99999.999));
        q.push((395, 0.0));
    }
    if level == "q373" {
        q.push((373, 0.0));
    }
    q.into_iter().map(|(n, v)| (n, signed(v))).collect()
}

/// The Q words of the program's first cycle 205 (Klartext) or G205 (DIN/ISO) definition.
fn q205(program: &str) -> Vec<(u16, String)> {
    let from = program.find("CYCL DEF 205").or_else(|| program.find("G205")).unwrap_or_else(|| panic!("no cycle 205 in:\n{program}"));
    let mut out = Vec::new();
    for word in program[from..].split_whitespace() {
        let word = word.trim_end_matches(['*', '~']);
        match word.strip_prefix('Q').and_then(|w| w.split_once('=')) {
            Some((n, v)) => out.push((n.parse().expect("a Q number"), v.to_string())),
            None if out.is_empty() || word.is_empty() => continue,
            None => break,
        }
    }
    out
}

fn has_205(program: &str) -> bool {
    program.contains("CYCL DEF 205") || program.contains("G205")
}

/// (cycle 205 definitions, cycle calls) of a program.
fn counts(program: &str) -> (usize, usize) {
    let defs = program.matches("CYCL DEF 205 UNIVERSAL PECKING").count() + program.matches(" G205 ").count();
    let calls = program.lines().filter(|l| l.ends_with("CYCL CALL") || l.contains(" M99")).count();
    (defs, calls)
}

/// The program writes each plunging move of the hole's chain (and no cycle 205).
fn assert_chain(program: &str, h: &Hole, what: &str) {
    assert!(!has_205(program), "{what}: no cycle 205:\n{program}");
    let zs = z_words(program);
    for (kind, z, _) in chain(h) {
        assert!(kind != MoveKind::Plunge || zs.iter().any(|w| (w - z).abs() < 1e-3), "{what}: the chain depth {z} is not written:\n{program}");
    }
}

/// The program writes one cycle 205 with the level's Q words for the hole, calls it once and
/// writes no move of the chain below R.
fn assert_cycle(program: &str, h: &Hole, level: &str, what: &str) {
    assert_eq!(q205(program), want_qs(h, level), "{what}:\n{program}");
    assert_eq!(counts(program), (1, 1), "{what}: one definition, one call:\n{program}");
    let first = chain(h)[0].1;
    assert!(!z_words(program).iter().any(|w| (w - first).abs() < 1e-3), "{what}: the chain is written too:\n{program}");
}

#[test]
fn the_dump_states_the_numbers_of_a_section_whose_holes_share_one_group() {
    let one = stream(&[hole()]);
    assert!(one.lines().any(|l| l == "PARAM DeepPeckChain true"), "{one}");
    assert_eq!(numbers(&one), Some("2 10 3 4 0 0.2 1.5 0 0 30 : 32"), "{one}");
    let deep = Hole { x: 10.0, bottom: -20.0, ..hole() };
    assert_eq!(numbers(&stream(&[hole(), deep])), Some("2 10 3 4 0 0.2 1.5 0 0 30 : 32 22"));
    let all = start(breaks(hole()));
    assert_eq!(numbers(&stream(&[all])), Some("2 10 3 4 3.2 2 1.5 12 120 30 : 32"));
    // No numbers: the holes differ in the group, the first peck, the R plane or a feed, or R is no whole micrometre.
    for other in [
        breaks(hole()),
        Hole { p0: 9.0, ..hole() },
        Hole { r: 3.0, ..hole() },
        Hole { f: 40.0, ..hole() },
    ] {
        let text = stream(&[hole(), Hole { x: 10.0, ..other }]);
        assert_eq!(numbers(&text), None, "{text}");
        assert!(text.lines().any(|l| l == "PARAM DeepPeckChain true"), "{text}");
    }
    assert_eq!(numbers(&stream(&[Hole { r: 2.0004, ..hole() }])), None);
}

#[test]
fn each_control_gets_cycle_205_with_its_own_q_list_or_the_chain() {
    for (model, nc, level, native) in CONTROLS {
        // A "q257" control has no preset table row to select, which the Picomax file asks for: the plain 3-axis file.
        let m = if level == "q257" { vmc(Some((model, nc))) } else { machine(model, nc) };
        for stem in POSTS {
            if stem == KLARTEXT && level == "q257" {
                continue; // the Klartext post serves the iTNC 530 from NC 340 422 and the TNC 640 only
            }
            for ((name, h), cycle) in cases().into_iter().zip(native) {
                let what = format!("{stem} on {model} {nc}, {name}");
                let program = post(stem, &m, &stream(&[h])).unwrap_or_else(|e| panic!("{what}: {e}"));
                if cycle {
                    assert_cycle(&program, &h, level, &what);
                } else {
                    assert_chain(&program, &h, &what);
                }
            }
        }
    }
}

/// The DIN/ISO post with no stated control knows no Q list: the chain.
#[test]
fn a_machine_with_no_stated_control_keeps_the_chain() {
    let program = post(ISO, &vmc(None), &stream(&[hole()])).expect("posts");
    assert_chain(&program, &hole(), "no control");
}

/// The four station cases on the station's control: the cycle, and the chain of the same stream.
#[test]
fn the_station_cases_post_cycle_205_and_the_chain_goldens() {
    for (name, h) in cases() {
        let text = stream(&[h]);
        for stem in POSTS {
            let what = format!("{stem} {name}");
            let cycle = post(stem, &station(), &text).unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_cycle(&cycle, &h, "q208", &what);
            assert!(cycle.contains("Q208=+99999.999"), "{what}: the retract is a rapid, never Q208=0:\n{cycle}");
            recorded::compare(&format!("{stem}.cps"), &format!("deep_205_{name}"), "nc", &cycle);
            let plain = post(stem, &station(), &without_numbers(&text)).unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_chain(&plain, &h, &what);
            recorded::compare(&format!("{stem}.cps"), &format!("deep_chain_{name}"), "nc", &plain);
        }
    }
}

/// The Picomax 55 (iTNC 530, NC 340490-03): a deepened start with Q379 and Q253, no Q208.
#[test]
fn the_picomax_posts_a_deepened_start_as_cycle_205_golden() {
    let h = start(hole());
    for stem in POSTS {
        let program = post(stem, &machine("iTNC 530", "340490-03"), &stream(&[h])).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_cycle(&program, &h, "q379", stem);
        assert!(program.contains("Q379=+12") && program.contains("Q253=+120") && !program.contains("Q208"), "{stem}:\n{program}");
        recorded::compare(&format!("{stem}.cps"), "deep_205_picomax_start", "nc", &program);
    }
}

/// One definition serves each hole with the same values; another depth is another definition.
#[test]
fn holes_of_one_section_share_a_definition_only_when_their_values_are_the_same() {
    let second = Hole { x: 10.0, ..hole() };
    let shallow = Hole { x: 10.0, bottom: -20.0, ..hole() };
    for stem in POSTS {
        let same = post(stem, &station(), &stream(&[hole(), second])).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_eq!(counts(&same), (1, 2), "{stem}:\n{same}");
        let two = post(stem, &station(), &stream(&[hole(), shallow])).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_eq!(counts(&two), (2, 2), "{stem}:\n{two}");
        assert!(two.contains("Q201=-32") && two.contains("Q201=-22"), "{stem}:\n{two}");
    }
}
