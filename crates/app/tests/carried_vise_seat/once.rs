//! The seat check costs a read of the stock: one state of a document is judged
//! once, whoever asks.
//! Provenance: our own fixtures.

use super::*;

use std::time::Instant;

use camcraft_app::commands::MoveFixture;
use camcraft_app::seat_check::judgements;

/// The faced job in a right vise with a cut in Setup2.
fn right_job() -> (World, History, String) {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = InsertVise::new(&world, &low_vise(12.0).with_opening(53.72), Some("Setup2"), VisePlacement::At(at(0.0, 26.86, 0.0))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 15.0));
    (world, h, name)
}

#[test]
fn one_post_judges_the_document_once() {
    let (world, mut h, vise) = right_job();
    let before = judgements();
    assert!(posting::post_setup_unwritten(&world).is_ok(), "a right job posts");
    assert_eq!(judgements() - before, 1, "one post, one judgement");
    let _ = (posting::verification_gate(&world), seat_check::findings(&world), posting::post_setup_unwritten(&world));
    assert_eq!(judgements() - before, 1, "and the gate, the list and a second post read the same");
    // Each change of the document is judged again, and the old answer is not used.
    h.execute(&world, MoveFixture::new(&world, &vise, at(0.0, 26.86, -2.0)).expect("move"));
    assert!(of(&world, Level::Hold).len() == 1 && judgements() - before == 2, "the vise moved");
    assert!(h.undo(&world) && of(&world, Level::Hold).is_empty(), "and back");
    activate(&world, &mut h, "Setup1");
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 66.0, dy: 53.72, dz: 29.0 }, Location::default()).expect("stock"));
    let asked = judgements();
    let _ = seat_check::findings(&world);
    assert_eq!(judgements() - asked, 1, "the stock changed");
}

/// Time of a judgement of an uncut box and of a model of many facets, printed.
#[test]
#[ignore = "a measurement: run it in a release build with --nocapture"]
fn seat_check_timing() {
    let ball = |r: f64, n: usize| {
        let at = |i: usize, k: usize| {
            let (a, b) = (std::f64::consts::TAU * i as f64 / n as f64, std::f64::consts::PI * k as f64 / n as f64);
            Point3::new(r * a.cos() * b.sin(), r * a.sin() * b.sin(), r - r * b.cos())
        };
        let mut t = Vec::new();
        for i in 0..n {
            for k in 0..n {
                let (a, b, c, d) = (at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1));
                if k > 0 {
                    t.push(Triangle::new(a, b, c));
                }
                if k + 1 < n {
                    t.push(Triangle::new(a, c, d));
                }
            }
        }
        Mesh::from_facets(t)
    };
    for (what, shape) in [("box", StockShape::Box { dx: 220.0, dy: 125.0, dz: 40.0 }), ("bar", StockShape::Cylinder { diameter: 200.0, height: 40.0 }), ("model", StockShape::FromModel { source: "part".into() })] {
        let (world, mut h) = bare(Some(ball(60.0, 100)), None, shape);
        activate(&world, &mut h, "Setup1");
        let cmd = InsertVise::new(&world, &low_vise(20.0).with_opening(120.0), Some("Setup1"), VisePlacement::At(at(0.0, 60.0, 0.0))).expect("vise");
        let name = cmd.name().to_owned();
        for z in [0.0, -2.0, -3.0] {
            if z == 0.0 {
                let cmd = InsertVise::new(&world, &low_vise(20.0).with_opening(120.0), Some("Setup1"), VisePlacement::At(at(0.0, 60.0, 0.0))).expect("vise");
                h.execute(&world, cmd);
            } else {
                h.execute(&world, MoveFixture::new(&world, &name, at(0.0, 60.0, z)).expect("move"));
            }
            for ask in ["first", "again"] {
                let t = Instant::now();
                let n = seat_check::findings(&world).len();
                println!("TIMING {what} z {z} {ask}: {:.1} ms, {n} findings", 1e3 * t.elapsed().as_secs_f64());
            }
            let part = |name: &str, run: &dyn Fn()| {
                let t = Instant::now();
                run();
                println!("TIMING {what} z {z} part {name}: {:.1} ms", 1e3 * t.elapsed().as_secs_f64());
            };
            use camcraft_app::held_stock::{ALL, Plan, before_the_cut, signature};
            let held = before_the_cut(&world, "Setup1").expect("known").expect("stock");
            let (plan, wide) = (Plan::WORLD, (-60.0, 60.0));
            part("stock", &|| {
                let _ = before_the_cut(&world, "Setup1");
            });
            part("signature", &|| {
                let _ = signature(&world, "Setup1");
            });
            part("whole", &|| {
                let _ = held.whole();
            });
            part("faces", &|| {
                let _ = held.faces(&plan, (0.0, 20.0), wide);
            });
            part("heights", &|| {
                let _ = held.heights(&plan, (wide, wide));
            });
            part("steady", &|| {
                let _ = held.steady(0.0, &[(plan, (wide, ALL))]);
            });
            part("parts", &|| {
                let _ = model::model_entities(&world).iter().map(|(_, e)| model::entity_world_aabb(&world, e)).collect::<Vec<_>>();
            });
            part("own mesh", &|| {
                let _ = model::model_entities(&world).iter().map(|(_, e)| model::world_facets(&world, e)).collect::<Vec<_>>();
            });
            {
            }
        }
    }
}
