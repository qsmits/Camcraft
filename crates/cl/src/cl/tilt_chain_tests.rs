//! #10321: when the second joint solution of an `AOuter` tilt chain turns
//! a rotary whose axis is stated along `-X` or `-Y`, [`Chain::solve`]
//! refuses the move by name even when that rotary's pose letter is zero.

use super::tilt_chain::Chain;
use serde_json::{Value, json};

fn pair_chain(a: Value, b: Value) -> Chain {
    Chain::from_rotaries(&json!([a, b]))
}

fn rotary(name: &str, dir: [f64; 3], travel: Option<[f64; 2]>, turns_part: bool) -> Value {
    let mut v = json!({
        "name": name,
        "direction": dir,
        "turnsPart": turns_part,
    });
    if let Some([lo, hi]) = travel {
        v["travel"] = json!([lo, hi]);
    }
    v
}

#[test]
fn second_solution_turning_reversed_b_is_refused_by_name() {
    let chain = pair_chain(
        rotary("A", [1.0, 0.0, 0.0], Some([-30.0, 180.0]), true),
        rotary("B", [0.0, -1.0, 0.0], None, false),
    );
    let first = chain.solve([0.0, 0.0, 0.0], None, false).expect("upright keeps B at zero");
    let err = chain
        .solve([-60.0, 0.0, 0.0], first.held, true)
        .expect_err("second solution turns B by 180 deg along -Y");
    assert!(err.contains("turns rotary B, stated along -Y"), "{err}");
}

#[test]
fn second_solution_turning_reversed_a_is_refused_by_name() {
    let chain = pair_chain(
        rotary("A", [-1.0, 0.0, 0.0], None, true),
        rotary("B", [0.0, 1.0, 0.0], Some([-90.0, 90.0]), false),
    );
    let err = chain
        .solve([0.0, 120.0, 0.0], None, true)
        .expect_err("second solution turns A by 180 deg along -X");
    assert!(err.contains("turns rotary A, stated along -X"), "{err}");
}

#[test]
fn reversed_rotary_that_stays_at_zero_keeps_its_verdict() {
    let b_rev = pair_chain(
        rotary("A", [1.0, 0.0, 0.0], Some([-30.0, 180.0]), true),
        rotary("B", [0.0, -1.0, 0.0], None, false),
    );
    let step = b_rev.solve([0.0, 0.0, 0.0], None, false).expect("upright ok");
    let step = b_rev.solve([30.0, 0.0, 0.0], step.held, true).expect("A-only inside travel keeps B=0");
    assert_eq!(step.joints, [30.0, 0.0, 0.0]);

    let a_rev = pair_chain(
        rotary("A", [-1.0, 0.0, 0.0], None, true),
        rotary("B", [0.0, 1.0, 0.0], Some([-90.0, 90.0]), false),
    );
    let step = a_rev.solve([0.0, 0.0, 0.0], None, false).expect("upright ok");
    let step = a_rev.solve([0.0, 45.0, 0.0], step.held, true).expect("B-only inside travel keeps A=0");
    assert_eq!(step.joints, [0.0, 45.0, 0.0]);
}

#[test]
fn second_solution_that_keeps_reversed_a_at_zero_is_allowed() {
    let chain = pair_chain(
        rotary("A", [-1.0, 0.0, 0.0], Some([-90.0, 90.0]), true),
        rotary("B", [0.0, 1.0, 0.0], Some([-180.0, 180.0]), false),
    );
    let step = chain.solve([180.0, 0.0, 0.0], None, true).expect("second solution [0, 180] leaves A=0");
    assert_eq!(step.joints, [0.0, 180.0, 0.0]);
}

#[test]
fn broken_cut_turning_reversed_b_keeps_broken_result() {
    let chain = pair_chain(
        rotary("A", [1.0, 0.0, 0.0], Some([-30.0, 180.0]), true),
        rotary("B", [0.0, -1.0, 0.0], None, false),
    );
    let first = chain.solve([20.0, 0.0, 0.0], None, true).expect("first feed holds A=20 B=0");
    let step = chain
        .solve([-60.0, 0.0, 0.0], first.held, true)
        .expect("broken hard stop must not be hidden behind soft reversed refusal");
    assert!(
        step.broken.as_deref().is_some_and(|w| w.contains("tilted cut has no continuous A/B joint branch")),
        "expected broken result, got {step:?}"
    );
    let rapid = chain
        .solve([-60.0, 0.0, 0.0], first.held, false)
        .expect_err("non-cutting rapid has no broken branch and refuses reversed B");
    assert!(rapid.contains("turns rotary B, stated along -Y"), "{rapid}");
}
