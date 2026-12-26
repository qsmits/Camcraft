//! README (exact-cut probe of #7370, a test that is not part of the gate; run it by hand).
//! What it measures: for generated 2D jobs on listed settings it makes each path twice (the read along
//! the plan, and the box-only read that main has), then cuts the path into chords of 0.0002 mm and
//! computes, without stamping samples, the exact axial bite of each feed move on a grid of cells that
//! holds the stock before the operation. It prints the largest bite for each level and compares it with the stepdown.
//! Repeat the deepest case C218-4 alone:
//!   IDS=C218-4 PER=16 CELL=0.1 cargo test --release -p camcraft-app --test operations -- read4_probe::read4 --nocapture
//! It must print two lines EXACT|C218-4|step 6|max 11.960|over 4|... (the read along the plan) and
//! EXACT|C218-4|step 6|max 6.000|over 0|... (box-only, as main): the bite is twice the stepdown. With CELL=0.05
//! it also prints WIDEST|C218-4|...|... past the earlier passes 0.0046 inside this move 0.0002: the stock
//! cell that is bitten lies 0.0046 mm beyond the edge of the earlier passes, a strip of micrometres, less than the path tolerance.
//! Numbers: step = stepdown in mm; max = the deepest exact bite (mm); over = levels bitten more than step + 0.02.
//! Other settings: CELL (mm), CHORD (mm), TOOLS=D2,D6,D12,D25,B6,B10, KINDS=C,W,P,F, PER (cases a job), EXACTALL=1 (a line XA| for each case),
//! DUMP=1 (lines PARAMS|, LEVELS| and PROG| with the program of each run: the first is the read along the plan, the second the box-only one).
//! Probe: listed settings with other tools, thin rims, islands, a flipped setup.
//! The stock before X is walked here, from the raw box, not read from the app's grid.
use super::*;
use camcraft_app::commands::{ActivateSetup, AlignPartToSetup, CreateSetup};
use camcraft_app::links::Link;
use camcraft_app::machining2d::Lead;
use camcraft_app::operation::{AreaControls, Containment, CornerStyle, DoNotTouch};
use camcraft_app::setup_align::AlignPreset;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Rng(u64);
impl Rng {
    fn pick<T: Clone>(&mut self, v: &[T]) -> T {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        v[((self.0 >> 33) as usize) % v.len()].clone()
    }
}
#[derive(Clone, Copy, Debug)]
struct T { n: &'static str, d: f64, c: f64, fl: f64 }
const D2: T = T { n: "D2", d: 2.0, c: 0.0, fl: 40.0 };
const D6: T = T { n: "D6", d: 6.0, c: 0.0, fl: 15.0 };
const D12: T = T { n: "D12", d: 12.0, c: 0.0, fl: 25.0 };
const D25: T = T { n: "D25", d: 25.0, c: 0.0, fl: 40.0 };
const B6: T = T { n: "B6", d: 6.0, c: 1.0, fl: 40.0 };
const B10: T = T { n: "B10", d: 10.0, c: 3.0, fl: 20.0 };
fn tool(t: T) -> camcraft_app::tools::Tool {
    let mut k = catalog_tool(if t.c > 0.0 { "BB-0600-R1" } else { "EM-0600-4FL" });
    (k.diameter, k.corner_r, k.flute_len) = (t.d, t.c, t.fl);
    k.shank_d = t.d;
    k
}
fn face_to(t: T, cut: f64, clear: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
        stepover: (t.d - 2.0 * t.c) * 0.45, clearance_z: Height::fixed(clear), cut_z: Height::fixed(cut), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    }
}
struct Grid { n: usize, c: f64, h: f64, z: Vec<f64> }
#[derive(Default)]
struct Bite { by: std::collections::BTreeMap<i64, f64>, dive: std::collections::BTreeMap<i64, f64>, rapid: f64, over: usize, at: String }
impl Grid {
    fn new(wide: f64, top: f64) -> Self {
        let c = std::env::var("CELL").ok().and_then(|v| v.parse().ok()).unwrap_or(if wide > 130.0 { 0.25 } else { 0.2 });
        let n = (wide / c).round() as usize;
        Self { n, c, h: n as f64 * c * 0.5, z: vec![top; n * n] }
    }
    fn cut(&mut self, moves: &[camcraft_app::cl::Move], t: T, top: f64, step: f64) -> Bite {
        let r = t.d * 0.5;
        let mut b = Bite::default();
        let mut worst = 0.0;
        for (i, m) in moves.iter().enumerate() {
            for (p, q) in m.segments3(0.005) {
                let len = (q.x - p.x).hypot(q.y - p.y);
                let k = (len / self.c).ceil().max(1.0) as usize;
                for s in 0..=k {
                    let u = s as f64 / k as f64;
                    let (x, y, z) = (p.x + (q.x - p.x) * u, p.y + (q.y - p.y) * u, p.z + (q.z - p.z) * u);
                    let ix = |v: f64| (((v + self.h) / self.c).floor().max(0.0) as usize).min(self.n);
                    for iy in ix(y - r)..(ix(y + r) + 1).min(self.n) {
                        for jx in ix(x - r)..(ix(x + r) + 1).min(self.n) {
                            let (cx, cy) = ((jx as f64 + 0.5) * self.c - self.h, (iy as f64 + 0.5) * self.c - self.h);
                            let rho = (cx - x).hypot(cy - y);
                            if rho > r { continue; }
                            let e = rho - (r - t.c);
                            let zz = z + if t.c > 0.0 && e > 0.0 { t.c - (t.c * t.c - e * e).max(0.0).sqrt() } else { 0.0 };
                            let g = &mut self.z[iy * self.n + jx];
                            if *g <= zz { continue; }
                            let bite = *g - zz;
                            let key = (m.to.z * 1000.0).round() as i64;
                            if m.kind == MoveKind::Rapid { b.rapid = b.rapid.max(bite); }
                            else if len <= 1e-6 { let d = b.dive.entry(key).or_insert(0.0); *d = d.max(bite); }
                            else if z < top - 1e-6 {
                                if *g > top + 1e-3 { b.over += 1; }
                                let d = b.by.entry(key).or_insert(0.0); *d = d.max(bite);
                                if bite > step + 0.05 && bite > worst { worst = bite; b.at = format!("move {i} of {} at {cx:.2},{cy:.2} stock {:.3} tool {z:.3}", moves.len(), *g); }
                            }
                            *g = zz;
                        }
                    }
                }
            }
        }
        b
    }
}
fn poly(o: &[(f64, f64)], caps: &[[usize; 3]]) -> Mesh {
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    for k in 0..o.len() {
        let n = (k + 1) % o.len();
        f.push(Triangle::new(p(o[k], 0.0), p(o[n], 0.0), p(o[n], 36.0)));
        f.push(Triangle::new(p(o[k], 0.0), p(o[n], 36.0), p(o[k], 36.0)));
    }
    for [a, b, c] in caps {
        f.push(Triangle::new(p(o[*a], 36.0), p(o[*b], 36.0), p(o[*c], 36.0)));
        f.push(Triangle::new(p(o[*a], 0.0), p(o[*c], 0.0), p(o[*b], 0.0)));
    }
    Mesh::from_facets(f)
}
fn shape(s: &str) -> Mesh {
    match s {
        "round" => camcraft_app::geometry::cylinder(60.0, 36.0, 96),
        "ell" => poly(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 0.0), (0.0, 0.0), (0.0, 30.0), (-30.0, 30.0)], &[[0, 1, 3], [1, 2, 3], [0, 3, 5], [3, 4, 5]]),
        "hex" => poly(&[(30.0, 0.0), (15.0, 26.0), (-15.0, 26.0), (-30.0, 0.0), (-15.0, -26.0), (15.0, -26.0)], &[[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]]),
        "sharp" => poly(&[(-30.0, -10.0), (30.0, 0.0), (-30.0, 10.0)], &[[0, 1, 2]]),
        "island" => super::super::stepped_block(),
        _ => block(),
    }
}
fn go(world: &World, h: &mut History, name: &str, t: T, src: SrcRef, p: OpParams) -> Option<ClPath> {
    match CreateOperation::new(world, name, t.n, src, p) { Ok(c) => { h.execute(world, c); } Err(e) => { println!("\nWHY|{name} {} create {e}", t.n); return None } }
    match GenerateOperation::new(world, name) { Ok(c) => { h.execute(world, c); } Err(e) => { println!("\nWHY|{name} {} generate {e}", t.n); return None } }
    let e = model::find_by_name(world, name)?;
    Some(model::toolpath_of(world, &e)?.path)
}
fn say(tag: &str, id: usize, world: &World, setup: Option<&str>, t: T, stock: &Grid, said: &str, src: SrcRef, p: OpParams, top: f64, step: f64, area: AreaControls) {
    let only = std::env::var("IDS").ok();
    if only.as_ref().is_some_and(|o| !o.split(',').any(|o| o == format!("{tag}-{id}"))) { return; }
    let pdesc = format!("{p:?}");
    let op = Operation { tool: t.n.into(), src, params: p, stamp: None, setup: setup.map(Into::into), area,
        coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: None };
    // Paired box-only reference on the same input and predecessor stock.
    // The pre-read established that this route matched real main.
    let actual = operation::generate(world, &op, "X");
    let (listed, boxed) = match operation::collect_job(world, &op, "X") {
        Ok(job) => {
            let (listed, job) = job.read4_box_only();
            (listed, operation::run_job(job))
        }
        Err(e) => (false, Err(e)),
    };
    let same = match (&actual, &boxed) {
        (Ok(a), Ok(b)) => a == b,
        (Err(a), Err(b)) => a.to_string() == b.to_string(),
        _ => false,
    };
    let measure = |result: Result<(ClPath, Vec<camcraft_app::verify::Warning>), camcraft_app::machining2d::GenError>| match result {
        Ok((path, warns)) => {
            let hash = path.moves.iter().flat_map(|m| format!("{m:?}").into_bytes()).fold(0xcbf29ce484222325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3));
            if only.is_some() { look(&format!("{tag}-{id}"), &path, t, stock, top, step); exact_report(&format!("{tag}-{id}"), &path.moves, t, stock, top, step); }
            else if std::env::var("EXACTALL").is_ok() { exact_all(&format!("{tag}-{id}"), &path.moves, t, stock, top, step); }
            if std::env::var("DUMP").is_ok() && only.is_some() { dump(&format!("{tag}-{id}"), &pdesc, &path); }
            if std::env::var("PROFILE").is_ok() && only.is_some() { profile(&format!("{tag}-{id}"), &path.moves, t, stock, top, step); }
            let mut g = Grid { n: stock.n, c: stock.c, h: stock.h, z: stock.z.clone() };
            let b = g.cut(&path.moves, t, top, step);
            let f = |m: &std::collections::BTreeMap<i64, f64>, l: f64| m.iter().filter(|e| *e.1 > l).map(|e| (*e.0 as f64 / 1000.0, (*e.1 * 1000.0).round() / 1000.0)).collect::<Vec<_>>();
            let kinds: Vec<_> = warns.iter().map(|w| format!("{w:?}").chars().take(110).collect::<String>().replace('|', "/")).collect();
            let notes: Vec<_> = path.notes.iter().filter(|n| n.starts_with("Stock at start") || n.starts_with("Air pass")).map(|n| n.chars().take(80).collect::<String>()).collect();
            let gone = !path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.from.z - top).abs() < 1e-6 && (m.to.z - top).abs() < 1e-6);
            format!("{step}|{gone}|{:.3}|{}|{:?}|{:?}|{}|{kinds:?}|{notes:?}|{}|{hash:016x}", b.rapid, b.over, f(&b.by, step + 0.02), f(&b.dive, 0.3), warns.len(), b.at)
        }
        Err(e) => format!("REFUSED {}", e.to_string().chars().take(120).collect::<String>().replace('|', "/")),
    };
    let line = measure(actual);
    let box_line = if same { line.clone() } else { measure(boxed) };
    println!("\nR4|{tag}-{id}|{said}|{line}");
    println!("\nR4B|{tag}-{id}|{listed}|{same}|{box_line}");
}
/// For each cell that a feed bites over the stepdown: how wide the sliver is that the
/// moves before it left there, by the exact distance to their chords.
fn look(id: &str, path: &ClPath, t: T, stock: &Grid, top: f64, step: f64) {
    let r = t.d * 0.5;
    let mut g = Grid { n: stock.n, c: stock.c, h: stock.h, z: stock.z.clone() };
    let mut said = 0;
    let mut widest = (0.0_f64, String::new());
    for (i, m) in path.moves.iter().enumerate() {
        let before = g.z.clone();
        g.cut(std::slice::from_ref(m), t, top, step);
        let axial = (m.from.x - m.to.x).hypot(m.from.y - m.to.y) < 1e-6 && m.to.z < m.from.z;
        let deepest = before.iter().zip(&g.z).map(|(a, b)| a - b).fold(0.0, f64::max);
        if axial && m.kind != MoveKind::Rapid && deepest > 0.3 { println!("\nDIVE|{id}|move {i} {:?} F{:?} at {:.2},{:.2} Z{:.3}..{:.3} bite {deepest:.3} step {step}", m.kind, m.feed, m.to.x, m.to.y, m.from.z, m.to.z); }
        if axial || m.kind == MoveKind::Rapid || deepest <= step + 0.05 { continue; }
        for (k, (a, b)) in before.iter().zip(&g.z).enumerate() {
            if a - b <= step + 0.05 { continue; }
            let (cx, cy) = (((k % g.n) as f64 + 0.5) * g.c - g.h, ((k / g.n) as f64 + 0.5) * g.c - g.h);
            let near = |ms: &[camcraft_app::cl::Move]| ms.iter().filter(|q| q.kind != MoveKind::Rapid && q.from.z.max(q.to.z) < *a - 0.05).flat_map(|q| q.segments3(0.0002)).map(|(p, q)| {
                let (dx, dy) = (q.x - p.x, q.y - p.y);
                let l2 = dx * dx + dy * dy;
                let u = if l2 > 0.0 { (((cx - p.x) * dx + (cy - p.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                (cx - p.x - dx * u).hypot(cy - p.y - dy * u)
            }).fold(f64::INFINITY, f64::min);
            // Past the edge of the passes before, and inside the edge of this move.
            let (out, inn) = (near(&path.moves[..i]) - r, r - near(std::slice::from_ref(m)));
            let w = out.max(0.0) + inn.max(0.0);
            if out > 0.0 && out.is_finite() && out > widest.0 { widest = (out, format!("move {i} cell {cx:.2},{cy:.2} bite {:.3} past the earlier passes {out:.4} inside this move {inn:.4}", a - b)); }
            said += 1;
            if said <= 3 || !out.is_finite() { println!("\nSLIVER|{id}|move {i} cell {cx:.2},{cy:.2} bite {:.3} out {out:.5} in {inn:.5} sum {w:.5}", a - b); }
            if said > 40 { println!("\nWIDEST|{id}|cells >40|{}", widest.1); return; }
        }
    }
    println!("\nWIDEST|{id}|cells {said}|{}", widest.1);
    for n in path.notes.iter().filter(|n| n.contains("entry") || n.contains("dive") || n.contains("plung") || n.contains("ramp") || n.contains("helix")) { println!("\nNOTE|{id}|{}", n.chars().take(230).collect::<String>()); }
}
fn links(r: &mut Rng, l: &mut camcraft_app::links::Links, contour: bool) {
    l.level = if contour { r.pick(&[Link::Auto, Link::KeepDown, Link::Clearance, Link::Retract]) } else { r.pick(&[Link::KeepDown, Link::Clearance, Link::Retract]) };
    l.transition = r.pick(&[None, Some(Entry3D::Plunge), Some(Entry3D::Ramp), Some(Entry3D::Helix)]);
    l.ramp_angle = r.pick(&[3.0, 1.0, 8.0, 20.0, 45.0]);
    if !contour { l.pass = r.pick(&[Link::Retract, Link::KeepDown, Link::Clearance]); }
}
fn listed_contour(r: &mut Rng, t: T, top: f64, wild: bool) -> (OpParams, f64) {
    let mut p = contour();
    let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, side, lead, entry, links: l, climb, helix_radius, tolerance, blend_turns, tab_count, tab_width, tab_height, .. } = &mut p else { unreachable!() };
    (*clearance_z, *retract_z) = (Height::fixed(top + 23.5), Height::fixed(top + 15.5));
    let step = match t.n { "D2" => r.pick(&[0.5, 1.0, 2.0]), "D25" => r.pick(&[4.0, 8.0, 10.5]), "D12" => r.pick(&[3.0, 6.0]), _ => r.pick(&[1.0, 2.0, 4.0, 6.0]) };
    (*top_z, *bottom_z, *stepdown) = (Height::fixed(top), Height::fixed(top - r.pick(&[1.0, 2.0, 2.6]) * step), step);
    (*side, *stock_to_leave) = (r.pick(&[Side::Outside, Side::Auto]), r.pick(&[0.0, 0.0, 0.3, 1.0, 2.5]));
    let n = t.d * r.pick(&[0.2, 0.5, 1.0, 1.7]);
    *lead = r.pick(&[Lead::None, Lead::Linear { length: n }, Lead::Perpendicular { length: n }]);
    *entry = r.pick(&[Entry3D::Ramp, Entry3D::Helix]);
    (*climb, *helix_radius, *tolerance) = (r.pick(&[true, false]), t.d * r.pick(&[0.1, 0.4, 1.0]), r.pick(&[0.01, 0.001, 0.0002]));
    links(r, l, true);
    l.approach.equal_steps = r.pick(&[false, true]);
    l.approach.overlap = r.pick(&[0.0, 0.0, 3.0]);
    l.approach.lead_out = r.pick(&[None, None, Some(Lead::None), Some(Lead::Linear { length: n }), Some(Lead::Arc { radius: n }), Some(Lead::Tangential { radius: n }), Some(Lead::Perpendicular { length: n })]);
    l.approach.ext_in = r.pick(&[0.0, 0.0, 2.0]);
    if wild {
        *entry = r.pick(&[Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge, Entry3D::Arc]);
        l.transition = r.pick(&[None, Some(Entry3D::Plunge), Some(Entry3D::Arc)]);
        *blend_turns = r.pick(&[false, true]);
        *tolerance = r.pick(&[0.01, 0.05]);
        *lead = r.pick(&[Lead::None, Lead::Arc { radius: n }, Lead::Linear { length: n }]);
        if r.pick(&[0, 0, 1]) == 1 { (*tab_count, *tab_width, *tab_height) = (2, 6.0, 1.0); }
    }
    (p, step)
}
/// `rim`: how thick the wall that stands between two cleared bands is.
fn contours(tag: &str, s: &str, before: T, t: T, rim: f64, seed: u64, per: usize, wild: bool) {
    let mut r = Rng(seed);
    let first = r.pick(&[0.4, 1.0, 1.0]) * t.d.max(before.d);
    let wide = 2.0 * (30.0 + first + rim + before.d + 14.0);
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", shape(s)));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: wide, dy: wide, dz: 47.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, before.n, tool(before)).expect("tool"));
    if t.n != before.n { h.execute(&world, AddTool::new(&world, t.n, tool(t)).expect("tool")); }
    let src = pocket_source(&world);
    let mut stock = Grid::new(wide, 47.0);
    // The island stands to Z46 beside the shoulder: it is not faced.
    if s != "island" {
        let Some(path) = go(&world, &mut h, "F", before, SrcRef::Entity("part".into()), face_to(before, 36.5, 60.0)) else { println!("\nSKIP|{tag}|face"); return };
        stock.cut(&path.moves, before, 47.0, 99.0);
    }
    let mut leaves = vec![0.0];
    while leaves[leaves.len() - 1] + before.d < first - 1e-9 { let l: f64 = leaves[leaves.len() - 1]; leaves.push((l + before.d * 0.8).min(first - before.d)); }
    let clear = leaves[leaves.len() - 1] + before.d;
    if rim > 0.0 { leaves.push(clear + rim); }
    for (k, leave) in leaves.iter().enumerate() {
        let mut p = ahead_contour();
        if let OpParams::Contour { top_z, bottom_z, stepdown, stock_to_leave, side, .. } = &mut p { (*top_z, *bottom_z, *stepdown, *stock_to_leave, *side) = (Height::fixed(47.0), Height::fixed(36.5), 20.0, *leave, Side::Outside); }
        let Some(path) = go(&world, &mut h, &format!("R{k}"), before, src.clone(), p) else { println!("\nSKIP|{tag}|ring {k}"); return };
        stock.cut(&path.moves, before, 47.0, 99.0);
    }
    let Ok(op) = CreateOperation::new(&world, "X", t.n, src.clone(), rings()) else { println!("\nSKIP|{tag}|X"); return };
    h.execute(&world, op);
    for id in 0..per {
        let (p, step) = listed_contour(&mut r, t, 36.5, wild);
        let zone = area(&mut r, &world, id);
        let said = format!("{s} ahead {} band {clear:.2} rim {rim} tool {} {} AREA {}", before.n, t.n, brief(&p), zone.0);
        say(tag, id, &world, None, t, &stock, &said, src.clone(), p, 36.5, step, zone.1);
    }
}
/// A third of the cases have a Boundary control or a protected face.
fn area(r: &mut Rng, world: &World, id: usize) -> (String, AreaControls) {
    let mut a = AreaControls::default();
    if id % 3 != 2 { return ("none".into(), a); }
    match r.pick(&[0, 1, 2, 3, 4, 5]) {
        0 => a.offset = 1.5,
        1 => a.offset = -1.5,
        2 => { a.offset = 2.0; a.corner = CornerStyle::Sharp; }
        3 => a.containment = Some(r.pick(&[Containment::Inside, Containment::On, Containment::Outside])),
        _ => {
            let e = model::find_by_name(world, "part").expect("part");
            let f = model::features_of(world, &e).expect("features");
            let side: Vec<_> = f.faces.iter().filter(|q| q.normal[2].abs() < 0.5).collect();
            let q = side[r.pick(&[0_usize, 1, 2]) % side.len()];
            a.do_not_touch = DoNotTouch { clearance: r.pick(&[0.0, 0.5, 2.0]), picks: vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(q.id) }] };
        }
    }
    (format!("off {} {:?} {:?} dnt {} {}", a.offset, a.corner, a.containment, a.do_not_touch.picks.len(), a.do_not_touch.clearance), a)
}
fn brief(p: &OpParams) -> String {
    match p {
        OpParams::Contour { stepdown, stock_to_leave, side, lead, entry, links: l, climb, helix_radius, tolerance, blend_turns, tab_count, bottom_z, .. } => format!("Contour step {stepdown} bottom {bottom_z:?} leave {stock_to_leave} {side:?} {lead:?} {entry:?} lvl {:?} tr {:?} ra {} climb {climb} hr {helix_radius} tol {tolerance} eq {} ov {} lo {:?} ei {} blend {blend_turns} tabs {tab_count}", l.level, l.transition, l.ramp_angle, l.approach.equal_steps, l.approach.overlap, l.approach.lead_out, l.approach.ext_in),
        OpParams::Offset2D { stepdown, stock_to_leave, entry, links: l, climb, helix_radius, stepover, blend_turns, .. } => format!("Offset step {stepdown} leave {stock_to_leave} so {stepover} {entry:?} lvl {:?} tr {:?} pass {:?} ra {} climb {climb} hr {helix_radius} blend {blend_turns}", l.level, l.transition, l.pass, l.ramp_angle),
        OpParams::Adaptive2D { stepdown, stock_to_leave, entry, links: l, climb, helix_radius, stepover, blend_turns, .. } => format!("Adaptive step {stepdown} leave {stock_to_leave} so {stepover} {entry:?} lvl {:?} tr {:?} pass {:?} ra {} climb {climb} hr {helix_radius} blend {blend_turns}", l.level, l.transition, l.pass, l.ramp_angle),
        OpParams::Circular { stepdown, stock_to_leave, entry, links: l, climb, helix_radius, stepover, radius, .. } => format!("Circular r {radius} step {stepdown} leave {stock_to_leave} so {stepover} {entry:?} lvl {:?} tr {:?} pass {:?} ra {} climb {climb} hr {helix_radius}", l.level, l.transition, l.pass, l.ramp_angle),
        _ => String::new(),
    }
}
/// Pockets over the top face. `before` clears the same face to Z44 first: a larger tool leaves stock in inside corners.
fn pockets(tag: &str, s: &str, before: T, t: T, way: usize, seed: u64, per: usize) {
    let mut r = Rng(seed);
    let wide = 96.0;
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", shape(s)));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: wide, dy: wide, dz: 47.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, before.n, tool(before)).expect("tool"));
    if t.n != before.n { h.execute(&world, AddTool::new(&world, t.n, tool(t)).expect("tool")); }
    let src = pocket_source(&world);
    let mut stock = Grid::new(wide, 47.0);
    let (hi, lo) = (Height::fixed(47.0), Height::fixed(44.0));
    let p = if way == 0 {
        let mut p = offset();
        if let OpParams::Offset2D { top_z, bottom_z, stepdown, stepover, .. } = &mut p { (*top_z, *bottom_z, *stepdown, *stepover) = (hi, lo, 20.0, (before.d - 2.0 * before.c) * 0.45); }
        (src.clone(), p)
    } else {
        let mut p = circular(PassStart::Auto);
        if let OpParams::Circular { top_z, bottom_z, stepdown, stepover, radius, .. } = &mut p { (*top_z, *bottom_z, *stepdown, *stepover, *radius) = (hi, lo, 20.0, (before.d - 2.0 * before.c) * 0.45, [0.0, 29.0, 30.0, 32.0][way]); }
        (SrcRef::Entity("part".into()), p)
    };
    let Some(path) = go(&world, &mut h, "C", before, p.0, p.1) else { println!("\nSKIP|{tag}|clear"); return };
    stock.cut(&path.moves, before, 47.0, 99.0);
    let Ok(op) = CreateOperation::new(&world, "X", t.n, src.clone(), rings()) else { println!("\nSKIP|{tag}|X"); return };
    h.execute(&world, op);
    for id in 0..per {
        let step = r.pick(&[1.0, 2.0, 4.0]);
        let (top, bot, so) = (Height::fixed(44.0), Height::fixed(r.pick(&[36.0, 40.0, 38.5])), (t.d - 2.0 * t.c) * r.pick(&[0.2, 0.35, 0.48]));
        let (ent, cl, hr, lev, bl) = (r.pick(&[Entry3D::Ramp, Entry3D::Helix]), r.pick(&[true, false]), t.d * r.pick(&[0.1, 0.3, 0.45]), r.pick(&[0.0, 0.0, 0.5, 2.0]), r.pick(&[false, true]));
        let (from, p) = match id % 8 {
            0 => { let mut p = adaptive(AdaptiveMethod::Spiral);
                if let OpParams::Adaptive2D { top_z, bottom_z, stepdown, entry, links: l, stock_to_leave, stepover, climb, helix_radius, blend_turns, .. } = &mut p { (*top_z, *bottom_z, *stepdown, *entry, *stock_to_leave, *stepover, *climb, *helix_radius, *blend_turns) = (top, bot, step, Entry3D::Helix, lev, (t.d - 2.0 * t.c) * 0.35, cl, hr, bl); links(&mut r, l, false); }
                (src.clone(), p) }
            1..=4 => { let mut p = offset();
                if let OpParams::Offset2D { top_z, bottom_z, stepdown, entry, links: l, stock_to_leave, stepover, climb, helix_radius, blend_turns, .. } = &mut p { (*top_z, *bottom_z, *stepdown, *entry, *stock_to_leave, *stepover, *climb, *helix_radius, *blend_turns) = (top, bot, step, ent, lev, so, cl, hr, bl); links(&mut r, l, false); }
                (src.clone(), p) }
            _ => { let mut p = circular(PassStart::Auto);
                if let OpParams::Circular { top_z, bottom_z, stepdown, entry, links: l, stock_to_leave, stepover, climb, helix_radius, radius, .. } = &mut p { (*top_z, *bottom_z, *stepdown, *entry, *stock_to_leave, *stepover, *climb, *helix_radius, *radius) = (top, bot, step, ent, lev, so, cl, hr, r.pick(&[22.0, 28.0, 29.0, 30.0])); links(&mut r, l, false); }
                (SrcRef::Entity("part".into()), p) }
        };
        if t.n == "D2" && id % 8 == 0 && id > 0 { continue; }
        let zone = area(&mut r, &world, id);
        let said = format!("{s} ahead {} way {way} tool {} {} AREA {}", before.n, t.n, brief(&p), zone.0);
        say(tag, id, &world, None, t, &stock, &said, from, p, 44.0, step, zone.1);
    }
}
/// Setup1 cuts bands from above, `through` or not. Setup2 has the part turned over and takes that stock.
fn turned(tag: &str, s: &str, before: T, t: T, through: bool, seed: u64, per: usize) {
    let mut r = Rng(seed);
    let first = r.pick(&[0.5, 1.0, 1.3]) * t.d;
    let wide = 2.0 * (30.0 + first + before.d + 14.0);
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", shape(s)));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: wide, dy: wide, dz: 57.0 }, Location { pos: Point3::new(0.0, 0.0, -10.0), ..Location::default() }).expect("stock"));
    h.execute(&world, AddTool::new(&world, before.n, tool(before)).expect("tool"));
    if t.n != before.n { h.execute(&world, AddTool::new(&world, t.n, tool(t)).expect("tool")); }
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    let src = pocket_source(&world);
    let mut l = 0.0;
    let mut k = 0;
    loop {
        let mut p = ahead_contour();
        if let OpParams::Contour { top_z, bottom_z, stepdown, stock_to_leave, side, .. } = &mut p { (*top_z, *bottom_z, *stepdown, *stock_to_leave, *side) = (Height::fixed(47.0), Height::fixed(if through { -10.5 } else { -0.4 }), 60.0, l, Side::Outside); }
        if go(&world, &mut h, &format!("R{k}"), before, src.clone(), p).is_none() { println!("\nSKIP|{tag}|ring"); return }
        k += 1;
        if l + before.d >= first { break; }
        l = (l + before.d * 0.8).min(first - before.d);
    }
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("active"));
    let bb = model::stock_world_aabb_for(&world, Some("Setup2")).expect("stock 2");
    let top = bb.max.z - 9.5;
    // The part's face that is up now lies at the stock's top less 10.
    let e = model::find_by_name(&world, "part").expect("part");
    let f = model::features_of(&world, &e).expect("features");
    let Some(face) = f.faces.iter().find(|q| q.normal[2].abs() > 0.99 && q.loops.iter().flat_map(|l| l.verts.iter()).all(|v| f.verts[*v as usize][2].abs() < 1e-6)) else { println!("\nSKIP|{tag}|face"); return };
    let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(face.id) }]);
    if go(&world, &mut h, "F2", before, SrcRef::Entity("part".into()), face_to(before, top, top + 23.5)).is_none() { println!("\nSKIP|{tag}|face 2"); return }
    let mut l = 0.0;
    let mut k = 0;
    loop {
        let mut p = ahead_contour();
        if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, side, .. } = &mut p { (*clearance_z, *retract_z, *top_z, *bottom_z, *stepdown, *stock_to_leave, *side) = (Height::fixed(top + 23.5), Height::fixed(top + 15.5), Height::fixed(bb.max.z), Height::fixed(top), 60.0, l, Side::Outside); }
        if go(&world, &mut h, &format!("S{k}"), before, src.clone(), p).is_none() { println!("\nSKIP|{tag}|ring 2"); return }
        k += 1;
        if l + before.d >= first { break; }
        l = (l + before.d * 0.8).min(first - before.d);
    }
    let op = match CreateOperation::new(&world, "X", t.n, src.clone(), listed_contour(&mut Rng(1), t, top, false).0) { Ok(o) => o, Err(e) => { println!("\nSKIP|{tag}|X {e}"); return } };
    h.execute(&world, op);
    let grid = match camcraft_app::rest::prior_plan(&world, "X", Some("Setup2"), t.d * 0.5) { Ok(Some(p)) => p.simulate().expect("sim"), o => { println!("\nSKIP|{tag}|prior {:?}", o.err()); return } };
    let mut stock = Grid::new(wide, bb.max.z);
    for iy in 0..stock.n { for ix in 0..stock.n {
        let q = Point2::new((ix as f64 + 0.5) * stock.c - stock.h, (iy as f64 + 0.5) * stock.c - stock.h);
        stock.z[iy * stock.n + ix] = grid.col(q).map_or(-99.0, |k| grid.top_at(k));
    } }
    for id in 0..per {
        let (p, step) = listed_contour(&mut r, t, top, false);
        let said = format!("{s} TURNED ahead {} band {first:.2} through {through} top {top} tool {} {}", before.n, t.n, brief(&p));
        say(tag, id, &world, Some("Setup2"), t, &stock, &said, src.clone(), p, top, step, Default::default());
    }
}
#[test]
fn read4() {
    let mut jobs: Vec<Box<dyn Fn() + Send + Sync>> = Vec::new();
    let per = std::env::var("PER").ok().and_then(|v| v.parse().ok()).unwrap_or(24);
    let salt: u64 = std::env::var("SALT").ok().and_then(|v| v.parse().ok()).unwrap_or(4001);
    let mut n = 0_u64;
    let tools = std::env::var("TOOLS").ok();
    let kinds = std::env::var("KINDS").ok();
    let tok = move |t: T| tools.as_ref().is_none_or(|v| v.split(',').any(|x| x == t.n));
    let kok = move |k: &str| kinds.as_ref().is_none_or(|v| v.split(',').any(|x| x == k));
    for s in ["round", "ell", "hex", "sharp", "island", "block"] {
        for (b, t) in [(D6, D2), (D6, B6), (D12, D12), (D6, D12), (D25, D25), (D25, D6), (B10, B10), (B10, D6), (D2, D6)] {
            for rim in [0.0, 0.0, 0.3, 0.8, 1.4] {
                n += 1;
                let seed = salt.wrapping_mul(1_000_003).wrapping_add(n * 7919);
                if tok(t) && kok("C") { jobs.push(Box::new(move || contours(&format!("C{n}"), s, b, t, rim, seed, per, false))); }
            }
            if b.n != "D2" { n += 1; let seed = salt.wrapping_mul(31).wrapping_add(n * 104_729); if tok(t) && kok("W") { jobs.push(Box::new(move || contours(&format!("W{n}"), s, b, t, 0.0, seed, per / 2, true))); } }
        }
        for (b, t) in [(D6, D2), (D6, B6), (D12, D6), (D12, D12), (D25, D6), (B10, B10), (B10, D2)] {
            for way in 0..4 { n += 1; let seed = salt.wrapping_mul(77).wrapping_add(n * 15_485_863); if tok(t) && kok("P") { jobs.push(Box::new(move || pockets(&format!("P{n}"), s, b, t, way, seed, per))); } }
        }
        for (b, t) in [(D6, D6), (D6, D12), (D12, B6), (D6, D2)] {
            for thr in [true, true, false] { n += 1; let seed = salt.wrapping_mul(13).wrapping_add(n * 32_452_843); if tok(t) && kok("F") { jobs.push(Box::new(move || turned(&format!("F{n}"), s, b, t, thr, seed, per))); } }
        }
    }
    let next = AtomicUsize::new(0);
    let threads = std::env::var("THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    std::thread::scope(|sc| for _ in 0..threads { sc.spawn(|| loop {
        let k = next.fetch_add(1, Ordering::SeqCst);
        let Some(j) = jobs.get(k) else { break };
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(j)).is_err() { println!("\nPANIC|job {k}"); }
    }); });
    println!("\nJOBS {}", jobs.len());
}

// Temporary: the axial bite of each feed move with the EXACT cut height of each chord of the path
// (distance of the cell centre to the chord, the cutter profile at that point), not the stamped samples.
fn exact_by(stock: &Grid, moves: &[camcraft_app::cl::Move], t: T, top: f64) -> std::collections::BTreeMap<i64, (f64, String)> {
    let r = t.d * 0.5;
    let mut g = stock.z.clone();
    let mut by = std::collections::BTreeMap::new();
    let ix = |v: f64| (((v + stock.h) / stock.c).floor().max(0.0) as usize).min(stock.n);
    for (i, m) in moves.iter().enumerate() {
        for (p, q) in m.segments3(std::env::var("CHORD").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0002)) {
            let (dx, dy) = (q.x - p.x, q.y - p.y);
            let l2 = dx * dx + dy * dy;
            let len = l2.sqrt();
            let (x0, x1, y0, y1) = (p.x.min(q.x) - r, p.x.max(q.x) + r, p.y.min(q.y) - r, p.y.max(q.y) + r);
            for iy in ix(y0)..(ix(y1) + 1).min(stock.n) {
                for jx in ix(x0)..(ix(x1) + 1).min(stock.n) {
                    let (cx, cy) = ((jx as f64 + 0.5) * stock.c - stock.h, (iy as f64 + 0.5) * stock.c - stock.h);
                    // parameter interval of the chord inside the disc of the cell
                    let (ux, uy) = (cx - p.x, cy - p.y);
                    let (lo, hi) = if l2 < 1e-18 {
                        if ux.hypot(uy) <= r { (0.0, 1.0) } else { continue }
                    } else {
                        let u0 = (ux * dx + uy * dy) / l2;
                        let d2 = ux * ux + uy * uy - u0 * u0 * l2;
                        if d2 > r * r { continue }
                        let w = ((r * r - d2) / l2).sqrt();
                        let (a, b) = ((u0 - w).max(0.0), (u0 + w).min(1.0));
                        if a > b { continue }
                        (a, b)
                    };
                    let at = |u: f64| {
                        let (x, y, z) = (p.x + dx * u, p.y + dy * u, p.z + (q.z - p.z) * u);
                        let rho = (cx - x).hypot(cy - y);
                        let e = rho - (r - t.c);
                        z + if t.c > 0.0 && e > 0.0 { t.c - (t.c * t.c - e * e).max(0.0).sqrt() } else { 0.0 }
                    };
                    let u0 = if l2 > 0.0 { ((ux * dx + uy * dy) / l2).clamp(lo, hi) } else { lo };
                    let ch = at(lo).min(at(hi)).min(at(u0));
                    let k = iy * stock.n + jx;
                    if g[k] <= ch { continue }
                    let bite = g[k] - ch;
                    g[k] = ch;
                    let zmid = (p.z + q.z) * 0.5;
                    if m.kind != MoveKind::Rapid && len > 1e-6 && zmid < top - 1e-6 {
                        let key = (m.to.z * 1000.0).round() as i64;
                        let e = by.entry(key).or_insert((0.0, String::new()));
                        if bite > e.0 { *e = (bite, format!("move {i} of {} cell {cx:.2},{cy:.2} tool z {:.3} cover z {:.3}", moves.len(), zmid, g[k] + bite)); }
                    }
                }
            }
        }
    }
    by
}
fn exact_report(id: &str, moves: &[camcraft_app::cl::Move], t: T, stock: &Grid, top: f64, step: f64) {
    static CTL: AtomicUsize = AtomicUsize::new(0);
    if CTL.fetch_add(1, Ordering::SeqCst) == 0 { exact_controls(); }
    let by = exact_by(stock, moves, t, top);
    let mut v: Vec<_> = by.iter().map(|(k, (b, at))| (*k as f64 / 1000.0, *b, at.clone())).collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let over: Vec<_> = v.iter().filter(|e| e.1 > step + 0.02).take(4).map(|e| format!("z{:.3}:{:.3} ({})", e.0, e.1, e.2)).collect();
    println!("\nEXACT|{id}|step {step}|max {:.3}|over {}|{}", v.first().map_or(0.0, |e| e.1), over.len(), over.join(" ; "));
}
fn exact_controls() {
    // A 6 mm flat in stock standing at Z44 on a 0.2 mm grid (100 mm wide).
    let mk = || Grid::new(100.0, 44.0);
    let fd = |a: (f64, f64, f64), b: (f64, f64, f64)| camcraft_app::cl::Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(100.0));
    // BAD, known: one pass 4 mm deep into standing stock, step 2: bite 4.
    let bad = exact_by(&mk(), &[fd((-20.0, 0.0, 40.0), (20.0, 0.0, 40.0))], D6, 44.0);
    // GOOD, known: two levels of two side-by-side passes (2.5 mm apart), 2 mm down each level: every bite is 2.
    let good = exact_by(&mk(), &[fd((-20.0, 0.0, 42.0), (20.0, 0.0, 42.0)), fd((-20.0, 2.5, 42.0), (20.0, 2.5, 42.0)), fd((-20.0, 0.0, 40.0), (20.0, 0.0, 40.0)), fd((-20.0, 2.5, 40.0), (20.0, 2.5, 40.0))], D6, 44.0);
    println!("\nEXACTCTL|bad (4 mm into stock, step 2) max {:.3}|good (2 + 2 + 2, step 2) max {:?}", bad.values().map(|e| e.0).fold(0.0, f64::max), good.iter().map(|(k, e)| (*k as f64 / 1000.0, (e.0 * 1000.0).round() / 1000.0)).collect::<Vec<_>>());
}

fn exact_all(id: &str, moves: &[camcraft_app::cl::Move], t: T, stock: &Grid, top: f64, step: f64) {
    let by = exact_by(stock, moves, t, top);
    let worst = by.iter().map(|(k, (b, at))| (*k as f64 / 1000.0, *b, at.clone())).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    let (z, b, at) = worst.unwrap_or((0.0, 0.0, String::new()));
    println!("\nXA|{id}|{}|step {step}|max {b:.3}|over {:.3}|z{z:.3} {at}", t.n, b - step);
}

// DUMP: the parameters, the levels and the whole program of one run, as text. The first run of an id is the read along the plan.
fn dump(id: &str, params: &str, path: &ClPath) {
    use std::cell::RefCell;
    thread_local! { static SEEN: RefCell<std::collections::HashSet<String>> = RefCell::new(Default::default()); }
    let first = SEEN.with(|s| s.borrow_mut().insert(id.to_owned()));
    let which = if first { "along" } else { "box" };
    let mut zs: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| (m.to.z * 1000.0).round() / 1000.0).collect();
    zs.sort_by(|a, b| b.partial_cmp(a).unwrap());
    zs.dedup();
    println!("\nPARAMS|{id}|{which}|{params}");
    println!("\nLEVELS|{id}|{which}|{zs:?}");
    for (i, m) in path.moves.iter().enumerate() {
        println!("\nPROG|{id}|{which}|{i}|{:?}|{:.4} {:.4} {:.4}|{:.4} {:.4} {:.4}|F{:?}|{:?}", m.kind, m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z, m.feed, m.arc);
    }
}

// PROFILE: the cut across one strip, with the real profile of the cutter, along a line through the deepest cell.
struct Chord { mv: usize, p: Point3, q: Point3 }
struct Chords { all: Vec<Chord>, bucket: std::collections::HashMap<(i32, i32), Vec<usize>> }
const BUCKET: f64 = 1.0;
impl Chords {
    fn of(moves: &[camcraft_app::cl::Move], upto: usize, r: f64) -> Self {
        let mut all = Vec::new();
        let mut bucket: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
        for (i, m) in moves.iter().enumerate().take(upto + 1) {
            if m.kind == MoveKind::Rapid { continue; }
            for (p, q) in m.segments3(0.0002) {
                let k = all.len();
                let (x0, x1, y0, y1) = (p.x.min(q.x) - r, p.x.max(q.x) + r, p.y.min(q.y) - r, p.y.max(q.y) + r);
                for bx in (x0 / BUCKET).floor() as i32..=(x1 / BUCKET).floor() as i32 { for by in (y0 / BUCKET).floor() as i32..=(y1 / BUCKET).floor() as i32 { bucket.entry((bx, by)).or_default().push(k); } }
                all.push(Chord { mv: i, p, q });
            }
        }
        Self { all, bucket }
    }
    fn near(&self, x: f64, y: f64) -> &[usize] { self.bucket.get(&((x / BUCKET).floor() as i32, (y / BUCKET).floor() as i32)).map_or(&[], |v| v.as_slice()) }
}
/// The exact cut height of the tool along `ch` at the point (x, y), `None` out of reach. `tip` is the tool tip Z at the nearest point.
fn cut_of(ch: &Chord, x: f64, y: f64, t: T) -> Option<(f64, f64, f64)> {
    let r = t.d * 0.5;
    let (dx, dy) = (ch.q.x - ch.p.x, ch.q.y - ch.p.y);
    let l2 = dx * dx + dy * dy;
    let (ux, uy) = (x - ch.p.x, y - ch.p.y);
    let u0 = if l2 > 1e-18 { ((ux * dx + uy * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let dist = (ux - dx * u0).hypot(uy - dy * u0);
    if dist > r { return None }
    let at = |u: f64| {
        let (px, py, pz) = (ch.p.x + dx * u, ch.p.y + dy * u, ch.p.z + (ch.q.z - ch.p.z) * u);
        let e = (x - px).hypot(y - py) - (r - t.c);
        pz + if t.c > 0.0 && e > 0.0 { t.c - (t.c * t.c - e * e).max(0.0).sqrt() } else { 0.0 }
    };
    let (lo, hi) = if l2 > 1e-18 {
        let u1 = (ux * dx + uy * dy) / l2;
        let d2 = ux * ux + uy * uy - u1 * u1 * l2;
        let w = ((r * r - d2).max(0.0) / l2).sqrt();
        ((u1 - w).max(0.0), (u1 + w).min(1.0))
    } else { (0.0, 1.0) };
    if lo > hi { return None }
    Some((at(lo).min(at(hi)).min(at(u0.clamp(lo, hi))), dist, ch.p.z + (ch.q.z - ch.p.z) * u0))
}
/// The radius at which a tool with its tip at `tip` reaches the height `h`.
fn reach_at(t: T, tip: f64, h: f64) -> f64 {
    let (r, c) = (t.d * 0.5, t.c);
    let dz = h - tip;
    if dz <= 0.0 { return -1.0 }
    if c <= 0.0 || dz >= c { r } else { (r - c) + (c * c - (c - dz) * (c - dz)).max(0.0).sqrt() }
}
fn init_at(stock: &Grid, x: f64, y: f64) -> Option<f64> {
    let (ix, iy) = (((x + stock.h) / stock.c).floor(), ((y + stock.h) / stock.c).floor());
    if ix < 0.0 || iy < 0.0 || ix >= stock.n as f64 || iy >= stock.n as f64 { return None }
    Some(stock.z[iy as usize * stock.n + ix as usize])
}
/// before, cut of the move, bite, distance to the edge of the earlier passes at the stock height.
fn point(stock: &Grid, earlier: &Chords, mine: &Chords, i: usize, t: T, x: f64, y: f64) -> Option<(f64, f64, f64, f64)> {
    let init = init_at(stock, x, y)?;
    let mut before = init;
    let mut edge = f64::INFINITY;
    for &k in earlier.near(x, y) {
        let ch = &earlier.all[k];
        if ch.mv >= i { continue }
        if let Some((h, dist, tip)) = cut_of(ch, x, y, t) { before = before.min(h); let _ = (dist, tip); }
        let (dx, dy) = (ch.q.x - ch.p.x, ch.q.y - ch.p.y);
        let l2 = dx * dx + dy * dy;
        let u0 = if l2 > 1e-18 { (((x - ch.p.x) * dx + (y - ch.p.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let dist = (x - ch.p.x - dx * u0).hypot(y - ch.p.y - dy * u0);
        let tip = ch.p.z + (ch.q.z - ch.p.z) * u0;
        let reach = reach_at(t, tip, init);
        if reach > 0.0 { edge = edge.min(dist - reach); }
    }
    let mut cut = f64::INFINITY;
    for &k in mine.near(x, y) {
        let ch = &mine.all[k];
        if ch.mv != i { continue }
        if let Some((h, _, _)) = cut_of(ch, x, y, t) { cut = cut.min(h); }
    }
    if !cut.is_finite() { return None }
    Some((before, cut, (before - cut).max(0.0), edge))
}
fn profile(id: &str, moves: &[camcraft_app::cl::Move], t: T, stock: &Grid, top: f64, step: f64) {
    use std::cell::RefCell;
    thread_local! { static CELL: RefCell<std::collections::HashMap<String, (f64, f64)>> = RefCell::new(Default::default()); }
    let r = t.d * 0.5;
    // The deepest bite (and where), by the exact walk; for the second run of an id, the move that bites the cell of the first.
    let want = CELL.with(|c| c.borrow().get(id).copied());
    let mut g = stock.z.clone();
    let ix = |v: f64| (((v + stock.h) / stock.c).floor().max(0.0) as usize).min(stock.n);
    let mut best = (0.0_f64, 0_usize, 0.0_f64, 0.0_f64);
    for (i, m) in moves.iter().enumerate() {
        for (p, q) in m.segments3(0.0002) {
            let (dx, dy) = (q.x - p.x, q.y - p.y);
            let l2 = dx * dx + dy * dy;
            let (x0, x1, y0, y1) = (p.x.min(q.x) - r, p.x.max(q.x) + r, p.y.min(q.y) - r, p.y.max(q.y) + r);
            for iy in ix(y0)..(ix(y1) + 1).min(stock.n) { for jx in ix(x0)..(ix(x1) + 1).min(stock.n) {
                let (cx, cy) = ((jx as f64 + 0.5) * stock.c - stock.h, (iy as f64 + 0.5) * stock.c - stock.h);
                if let Some((wx, wy)) = want { if (cx - wx).abs() > 1e-9 || (cy - wy).abs() > 1e-9 { continue } }
                let Some((ch, _, _)) = cut_of(&Chord { mv: i, p, q }, cx, cy, t) else { continue };
                let _ = l2;
                let k = iy * stock.n + jx;
                if g[k] <= ch { continue }
                let bite = g[k] - ch;
                g[k] = ch;
                if m.kind != MoveKind::Rapid && ((p.x - q.x).hypot(p.y - q.y)) > 1e-6 && (p.z + q.z) * 0.5 < top - 1e-6 && bite > best.0 { best = (bite, i, cx, cy); }
            } }
        }
    }
    let (bite0, mi, cx, cy) = best;
    CELL.with(|c| { c.borrow_mut().entry(id.to_owned()).or_insert((cx, cy)); });
    let which = if want.is_none() { "along" } else { "box" };
    println!("\nPROFILE|{id}|{which}|deepest bite {bite0:.3} step {step} move {mi} of {} cell {cx:.3},{cy:.3}", moves.len());
    let earlier = Chords::of(moves, mi, r);
    // Direction of the path at the cell: the nearest chord of move mi.
    let mine_chords: Vec<&Chord> = earlier.all.iter().filter(|c| c.mv == mi).collect();
    let Some(nc) = mine_chords.iter().min_by(|a, b| {
        let d = |c: &&Chord| { let (dx, dy) = (c.q.x - c.p.x, c.q.y - c.p.y); let l2 = dx * dx + dy * dy; let u = if l2 > 0.0 { (((cx - c.p.x) * dx + (cy - c.p.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 }; (cx - c.p.x - dx * u).hypot(cy - c.p.y - dy * u) };
        d(a).partial_cmp(&d(b)).unwrap()
    }) else { println!("\nPROFILE|{id}|{which}|no chord"); return };
    let (tx, ty) = { let (dx, dy) = (nc.q.x - nc.p.x, nc.q.y - nc.p.y); let l = dx.hypot(dy); (dx / l, dy / l) };
    let (nx, ny) = (-ty, tx);
    let thr = step + 0.02;
    let (mut wcount, mut smin, mut smax) = (0, f64::INFINITY, f64::NEG_INFINITY);
    for k in -300..=300 {
        let s = k as f64 * 0.001;
        if let Some((b, c, bite, edge)) = point(stock, &earlier, &earlier, mi, t, cx + nx * s, cy + ny * s) {
            println!("\nPROFILEPT|{id}|{which}|s {s:.3}|before {b:.4}|cut {c:.4}|bite {bite:.4}|edge {edge:.5}");
            if bite > thr { wcount += 1; smin = smin.min(s); smax = smax.max(s); }
        }
    }
    println!("\nPROFILEW|{id}|{which}|width with bite above {thr:.2}: {:.3} mm (from s {smin:.3} to {smax:.3}), direction ({nx:.3},{ny:.3})", wcount as f64 * 0.001);
    // Length along the path: cross lines every 0.25 mm along the chords of move mi, at the same offset from the path as the cell.
    let mut off = 0.0;
    { let (ux, uy) = (cx - nc.p.x, cy - nc.p.y); off = ux * nx + uy * ny; }
    let mut hit = Vec::new();
    let mut run = 0.0_f64; let mut acc = 0.0;
    let mut last: Option<(f64, f64)> = None;
    for c in &mine_chords {
        let (dx, dy) = (c.q.x - c.p.x, c.q.y - c.p.y);
        let l = dx.hypot(dy);
        if l < 1e-12 { continue }
        let (ex, ey) = (dx / l, dy / l);
        let (mx, my) = (-ey, ex);
        let steps = (l / 0.25).ceil().max(1.0) as usize;
        for q in 0..steps {
            let u = (q as f64 + 0.5) / steps as f64;
            let (px, py) = (c.p.x + dx * u, c.p.y + dy * u);
            if let Some((lx, ly)) = last { acc += (px - lx).hypot(py - ly); }
            last = Some((px, py));
            let mut w = 0;
            for k in -50..=50 {
                let s = off + k as f64 * 0.001;
                if let Some((_, _, bite, _)) = point(stock, &earlier, &earlier, mi, t, px + mx * s, py + my * s) { if bite > thr { w += 1; } }
            }
            if w > 0 { hit.push((acc, w)); }
        }
    }
    let _ = run;
    run = hit.len() as f64 * 0.25;
    println!("\nPROFILEL|{id}|{which}|positions (0.25 mm apart, along move {mi}) with a bite above {thr:.2} within +-0.05 mm of the cell's offset: {} (about {run:.2} mm of path); first {:?} last {:?}", hit.len(), hit.first(), hit.last());
}

/// The Contour of an operation AHEAD of the one that is measured; AHEADTOL sets its tolerance (mm).
fn ahead_contour() -> OpParams {
    let mut p = contour();
    if let (Some(v), OpParams::Contour { tolerance, .. }) = (std::env::var("AHEADTOL").ok().and_then(|v| v.parse::<f64>().ok()), &mut p) { *tolerance = v; }
    p
}
