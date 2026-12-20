//! #4095: which hole is cycle 205 on which control. Each control that the dialect resolver gives a
//! cycle 205 level gets the Q list of that level, in the order of its manual, for a hole that its
//! cycle makes as the chain; a deepened start and chip breaking are the cycle only where
//! `crates/post/src/post/deep_chain/c205.rs` says so, and the chain everywhere else.
//!
//! Provenance: the levels are those of `docs/research/heidenhain/dialects.md` (our own table of the
//! public HEIDENHAIN manuals); the expectations here are our own.

use super::*;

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

/// The plain 3-axis mill file (no preset table), with a control stated or with none.
fn vmc(control: Option<(&str, &str)>) -> Value {
    let mut m: Value = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine json");
    if let Some((model, nc)) = control {
        m["controller"]["identity"] = json!({ "model": model, "nc_software": nc });
    }
    m
}

/// The stream without its work offset: a "q257" control has no preset table row to select, and the
/// DIN/ISO post refuses G247 there by name.
fn no_preset(stream: &str) -> String {
    let kept: Vec<&str> = stream.lines().filter(|l| !l.starts_with("PARAM WorkOffset")).collect();
    assert!(kept.len() < stream.lines().count(), "the stream states no work offset:\n{stream}");
    kept.join("\n") + "\n"
}

#[test]
fn each_control_gets_cycle_205_with_its_own_q_list_or_the_chain() {
    for (model, nc, level, native) in CONTROLS {
        // A "q257" control has no preset table: the plain 3-axis file, and a stream with no work offset.
        let m = if level == "q257" { vmc(Some((model, nc))) } else { machine(model, nc) };
        for stem in POSTS {
            if stem == KLARTEXT && level == "q257" {
                continue; // the Klartext post serves the iTNC 530 from NC 340 422 and the TNC 640 only
            }
            for ((name, h), cycle) in cases().into_iter().zip(native) {
                let what = format!("{stem} on {model} {nc}, {name}");
                let text = if level == "q257" { no_preset(&stream(&[h])) } else { stream(&[h]) };
                let program = post(stem, &m, &text).unwrap_or_else(|e| panic!("{what}: {e}"));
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
