//! #9231: a Circular vault with Pass start Outside, a Helix entry and a center
//! that is not on the 1e-6 mm lattice (Y 10/3). The second helix of a ring was
//! fed straight down to the steep floor of the first one and cut 2.76 mm with a
//! 2 mm stepdown. The job posted with no warning. An Arc entry did the same with
//! a tool that is not centre-cutting: a helix stands in for the arc there.
//!
//! Gate map (#9231): covers app::operation (generate), app::posting,
//! motion::machining2d (circular, descent), motion::entry (helix_closed).
//!
//! Provenance: the inputs of issue #9231, our own plate
//! (`common::solid_part`) and our own height map; no vendor material.

use super::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Mesh;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};

const TOOL: &str = "EM-1000-4FL";
const R: f64 = 5.0;
const TOP: f64 = 20.0;
/// Half the side of the plate and its stock.
const HALF: f64 = 30.0;

/// [`vault_by`] with the Helix entry and the centre-cutting tool of the issue.
fn vault(y: f64, start: &str, helix: f64, stepdown: f64) -> Result<Toolpath, String> {
    vault_by("helix", true, y, start, helix, stepdown)
}

/// The cached path of the vault of the issue about (0, `y`), after the job
/// posted, or the refusal of its generation.
fn vault_by(entry: &str, center_cutting: bool, y: f64, start: &str, helix: f64, stepdown: f64) -> Result<Toolpath, String> {
    let world = new_world();
    let mut h = History::default();
    let (o, i) = (rect(-HALF, -HALF, HALF, HALF), circle((0.0, y), 20.2, 128));
    let mut f = Vec::new();
    walls(&o, 0.0, TOP, true, &mut f);
    walls(&i, 0.0, TOP, false, &mut f);
    cap(&o, Some(&i), 0.0, false, &mut f);
    cap(&o, Some(&i), TOP, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let shape = StockShape::Box { dx: 2.0 * HALF, dy: 2.0 * HALF, dz: TOP };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, Tool { center_cutting, ..tool }).expect("tool"));
    let mut op = project::params_from_json(&serde_json::json!({ "circular": {
        "center": [0.0, y], "radius": 20.0, "vault": true, "pass_start": start,
        "stepover": 4.0, "stock_to_leave": 0.0, "clearance_z": 35.0,
        "top_z": TOP, "bottom_z": 8.0, "stepdown": stepdown,
        "feed": 800.0, "plunge_feed": 200.0, "climb": true,
        "entry": entry, "helix_radius": helix,
    } }))
    .expect("Circular parameters");
    if let OpParams::Circular { links, .. } = &mut op {
        links.approach.plunge_height = 5.0;
    }
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), op).expect("create"));
    let generate = GenerateOperation::new(&world, "C1").map_err(|e| e.to_string())?;
    h.execute(&world, generate);
    posting::post_setup_unwritten(&world).expect("the job posts");
    let e = model::find_by_name(&world, "C1").expect("op");
    Ok(model::toolpath_of(&world, &e).expect("cached path"))
}

/// The deepest bite of a feed in the plain box stock, 0.05 mm inside the tool
/// radius on a 0.25 mm grid.
fn deepest(t: &Toolpath) -> f64 {
    let (cell, r) = (0.25, R - 0.05);
    let n = (2.0 * HALF / cell) as usize;
    let mut top = vec![TOP; n * n];
    let mut worst = 0.0_f64;
    let span = |c: f64| (((c - r + HALF) / cell).floor().max(0.0) as usize)..(((c + r + HALF) / cell).ceil().max(0.0) as usize).min(n);
    for m in t.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.001) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= TOP {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - HALF, (j as f64 + 0.5) * cell - HALF);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            worst = worst.max(*h - pz);
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// The rows of the issue that post. Radius 2.5 was 2.779 mm deep.
#[test]
fn a_vault_helix_about_a_center_off_the_lattice_cuts_one_stepdown() {
    let off = 10.0 / 3.0;
    for (y, start, helix, stepdown) in
        [(off, "outside", 2.5, 2.0), (off, "outside", 3.0, 3.0), (off, "inside", 3.0, 2.0), (0.0, "outside", 3.0, 2.0)]
    {
        let label = format!("center Y {y:.3}, {start}, helix {helix}, stepdown {stepdown}");
        let t = vault(y, start, helix, stepdown).unwrap_or_else(|e| panic!("{label}: {e}"));
        let d = deepest(&t);
        assert!(d > 1.0, "{label}: the path cuts the stock");
        assert!(d <= stepdown + 1e-3, "{label}: {d:.3} mm deep; notes {:?}", t.path.notes);
    }
}

/// An Arc entry does not fit on a vault ring. A tool that is not centre-cutting
/// flies the helix in its place, and it was 2.770 and 2.764 mm deep.
#[test]
fn the_helix_in_the_place_of_an_arc_entry_cuts_one_stepdown() {
    for helix in [2.0, 3.0] {
        let t = vault_by("arc", false, 10.0 / 3.0, "outside", helix, 2.0).unwrap_or_else(|e| panic!("helix {helix}: {e}"));
        assert!(t.path.notes.iter().any(|n| n.contains("helix entry instead")), "helix {helix}: {:?}", t.path.notes);
        let d = deepest(&t);
        assert!(d > 1.0, "helix {helix}: the path cuts the stock");
        assert!(d <= 2.0 + 1e-3, "helix {helix}: {d:.3} mm deep; notes {:?}", t.path.notes);
    }
}

/// Radius 3 at a 2 mm stepdown was 2.764 mm deep. It is refused by name now:
/// the innermost ring has no helix that fits by 0.33 nm, and the ramp in its
/// place crosses the helix of the ring around it.
#[test]
fn the_vault_whose_inner_ring_stands_down_to_a_ramp_is_refused_by_name() {
    let why = vault(10.0 / 3.0, "outside", 3.0, 2.0).map(|t| deepest(&t)).expect_err("refused");
    assert!(why.contains("crosses the descent of an earlier ring"), "{why}");
}
