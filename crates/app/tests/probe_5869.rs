//! Pre-review probes for #5869 (not committed).
mod area_support;

use area_support::*;
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Triangle, slice};
use camcraft_app::machining2d::PassStart;
use camcraft_app::tools::Tool;
use std::hash::{DefaultHasher, Hash, Hasher};

type Fl = ([f64; 2], [f64; 2], [f64; 2]);

#[derive(Clone, Copy, Debug)]
enum Stk {
    Model(Option<Fl>),
    Boxed,
}

fn world(stk: Stk, cc: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    match stk {
        Stk::Model(flange) => {
            let mut f = cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 60.0)).facets.to_vec();
            if let Some((x, y, z)) = flange {
                f.extend(cube(Point3::new(x[0], y[0], z[0]), Point3::new(x[1], y[1], z[1])).facets.iter().cloned());
            }
            h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(f)));
            h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("stock"));
        }
        Stk::Boxed => {
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 50.0, dy: 50.0, dz: 60.0 }, Default::default()).expect("stock"));
        }
    }
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, Tool { center_cutting: cc, ..t }).expect("tool"));
    (world, h)
}

fn params(kind: OpType, start: PassStart) -> OpParams {
    let mut p = pocket(40.0, 20.0);
    if let OpParams::Pocket { strategy, .. } = &mut p {
        *strategy = PocketStrategy::OffsetRings;
    }
    if kind != OpType::Pocket {
        p = operation::retype_params(&p, kind.ordinal());
    }
    match &mut p {
        OpParams::Pocket { pass_start, entry, stepdown, .. }
        | OpParams::Offset2D { pass_start, entry, stepdown, .. }
        | OpParams::Adaptive2D { pass_start, entry, stepdown, .. } => {
            *pass_start = start;
            *entry = Entry3D::Arc;
            *stepdown = 10.0;
        }
        _ => {}
    }
    p
}

fn dist(fl: Fl, x: f64, y: f64) -> f64 {
    let (fx, fy, _) = fl;
    let dx = (fx[0] - x).max(x - fx[1]).max(0.0);
    let dy = (fy[0] - y).max(y - fy[1]).max(0.0);
    dx.hypot(dy)
}

fn run(stk: Stk, cc: bool, kind: OpType, start: PassStart) -> String {
    let (w, mut h) = world(stk, cc);
    let src = sel("part", top_face(&w, "part", 20.0));
    let p = params(kind, start);
    let area = AreaControls { containment: Some(Containment::Outside), ..Default::default() };
    h.execute(&w, CreateOperation::new(&w, "Op", TOOL, src, p.clone()).expect("create"));
    h.execute(&w, EditOperationParams::with_area(&w, "Op", p, area).expect("area"));
    let g = match GenerateOperation::new(&w, "Op") {
        Ok(g) => g,
        Err(e) => return format!("REFUSED: {e}"),
    };
    h.execute(&w, g);
    let e = model::find_by_name(&w, "Op").expect("op");
    let Some(tp) = model::toolpath_of(&w, &e) else { return "no toolpath".into() };
    let path = &tp.path;
    let mut hs = DefaultHasher::new();
    for m in &path.moves {
        format!("{:?}{:?}{:?}{:?}", m.kind, m.from, m.to, m.arc.is_some()).hash(&mut hs);
    }
    let first = path
        .moves
        .iter()
        .find(|m| m.kind != MoveKind::Feed && m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z - 1e-6)
        .map(|m| (m.to.x, m.to.y, m.to.z));
    let mut over = Vec::new();
    if let Stk::Model(Some(fl)) = stk {
        for m in &path.moves {
            let axial = m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z - 1e-6;
            if axial && m.to.z < fl.2[1] - 1e-6 && dist(fl, m.to.x, m.to.y) < R - 1e-6 {
                over.push((m.kind, m.to.x, m.to.y, m.to.z));
            }
        }
    }
    let held: Vec<_> = tp.warnings.iter().map(|w| format!("{w:?}")).filter(|w| w.contains("CenterCutPlunge") || w.contains("RapidInStock")).collect();
    format!("moves={} hash={:x} first_descent={first:?} axial_descents_over_flange={over:?} d4={held:?}", path.moves.len(), hs.finish())
}

#[test]
fn probe_matrix() {
    let wide: Fl = ([-60.0, 60.0], [-45.0, 25.0], [30.0, 31.0]);
    let one_side_wide_x: Fl = ([-60.0, 60.0], [-45.0, -25.0], [30.0, 31.0]);
    let narrow: Fl = ([-25.0, 25.0], [-30.0, 25.0], [30.0, 31.0]);
    let narrow_low: Fl = ([-25.0, 25.0], [-30.0, 25.0], [10.0, 11.0]);
    let narrow_high: Fl = ([-25.0, 25.0], [-30.0, 25.0], [55.0, 56.0]);
    let thin_mid: Fl = ([-25.0, 25.0], [-35.0, 25.0], [24.5, 25.0]);
    let cases: Vec<(&str, Stk)> = vec![
        ("noflange", Stk::Model(None)),
        ("box", Stk::Boxed),
        ("wide", Stk::Model(Some(wide))),
        ("one_side_wide_x", Stk::Model(Some(one_side_wide_x))),
        ("narrow", Stk::Model(Some(narrow))),
        ("narrow_low_z10", Stk::Model(Some(narrow_low))),
        ("narrow_high_z55", Stk::Model(Some(narrow_high))),
        ("thin_mid_z24.5", Stk::Model(Some(thin_mid))),
    ];
    let mut out = String::new();
    for (name, stk) in &cases {
        for kind in [OpType::Offset2D, OpType::Adaptive2D, OpType::Pocket] {
            for start in [PassStart::Outside, PassStart::Inside, PassStart::Auto] {
                for cc in [false, true] {
                    if cc && !matches!(name, &"wide" | &"narrow") {
                        continue;
                    }
                    let r = run(*stk, cc, kind, start);
                    out.push_str(&format!("PROBE {name} {kind:?} {start:?} cc={cc}: {r}\n"));
                }
            }
        }
    }
    println!("{out}");
}

fn rot(t: &Triangle, ay: f64, ax: f64) -> Triangle {
    let r = |p: Point3| {
        let (s, c) = ay.sin_cos();
        let (x, z) = (c * p.x + s * p.z, -s * p.x + c * p.z);
        let (s2, c2) = ax.sin_cos();
        let (y, z) = (c2 * p.y - s2 * z, s2 * p.y + c2 * z);
        Point3::new(x, y, z)
    };
    Triangle { a: r(t.a), b: r(t.b), c: r(t.c) }
}

#[test]
fn probe_tilted_box_footprint() {
    let b = cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 60.0));
    for (ay, ax) in [(0.0f64, 0.0f64), (30.0, 0.0), (30.0, 15.0), (45.0, 20.0)] {
        let f: Vec<Triangle> = b.facets.iter().map(|t| rot(t, ay.to_radians(), ax.to_radians())).collect();
        let sl = slice::project(&f, 16).expect("slice");
        let zmin = f.iter().map(|t| t.a.z.min(t.b.z).min(t.c.z)).fold(f64::INFINITY, f64::min);
        let sh = slice::shadow_above(&f, zmin - 1.0).expect("shadow");
        let un = sh.union(&sl).expect("union");
        println!("PROBE tilt ay={ay} ax={ax}: sliced={:?} shadow={:?} union_area-sliced_area={:.4} same_region={}", sl.bounds(), sh.bounds(), un.area() - sl.area(), un == sl);
    }
}
