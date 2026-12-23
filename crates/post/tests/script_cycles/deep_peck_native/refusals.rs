//! #4095: the check that guards cycle 205. A cycle that would move in another way than the chain
//! that was simulated is a refusal by name, never a program: a chain move that is not the cycle's
//! next move, numbers of the section that are not the chain's, and a Q value that the post would
//! write wrongly (the post script is changed here to write it). A hole that the cycle does not
//! surely make as the chain is no refusal: it posts as the chain.
//!
//! Provenance: our own mutations of our own stream and of the Q values of our own post script.

use super::*;

const NOT_THE_MOTION: &str = "the hole chain is not the motion of cycle 205";
const NOT_FOLLOWED: &str = "Q200, Q204, Q211, Q395 or Q373 is not zero, or Q258 is not Q259";
const LEAVES: &str = "the hole chain leaves the hole before cycle 205 ends";
const NO_RETRACT: &str = "the hole chain does not retract to R after the last plunging depth of cycle 205";
const ENDS: &str = "the hole chain ends before it retracts to R after cycle 205";

/// The refusal text as the post says it: the Klartext post names the cycle, the DIN/ISO post the G code.
fn named(stem: &str, why: &str) -> String {
    format!("{}: {why}", if stem == KLARTEXT { "cycle 205" } else { "G205" })
}

/// The post must refuse with `why`; the answer is the whole refusal.
fn assert_refused(stem: &str, cps: &str, machine: &Value, stream: &str, why: &str, what: &str) {
    match post_script(cps, machine, stream) {
        Ok(program) => panic!("{stem}, {what}: not refused:\n{program}"),
        Err(said) => assert!(said.contains(&named(stem, why)), "{stem}, {what}: refused with other words: {said}"),
    }
}

fn script(stem: &str) -> String {
    read(&format!("assets/posts/{stem}.cps"))
}

/// The post script, changed to write the value `v` for the Q word `n` of each cycle 205.
fn writes_wrong(stem: &str, n: u16, v: &str) -> String {
    format!(
        "{}\nvar c205QAsMade = _c205Q;\n_c205Q = function (level, itnc, g, r, depth) {{\n  var q = c205QAsMade(level, itnc, g, r, depth);\n  \
         if (q !== null) q.forEach(function (w) {{ if (w[0] === {n}) w[1] = {v}; }});\n  return q;\n}};\n",
        script(stem)
    )
}

#[test]
fn a_chain_move_that_is_not_the_next_move_of_the_cycle_is_refused_by_name() {
    let text = stream(&[hole()]);
    let down = "Z -8000 F 30000\nRapid X 0 Y 0 Z 2000\n";
    let last = "Z -30000 F 30000\nRapid X 0 Y 0 Z 5000\n";
    let edits = [
        ("the first plunging depth is 0.01 deeper", "Plunge X 0 Y 0 Z -8000 F 30000\n", "Plunge X 0 Y 0 Z -8010 F 30000\n", NOT_THE_MOTION),
        ("a plunging depth has another feed", "Plunge X 0 Y 0 Z -15000 F 30000\n", "Plunge X 0 Y 0 Z -15000 F 31000\n", NOT_THE_MOTION),
        ("the retract to R is a feed", down, "Z -8000 F 30000\nFeed X 0 Y 0 Z 2000 F 30000\n", NOT_THE_MOTION),
        ("the retract to R is missing", down, "Z -8000 F 30000\n", NOT_THE_MOTION),
        ("the advance stop is 0.1 higher", "Rapid X 0 Y 0 Z -6500\n", "Rapid X 0 Y 0 Z -6400\n", NOT_THE_MOTION),
        ("a plunging move leaves the axis", "Plunge X 0 Y 0 Z -19000 F 30000\n", "Plunge X 1000 Y 0 Z -19000 F 30000\n", LEAVES),
        ("the tool moves sideways on the bottom", last, "Z -30000 F 30000\nFeed X 1000 Y 0 Z -30000 F 30000\nRapid X 1000 Y 0 Z 5000\n", NO_RETRACT),
        ("the section ends on the bottom", last, "Z -30000 F 30000\n", ENDS),
        ("the last rapid stops below R and the tool then moves sideways", last, "Z -30000 F 30000\nRapid X 0 Y 0 Z -10000\nRapid X 1000 Y 0 Z 5000\n", NO_RETRACT),
    ];
    for (what, find, with, why) in edits {
        let wrong = text.replacen(find, with, 1);
        assert_ne!(wrong, text, "{what}: the stream has no such lines:\n{text}");
        for stem in POSTS {
            assert_refused(stem, &script(stem), &station(), &wrong, why, what);
        }
    }
}

#[test]
fn numbers_of_the_section_that_are_not_the_chain_are_refused_by_name() {
    let text = stream(&[hole()]);
    let stated = "2 10 3 4 0 0.2 1.5 0 0 30 : 32";
    assert_eq!(numbers(&text), Some(stated));
    for (what, numbers) in [
        ("the first peck", "2 9 3 4 0 0.2 1.5 0 0 30 : 32"),
        ("the decrement", "2 10 2 4 0 0.2 1.5 0 0 30 : 32"),
        ("the minimum peck", "2 10 3 5 0 0.2 1.5 0 0 30 : 32"),
        ("the chip-break depth", "2 10 3 4 3.2 0.2 1.5 0 0 30 : 32"),
        ("the advance stop", "2 10 3 4 0 0.2 1.4 0 0 30 : 32"),
        ("the deepened start", "2 10 3 4 0 0.2 1.5 1 0 30 : 32"),
        ("the feed", "2 10 3 4 0 0.2 1.5 0 0 31 : 32"),
        ("the depth", "2 10 3 4 0 0.2 1.5 0 0 30 : 33"),
    ] {
        let wrong = text.replacen(stated, numbers, 1);
        for stem in POSTS {
            assert_refused(stem, &script(stem), &station(), &wrong, NOT_THE_MOTION, what);
        }
    }
    // Numbers for another R plane than the one that the holes start on: no hole is the cycle's.
    let other = text.replacen(stated, "3 10 3 4 0 0.2 1.5 0 0 30 : 32", 1);
    for stem in POSTS {
        let program = post(stem, &station(), &other).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_chain(&program, &hole(), stem);
    }
}

#[test]
fn a_post_that_writes_a_wrong_q_value_is_refused_by_name() {
    let text = stream(&[hole()]);
    for (n, v, why) in [
        (200, "1", NOT_FOLLOWED),
        (204, "2", NOT_FOLLOWED),
        (211, "0.5", NOT_FOLLOWED),
        (258, "1.4", NOT_FOLLOWED),
        (259, "1.6", NOT_FOLLOWED),
        (395, "1", NOT_FOLLOWED),
        (208, "0", NOT_THE_MOTION),
        (208, "3000", NOT_THE_MOTION),
        (201, "-31", NOT_THE_MOTION),
        (202, "9", NOT_THE_MOTION),
        (203, "3", NOT_THE_MOTION),
        (206, "31", NOT_THE_MOTION),
        (212, "2", NOT_THE_MOTION),
        (205, "5", NOT_THE_MOTION),
        (257, "3.2", NOT_THE_MOTION),
        (379, "1", NOT_THE_MOTION),
    ] {
        for stem in POSTS {
            assert_refused(stem, &writes_wrong(stem, n, v), &station(), &text, why, &format!("Q{n}={v}"));
        }
    }
    for stem in POSTS {
        assert_refused(stem, &writes_wrong(stem, 373, "1"), &machine("TNC 640", "340595-18"), &text, NOT_FOLLOWED, "Q373=1");
        // The same change with no effect on a value keeps the cycle: the check is on the values, not on the script.
        let program = post_script(&writes_wrong(stem, 208, "99999.999"), &station(), &text).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_cycle(&program, &hole(), "q208", stem);
    }
}

/// A hole that the cycle does not surely make as the chain is the chain, with no refusal.
#[test]
fn a_hole_that_the_cycle_does_not_surely_make_stays_the_chain() {
    let chips = |c: f64, h: f64, base: Hole| Hole { g: DeepPeck { chip_break_depth: c, chip_break_retract: h, ..base.g }, ..base };
    let even = Hole { r: 2.0, bottom: -18.0, p0: 10.0, g: DeepPeck { decrement: 0.0, min_peck: 0.0, advance_stop: 0.7, ..hole().g }, f: 6.0, x: 0.0 };
    let stays: [(&str, Hole); 6] = [
        ("a chip break on the bottom", chips(3.0, 2.0, hole())),
        ("a chip break on a plunging depth", chips(2.5, 1.3, even)),
        ("a chip break 0.001 above a plunging depth", chips(3.333, 1.3, even)),
        ("a last plunging depth of 0.005", Hole { bottom: -27.005, ..hole() }),
        ("a first peck that is no whole micrometre", Hole { p0: 10.0004, ..hole() }),
        ("an advance stop that is no whole micrometre", Hole { g: DeepPeck { advance_stop: 1.5004, ..hole().g }, ..hole() }),
    ];
    for (what, h) in stays {
        for stem in POSTS {
            let program = post(stem, &station(), &stream(&[h])).unwrap_or_else(|e| panic!("{stem}, {what}: {e}"));
            assert_chain(&program, &h, &format!("{stem}, {what}"));
        }
    }
    // The edges of the rule, as the station ran them: a chip break 0.01 above a plunging depth, and a
    // plunging depth 0.01 above the place of the next chip break, are the cycle.
    for (what, h) in [("0.01 above", chips(3.33, 1.3, even)), ("0.01 below", chips(3.33, 1.3, Hole { p0: 9.98, bottom: -17.96, ..even }))] {
        for stem in POSTS {
            let program = post(stem, &station(), &stream(&[h])).unwrap_or_else(|e| panic!("{stem}, {what}: {e}"));
            assert_cycle(&program, &h, "q208", &format!("{stem}, {what}"));
        }
    }
    // One section, two holes: the first is the cycle, the second (a last plunging depth of 0.005) the chain.
    let short = Hole { x: 10.0, bottom: -27.005, ..hole() };
    for stem in POSTS {
        let program = post(stem, &station(), &stream(&[hole(), short])).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_eq!(counts(&program), (1, 1), "{stem}:\n{program}");
        assert!(z_words(&program).iter().any(|z| (z + 27.005).abs() < 1e-6), "{stem}: the second hole is its chain:\n{program}");
    }
}

/// The numbers of one section do not reach the next: a second operation whose holes share no one
/// group (it states no numbers) posts its chains, also for a hole that is the first section's own.
#[test]
fn the_numbers_of_a_section_end_with_the_section() {
    let first = stream(&[hole()]);
    let second = stream(&[hole(), Hole { x: 10.0, ..breaks(hole()) }]);
    assert_eq!(numbers(&second), None, "{second}");
    let both = format!("{first}{}", second.split_once('\n').expect("the header line").1);
    for stem in POSTS {
        let program = post(stem, &station(), &both).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_eq!(counts(&program), (1, 1), "{stem}: one cycle, for the first section only:\n{program}");
        let first_depths = z_words(&program).iter().filter(|z| (**z + 8.0).abs() < 1e-6).count();
        assert_eq!(first_depths, 2, "{stem}: each hole of the second section writes the first plunging depth of its chain:\n{program}");
    }
}

#[test]
fn a_cycle_that_the_machine_cannot_run_is_refused_by_name() {
    let text = stream(&[hole()]);
    let mut slow = station();
    slow["feedRateMax"] = json!(25.0);
    let said = post(KLARTEXT, &slow, &text).expect_err("the feed is over the machine maximum");
    assert!(said.contains("cycle feed must be positive and within the machine maximum"), "{said}");
    let said = post(ISO, &slow, &text).expect_err("the feed is over the machine maximum");
    assert!(said.contains("G205: cutting feed over machine maximum"), "{said}");
    let said = post(ISO, &station(), &stream_at(&[hole()], 0.0)).expect_err("no spindle start");
    assert!(said.contains("drilling cycle G205 with the spindle stopped"), "{said}");
}

/// Both posts write mm programs only: an inch document is refused before any cycle is written.
#[test]
fn an_inch_document_is_refused_by_name() {
    for stem in POSTS {
        let said = engine::run_with(&script(stem), &station(), &stream(&[hole()]), &json!({ "Units": "inch" }))
            .map(|out| out.program)
            .expect_err("no inch program");
        assert!(said.to_string().contains("the document's unit is inch"), "{stem}: {said}");
    }
}

/// After the retract the cycle is over: a feed back down the same axis from R is not part of it. The post writes it
/// and never takes it as a move of the cycle.
#[test]
fn a_feed_back_down_the_axis_after_the_retract_is_not_taken_by_the_cycle() {
    let text = stream(&[hole()]);
    let last = "Z -30000 F 30000\nRapid X 0 Y 0 Z 5000\n";
    let wrong = text.replacen(last, "Z -30000 F 30000\nRapid X 0 Y 0 Z 2000\nFeed X 0 Y 0 Z 1000 F 30000\nRapid X 0 Y 0 Z 5000\n", 1);
    assert_ne!(wrong, text, "the stream has no such lines:\n{text}");
    for stem in POSTS {
        let program = post(stem, &station(), &wrong).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert!(z_words(&program).iter().any(|z| (z - 1.0).abs() < 1e-6), "{stem}: the feed is swallowed:\n{program}");
    }
}

const OWED: &str = "comes before the hole chain of cycle 205 ends";

/// Two half circles in the middle of the chain end where they start, so the rest of the chain still fits
/// the cycle. They must not post after the cycle, at another height. The same for each other record that
/// does not go through the comparison of the straight moves.
#[test]
fn a_record_that_is_no_straight_move_is_refused_while_the_cycle_owes_moves() {
    let text = stream(&[hole()]);
    let at = "Plunge X 0 Y 0 Z -8000 F 30000\n";
    let arcs = "Arc CCW X 2000 Y 0 Z -8000 F 30000 I 1000 J 0\nArc CCW X 0 Y 0 Z -8000 F 30000 I 1000 J 0\n";
    let short = "Arc CCW X 0 Y 0 Z -8000 F 30000 I 0 J 0\n";
    for (what, record) in [("two arcs", arcs), ("an arc with no travel", short), ("a coolant change", "PARAM Coolant off\n")] {
        let wrong = text.replacen(at, &format!("{at}{record}"), 1);
        assert_ne!(wrong, text, "{text}");
        for stem in POSTS {
            match post(stem, &station(), &wrong) {
                Ok(program) => panic!("{stem}, {what}: posts\n{program}"),
                Err(said) => assert!(said.contains(OWED), "{stem}, {what}: {said}"),
            }
        }
    }
}

/// The comparison reads the words as they are written: a formatter that writes another depth is refused.
#[test]
fn a_q_word_that_is_formatted_wrongly_is_refused_by_name() {
    for stem in POSTS {
        let cps = format!("{}\nvar qwordAsMade = qword;\nqword = function (n, v) {{ return n === 201 ? \"Q201=-33\" : qwordAsMade(n, v); }};\n", script(stem));
        assert_refused(stem, &cps, &station(), &stream(&[hole()]), NOT_THE_MOTION, "Q201 written as -33");
    }
}

/// The DIN/ISO post writes F in whole mm/min and Z at three decimals; the cycle gets the same resolution.
/// An origin off that grid gives a surface that the chain does not start on: the hole stays the chain.
#[test]
fn the_din_iso_cycle_has_the_resolution_of_the_written_chain() {
    let program = post(ISO, &station(), &stream(&[Hole { f: 30.4, ..hole() }])).expect("posts");
    assert_cycle(&program, &hole(), "q208", "feed 30.4");
    let text = stream(&[hole()]);
    let line = text.lines().find(|l| l.starts_with("PARAM OriginZ")).expect("the origin");
    let moved = text.replacen(line, "PARAM OriginZ 0.0004", 1);
    let program = post(ISO, &station(), &moved).expect("posts");
    assert_chain(&program, &hole(), "origin 0.0004");
}
