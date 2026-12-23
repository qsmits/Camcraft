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

/// A control with no cycle 205 (TNC 410, TNC 426 before 280 474), or whose Q list is not known (TNC7
/// 81762x-16), gets each hole as plain moves, or no program at all: never a cycle 205. The DIN/ISO post
/// serves the first two; the Klartext post refuses each of them by name, and so does the DIN/ISO post on
/// the TNC7 81762x-16, which has no DIN/ISO programs.
#[test]
fn a_control_with_no_cycle_205_keeps_the_chain_or_refuses_the_program_by_name() {
    let served = |stem: &str, model: &str| stem == ISO && model != "TNC7";
    for (model, nc) in [("TNC 426", "280472-01"), ("TNC 410", "286060-01"), ("TNC7", "817620-16")] {
        for (name, h) in cases() {
            for stem in POSTS {
                let what = format!("{stem} on {model} {nc}, {name}");
                match post(stem, &vmc(Some((model, nc))), &no_preset(&stream(&[h]))) {
                    Ok(program) => {
                        assert!(served(stem, model), "{what}: posts");
                        assert_chain(&program, &h, &what);
                    }
                    Err(said) => assert!(!served(stem, model) && said.contains(model), "{what}: {said}"),
                }
            }
        }
    }
}

/// The Picomax 55 file with a TNC 620 and its installed options stated (`None`: the file does not say).
fn tnc620(options: Option<&[&str]>) -> Value {
    let mut raw: Value = serde_json::from_str(&read("assets/machines/fehlmann-picomax55.mch")).expect("machine json");
    raw["controller"]["identity"] = json!({ "model": "TNC 620", "nc_software": "817601-18" });
    if let Some(list) = options {
        raw["controller"]["identity"]["installed_options"] = json!(list);
    }
    let parsed = camcraft_post::machine::parse_mch(&raw.to_string()).expect("the machine file");
    camcraft_post::post::machine::mirror(&parsed)
}

/// Cycle 205 is software option 19 on a TNC 620 (1303427-23 p. 88): without the option stated as installed, the chain.
#[test]
fn a_tnc_620_gets_cycle_205_only_with_option_19_stated() {
    for options in [None, Some(&[][..]), Some(&["8", "9"][..])] {
        let program = post(ISO, &tnc620(options), &stream(&[hole()])).unwrap_or_else(|e| panic!("{options:?}: {e}"));
        assert_chain(&program, &hole(), &format!("{options:?}"));
    }
    let program = post(ISO, &tnc620(Some(&["19"])), &stream(&[hole()])).expect("posts");
    assert_cycle(&program, &hole(), "q373", "option 19");
}
