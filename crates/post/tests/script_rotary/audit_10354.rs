//! Scratch harness of an audit. It runs the cases and prints the answers.
//! It judges nothing: the judge is a program outside the product.
//! Provenance: our own test code.

use super::tilt_chain_joints::{POSTS, read};
use camcraft_post::cl::{Move, MoveKind, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{Machine, MachineCheck, RotarySignConvention, parse_mch};
use camcraft_post::post::{engine, machine::mirror};
use serde_json::{Value, json};

fn nums(v: &Value) -> Vec<f64> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}

fn machine(base: &str, c: &Value, plus: bool) -> Machine {
    let mut m = parse_mch(base).expect("machine");
    for (k, name) in ["A", "B"].into_iter().enumerate() {
        let s = &c["m"][name];
        if s.is_null() {
            m.axes.retain(|x| !(x.rotary && x.name == name));
            continue;
        }
        let r = m.axes.iter_mut().find(|x| x.rotary && x.name == name).expect("rotary");
        let mut d = nums(&s["dir"]);
        if plus && d.len() == 3 && d[k] < 0.0 {
            d[k] = -d[k];
        }
        r.axis = (d.len() == 3).then(|| [d[0], d[1], d[2]]);
        let t = nums(&s["travel"]);
        r.travel = (t.len() == 2).then(|| (t[0], t[1]));
        r.turns_part = s["turns_part"].as_bool();
        r.parent = s["parent"].as_str().map(str::to_owned);
        r.sign_convention = s["rh"].as_bool().filter(|v| *v).map(|_| RotarySignConvention::TableRh);
        r.rollover = s["roll"].as_bool();
        let p = nums(&s["pivot"]);
        r.pivot = Some([p[0], p[1], p[2]]);
    }
    m
}

fn axis(a: f64, b: f64) -> [f64; 3] {
    let (sa, ca) = a.to_radians().sin_cos();
    let (sb, cb) = b.to_radians().sin_cos();
    [sb * ca, -sa, cb * ca]
}

fn check(m: &Machine, c: &Value) -> Vec<String> {
    let mut out = MachineCheck::default();
    for s in c["secs"].as_array().expect("secs") {
        let mut at = Point3 { x: 0.0, y: 0.0, z: 0.0 };
        let mut mv = Vec::new();
        for q in s["mv"].as_array().expect("mv") {
            let p = nums(&q["p"]);
            let to = Point3 { x: p[0] / 1000.0, y: p[1] / 1000.0, z: p[2] / 1000.0 };
            let rapid = q["t"] == "Rapid";
            let mut one = Move::new(if rapid { MoveKind::Rapid } else { MoveKind::Feed }, at, to, (!rapid).then_some(300.0));
            let l = nums(&q["L"]);
            if l.len() == 2 {
                one = one.with_axis(axis(l[0] / 1000.0, l[1] / 1000.0));
            }
            mv.push(one);
            at = to;
        }
        out.check_path(m, None, &Toolpath::new(mv), [0.0; 3], [false; 3], false);
    }
    out.problems
}

#[test]
fn audit_10354_prints_the_answers() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("audit_10354_cases.json")).expect("cases");
    let base = read("assets/machines/tilthead.mch");
    let scripts: Vec<String> = POSTS.iter().map(|p| read(p)).collect();
    let n = std::thread::available_parallelism().map_or(4, |v| v.get()).min(8);
    let text: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..n)
            .map(|k| {
                let (cases, base, scripts) = (&cases, &base, &scripts);
                sc.spawn(move || {
                    let mut t = String::new();
                    for c in cases.iter().skip(k).step_by(n) {
                        for plus in [false, true] {
                            let m = machine(base, c, plus);
                            let problems = check(&m, c);
                            let outs: Vec<Value> = scripts
                                .iter()
                                .map(|s| match engine::run_with(s, &mirror(&m), c["stream"].as_str().expect("stream"), &json!({ "rotaryBrake": true })) {
                                    Ok(o) => json!({ "w": o.warnings, "p": o.program }),
                                    Err(e) => json!({ "e": format!("{e:?}") }),
                                })
                                .collect();
                            t.push_str(&format!("AU {}\n", json!({ "id": c["id"], "plus": plus, "check": problems, "out": outs })));
                        }
                    }
                    t
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("thread")).collect()
    });
    for t in text {
        print!("{t}");
    }
}
