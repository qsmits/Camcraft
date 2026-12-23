//! #8461: the small grips of a self-centering vise - a step in the jaw, and a
//! dovetail with a lip - on a stock that the setup takes over.
//! Provenance: our own fixtures over the general practice of 5-axis clamping: a
//! foot of about 3 mm, with flanks of 60 degrees.

use super::*;

use camcraft_app::commands::SetSetupStockSource;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::vise::ViseStyle;

/// Half the foot at its underside, its height, and half the neck over it.
const FOOT: f64 = 25.0;
const HIGH: f64 = 3.0;
const NECK: f64 = FOOT - HIGH * 0.577_350_269;

/// The 125 vise with jaws `jaw` high, a lip or a grip step.
fn vise125(jaw: f64, lip: (f64, f64), grip: (f64, f64)) -> ViseParams {
    let mut p = vise::size("125 mm self-centering").expect("size").half_open();
    p.jaw_height = jaw;
    if let ViseStyle::SelfCentering(sc) = &mut p.style {
        (sc.lip_height, sc.lip_depth) = lip;
        (sc.grip_depth, sc.grip_width) = grip;
    }
    p
}

/// A block 100 x 60 x 30 with a dovetail foot on its underside: `flank` slopes in, or
/// the foot is straight as the simulation leaves it after a dovetail cutter.
fn footed(flank: bool) -> Mesh {
    let neck = if flank { NECK } else { FOOT };
    let ring = [(-FOOT, 0.0), (FOOT, 0.0), (neck, HIGH), (30.0, HIGH), (30.0, 30.0), (-30.0, 30.0), (-30.0, HIGH), (-neck, HIGH)];
    let p = |x: f64, i: usize| Point3::new(x, ring[i % 8].0, ring[i % 8].1);
    let mut t: Vec<Triangle> = Vec::new();
    for i in 0..8 {
        t.push(Triangle::new(p(-50.0, i), p(-50.0, i + 1), p(50.0, i + 1)));
        t.push(Triangle::new(p(-50.0, i), p(50.0, i + 1), p(50.0, i)));
    }
    for (a, b, c) in [(0, 1, 2), (0, 2, 7), (2, 3, 4), (2, 4, 5), (2, 5, 7), (7, 5, 6)] {
        t.push(Triangle::new(p(50.0, a), p(50.0, b), p(50.0, c)));
        t.push(Triangle::new(p(-50.0, a), p(-50.0, c), p(-50.0, b)));
    }
    Mesh::from_facets(t)
}

/// Setup1 faces the block (`cut`) or leaves it; Setup2 takes it over as it stands.
fn block(flank: Option<bool>, cut: bool) -> (World, History) {
    let (mesh, shape) = match flank {
        Some(f) => (footed(f), StockShape::FromModel { source: "part".into() }),
        None => (cube(Point3::new(-50.0, -30.0, 0.0), Point3::new(50.0, 30.0, 25.0)), StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }),
    };
    let (world, mut h) = bare(Some(mesh), None, shape);
    activate(&world, &mut h, "Setup1");
    if cut {
        op(&world, &mut h, "Top", SrcRef::Stock, face(29.0));
    }
    activate(&world, &mut h, "Setup2");
    if setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("takes it over"));
    }
    op(&world, &mut h, "Next", SrcRef::Stock, face(28.0));
    (world, h)
}

#[test]
fn probe_small_grips() {
    let say = |what: String, world: &World| {
        let found: Vec<_> = seat_check::findings(world).into_iter().map(|f| (f.level, f.what)).collect();
        println!("PROBE {what}: posts {} | {found:?} | gate {:?}", posting::post_setup_unwritten(world).is_ok(), posting::verification_gate(world));
    };
    for grip in [3.0, 1.5, 1.0, 0.8] {
        for cut in [false, true] {
            let (world, mut h) = block(None, cut);
            let cmd = InsertVise::new(&world, &vise125(20.0, (0.0, 0.0), (grip, 2.0)), Some("Setup2"), VisePlacement::FitStock);
            match cmd {
                Ok(cmd) => {
                    h.execute(&world, cmd);
                    say(format!("grip {grip} cut {cut}"), &world);
                }
                Err(e) => println!("PROBE grip {grip} cut {cut}: no fit {e}"),
            }
        }
    }
    for flank in [false, true] {
        for cut in [false, true] {
            for (jaw, lip) in [(3.0, (0.0, 0.0)), (2.0, (1.0, 3.0)), (1.0, (2.0, 3.0)), (0.5, (2.5, 3.0)), (20.0, (3.0, 3.0))] {
                for open in [None, Some(2.0 * FOOT), Some(2.0 * NECK)] {
                    let (world, mut h) = block(Some(flank), cut);
                    let p = vise125(jaw, lip, (0.0, 0.0));
                    let (p, to) = match open {
                        None => (p, VisePlacement::FitStock),
                        Some(o) => (p.with_opening(o), VisePlacement::At(at(0.0, 0.0, 0.0))),
                    };
                    let what = format!("flank {flank} cut {cut} jaw {jaw} lip {lip:?} open {open:?}");
                    match InsertVise::new(&world, &p, Some("Setup2"), to) {
                        Ok(cmd) => {
                            let o = cmd.params().map(|p| p.opening);
                            h.execute(&world, cmd);
                            say(format!("{what} -> {o:?}"), &world);
                        }
                        Err(e) => println!("PROBE {what}: no fit {e}"),
                    }
                }
            }
        }
    }
}
