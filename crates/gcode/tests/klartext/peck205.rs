//! Cycle 205 UNIVERSAL PECKING with a decrement, chip breaking and a deepened start (#4095): the reader makes the motion of the control, which is the explicit chain that the Klartext post writes for the same hole.
//! Provenance: HEIDENHAIN iTNC 530 Cycle Programming 670388-24 pp. 89-92 (behaviour only) and CamCraft's own station records (docs/decisions/4095-native-205.md); the goldens are CamCraft's own Klartext post output.

use camcraft_cl::cl::{CycleKind, MoveKind};
use camcraft_gcode::{GcodeError, ParsedProgram};

use super::{moves, near, ok, pgm, refusal};

const GOLDEN_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../post/tests/recorded/golden/heidenhain-klartext");

/// The moves of the one hole of a program, from its first feed to its last: (rapid, Z, feed).
fn hole(p: &ParsedProgram) -> Vec<(bool, f64, Option<f64>)> {
    let all = moves(p);
    let cuts: Vec<usize> = all.iter().enumerate().filter(|(_, m)| m.kind != MoveKind::Rapid).map(|(i, _)| i).collect();
    let (first, last) = (*cuts.first().expect("a feed"), *cuts.last().expect("a feed"));
    all[first..=last].iter().map(|m| (m.kind == MoveKind::Rapid, m.to.z, m.feed)).collect()
}

fn same(a: &[(bool, f64, Option<f64>)], b: &[(bool, f64, Option<f64>)]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.0 == y.0 && near(x.1, y.1) && match (x.2, y.2) {
                (Some(f), Some(g)) => near(f, g),
                (None, None) => true,
                _ => false,
            }
        })
}

fn golden(name: &str) -> ParsedProgram {
    let path = format!("{GOLDEN_DIR}/{name}.nc");
    ok(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
}

const DEF: &str = "CYCL DEF 205 UNIVERSAL PECKING Q200=0 Q201=-32 Q206=30 Q202=10 Q203=+2 Q204=0 Q212=3 Q205=4 Q258=1.5 Q259=1.5 Q257=3.2 Q256=2 Q211=0 Q379=12 Q253=120 Q208=99999.999 Q395=0";

#[test]
fn klartext_cycle_205_makes_the_pecks_the_chip_breaks_and_the_deepened_start_of_the_control() {
    let p = ok(&pgm(&["L X+0 Y+0 Z+2 R0 FMAX", DEF, "CYCL CALL M3"]));
    let (f, r) = (false, true);
    // Start at -10 (Q253). Plunging depths 10, 7, then the rest: -20, -27, -30. Chip breaks every 3.2 from the
    // start of each plunging depth, back 2. After a plunging depth: to the surface, then 1.5 above the depth.
    let want: Vec<(bool, f64)> = vec![
        (f, -10.0), (f, -13.2), (r, -11.2), (f, -16.4), (r, -14.4), (f, -19.6), (r, -17.6), (f, -20.0), (r, 2.0), (r, -18.5),
        (f, -23.2), (r, -21.2), (f, -26.4), (r, -24.4), (f, -27.0), (r, 2.0), (r, -25.5), (f, -30.0),
    ];
    let got = hole(&p);
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(&want) {
        assert!(g.0 == w.0 && near(g.1, w.1), "{g:?} is not {w:?} in {got:?}");
    }
    assert_eq!(got[0].2, Some(120.0), "the feed to the deepened start is Q253");
    assert!(got[1..].iter().all(|m| m.0 || m.2 == Some(30.0)), "each other feed is Q206: {got:?}");
    let all = moves(&p);
    let end = all.last().expect("a move");
    assert!(end.kind == MoveKind::Rapid && near(end.to.z, 2.0), "the cycle ends on the surface level: {end:?}");
    let kinds: Vec<_> = p.sections.iter().flat_map(|s| s.toolpath.cycles.iter().map(|c| c.kind)).collect();
    assert_eq!(kinds, vec![CycleKind::Deep]);
}

/// The four station cases: the program with the cycle reads back to the same hole moves as the program with the
/// explicit chain of the same hole. The Picomax 55 list (no Q208, no Q395) reads too.
#[test]
fn klartext_cycle_205_goldens_read_back_as_the_chain_goldens_of_the_same_holes() {
    for case in ["plain", "breaks", "start", "start_breaks"] {
        let (cycle, chain) = (golden(&format!("deep_205_{case}")), golden(&format!("deep_chain_{case}")));
        let (a, b) = (hole(&cycle), hole(&chain));
        assert!(same(&a, &b), "{case}:\ncycle {a:?}\nchain {b:?}");
        assert!(a.len() >= 7, "{case}: {a:?}");
    }
    let picomax = hole(&golden("deep_205_picomax_start"));
    assert_eq!(picomax[0].2, Some(120.0), "{picomax:?}");
}

#[test]
fn klartext_cycle_205_without_its_options_goes_back_to_the_advance_stop() {
    let p = ok(&pgm(&[
        "L X+0 Y+0 Z+0 R0 FMAX",
        "CYCL DEF 205 UNIVERSAL PECKING Q200=0 Q201=-9 Q206=80 Q202=3 Q203=+0 Q204=5 Q212=0 Q205=0 Q258=0.5 Q259=0.5 Q257=0 Q256=0.2 Q211=0 Q379=0 Q253=750 Q208=99999.999 Q395=0 Q373=0",
        "CYCL CALL M3",
    ]));
    let got: Vec<(bool, f64)> = hole(&p).iter().map(|m| (m.0, m.1)).collect();
    let want = [(false, -3.0), (true, 0.0), (true, -2.5), (false, -6.0), (true, 0.0), (true, -5.5), (false, -9.0)];
    assert_eq!(got.len(), want.len(), "{got:?}");
    assert!(got.iter().zip(&want).all(|(g, w)| g.0 == w.0 && near(g.1, w.1)), "{got:?}");
    let end = *moves(&p).last().expect("a move");
    assert!(near(end.to.z, 5.0), "the cycle ends on the 2nd set-up clearance: {end:?}");
}

#[test]
fn klartext_cycle_205_values_that_are_not_read_are_refused_by_name() {
    let head = "CYCL DEF 205 X Q200=0 Q201=-20 Q206=30 Q203=0 Q204=0 Q211=0";
    let cases: [(&str, &str); 8] = [
        ("Q202=10 Q258=1 Q259=1 Q257=5 Q256=1", "CYCL DEF 205 Q257"),      // a chip break on the plunging depth -10
        ("Q202=10 Q258=1 Q259=1 Q257=3 Q256=3", "CYCL DEF 205 Q256"),      // the retract is not less than the depth
        ("Q202=10 Q258=1 Q259=1 Q212=3 Q205=0", "CYCL DEF 205 Q205"),      // a decrement with no minimum
        ("Q202=1 Q258=1.5 Q259=1.5", "CYCL DEF 205 Q258"),                 // the advance stop is above the plunging depth
        ("Q202=10 Q258=1 Q259=1 Q373=1", "CYCL DEF 205 Q373"),             // a feed for the move back into the hole
        ("Q202=10 Q258=1 Q259=2 Q379=3 Q253=100", "CYCL DEF 205 Q379"),    // Q258 is not Q259: read as before
        ("Q202=10 Q258=1 Q259=2 Q212=1", "CYCL DEF 205 Q212"),
        ("Q202=10 Q258=1 Q259=1 Q395=1", "CYCL DEF 205 Q395"),               // the depth to the full diameter: the control drills deeper
    ];
    for (tail, code) in cases {
        let e = refusal(&pgm(&["L X+0 Y+0 Z+10 R0 FMAX", &format!("{head} {tail}")]));
        match &e {
            GcodeError::UnsupportedCode { code: c, .. } => assert_eq!(c, code, "{tail}"),
            other => panic!("{tail}: expected an unsupported-code refusal, got {other}"),
        }
        assert_eq!(e.line(), 3, "{tail}");
    }
    let low = refusal(&pgm(&["L X+0 Y+0 Z+10 R0 FMAX", &format!("{head} Q202=10 Q258=1 Q259=1 Q379=20 Q253=100")]));
    assert!(low.to_string().contains("deepened start Q379 is not above the hole bottom"), "{low}");
}

/// A set-up clearance Q200 above 0 is not this form: the plunging depths would count from Q203, and the retract goes
/// to the surface. The definition is read as before, so its decrement is refused.
#[test]
fn klartext_cycle_205_with_a_set_up_clearance_is_not_read_as_the_peck_form() {
    let e = refusal(&pgm(&[
        "L X+0 Y+0 Z+10 R0 FMAX",
        "CYCL DEF 205 X Q200=2 Q201=-20 Q206=30 Q203=0 Q204=0 Q211=0 Q202=10 Q258=1 Q259=1 Q212=3 Q205=1",
    ]));
    match &e {
        GcodeError::UnsupportedCode { code, .. } => assert_eq!(code, "CYCL DEF 205 Q212"),
        other => panic!("expected an unsupported-code refusal, got {other}"),
    }
}
