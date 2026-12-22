//! REVIEW PROBE 8024 - removed after the review. The #8043 case.
use super::*;
use camcraft_app::verify::Warning;

fn notched_slab() -> Mesh {
    let pts = [(35.0, -35.0), (35.0, 0.0), (3.0, 0.0), (0.0, 3.0), (0.0, 35.0), (-35.0, 35.0), (-35.0, -35.0)];
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::with_capacity(pts.len() * 4);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(Point3::new(-15.0, -15.0, 10.0), p(a, 10.0), p(b, 10.0)));
        f.push(Triangle::new(Point3::new(-15.0, -15.0, 0.0), p(b, 0.0), p(a, 0.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 10.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 10.0), p(a, 10.0)));
    }
    Mesh::from_facets(f)
}

fn cut(tag: &str, w: &World, h: &mut History, picks: Vec<GeoSel>, p: OpParams) {
    h.execute(w, CreateOperation::new(w, "C1", TOOL, SrcRef::Selection(picks), p).expect("create"));
    h.execute(w, GenerateOperation::new(w, "C1").expect("generate"));
    let e = model::find_by_name(w, "C1").expect("op");
    let Some(c) = model::toolpath_of(w, &e) else { eprintln!("PROBE8024 {tag}: no cached toolpath"); return; };
    let crossed: Vec<_> = c.warnings.iter()
        .filter_map(|x| if let Warning::Crossing { moves } = x { Some(*moves) } else { None }).collect();
    let post = posting::post_setup_unwritten(w).map(|_| ()).map_err(|e| e.to_string());
    let feeds: Vec<String> = c.path.moves.iter().filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed)
        .map(|m| format!("({:.2},{:.2},{:.2})->({:.2},{:.2},{:.2})", m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z)).collect();
    eprintln!("PROBE8024 {tag}: crossing={crossed:?} notes={:?} warns={} post={post:?}", c.path.notes, c.warnings.len());
    eprintln!("PROBE8024 {tag} feeds: {}", feeds.join(" "));
}

#[test]
fn probe_8024_sel_notch_outside() {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("slab", notched_slab()));
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(-20.0, -20.0, 10.0))));
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "slab".into() }, Location::default()).expect("stock"));
    h.execute(&w, SetStockSourceOnly::new(&w, true).expect("raw stock only"));
    add_flat_tool(&w, &mut h, TOOL, 10.0);
    let name = stock_name(&w);
    let mut picks = pick(&name, rim_of(&w, &name, 10.0, |q| q[1].abs() < 1e-9 && q[0] > 1.0));
    picks.extend(pick(&name, rim_of(&w, &name, 10.0, |q| q[0].abs() < 1e-9 && q[1] > 1.0)));
    cut("s01-notch-outside-D10", &w, &mut h, picks, contour(10.0, 0.0, Side::Outside));
}

#[test]
fn probe_8024_sel_ride_across_ring() {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("block", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
    h.execute(&w, ImportModel::from_mesh("low", cube(Point3::new(-20.0, 11.0, 0.0), Point3::new(0.0, 30.0, 2.0))));
    let shape = StockShape::Box { dx: 70.0, dy: 70.0, dz: 10.0 };
    h.execute(&w, SetStock::new(&w, shape, Location::default()).expect("stock"));
    add_flat_tool(&w, &mut h, TOOL, 10.0);
    let mut picks = pick("block", top_face(&w, "block", 10.0));
    picks.extend(pick("low", rim_of(&w, "low", 2.0, |q| q[0].abs() < 1e-9)));
    let mut p = contour(10.0, 5.0, Side::Outside);
    if let OpParams::Contour { stock_to_leave, .. } = &mut p { *stock_to_leave = 3.0; }
    cut("s02-ride-across-ring", &w, &mut h, picks, p);
}
