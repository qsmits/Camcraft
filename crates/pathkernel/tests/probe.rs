//! throwaway review probe
use camcraft_pathkernel::distance::{DistInput, distance_field};
use camcraft_pathkernel::entry::{ArcChoice, EntryChoice, EntryKind, EntryStage, Heights, MaterialChoice, seed};
use camcraft_pathkernel::fit::FIT_TOL;
use camcraft_pathkernel::order::branch_order;
use camcraft_pathkernel::recipe_trochoidal::{TrochoidalRecipe, trochoidal_recipe};
use camcraft_pathkernel::*;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
struct Case { fam: &'static str, outer: Vec<Point2>, holes: Vec<Vec<Point2>>, desc: String, at: Point2, tool: f64, leave: f64, step: f64, cap: f64 }
#[derive(Clone, Copy)]
struct A { turn: bool, biarc: bool, cx: f64, cy: f64, r: f64, s: f64, w: f64 }
impl A { fn pt(&self, t: f64) -> (f64, f64) { let a = self.s + t * self.w; (self.cx + self.r * a.cos(), self.cy + self.r * a.sin()) }
  // independent distance: angular distance from the middle of the arc
  fn d(&self, q: (f64, f64), best: f64) -> f64 {
    let (dx, dy) = (q.0 - self.cx, q.1 - self.cy); let h = dx.hypot(dy); let rad = (h - self.r).abs();
    if rad >= best { return best; }
    let mid = self.s + self.w / 2.0; let mut off = dy.atan2(dx) - mid; off -= TAU * (off / TAU).round();
    if off.abs() <= self.w.abs() / 2.0 + 1e-12 || self.w.abs() >= TAU { return rad; }
    let (a, b) = (self.pt(0.0), self.pt(1.0)); best.min((q.0 - a.0).hypot(q.1 - a.1)).min((q.0 - b.0).hypot(q.1 - b.1)) } }
struct S { front: usize, branch: usize, rank: usize, join: Option<(usize, usize)>, m: Vec<A> }
macro_rules! conv { ($m:ident, $r:expr, $f:expr, $o:expr, $step:expr, $tol:expr) => {{
  use camcraft_pathkernel::$m as h;
  let t = Instant::now();
  let v = h::HairpinInput::new($step, $tol).and_then(|i| h::hairpin($r, $f, $o, &i));
  let el = t.elapsed();
  let out: Result<(Vec<S>, Vec<String>), (String, String)> = match v {
    Ok(Verdict::Done { out, notes, .. }) => Ok((out.strokes().iter().map(|s| S { front: s.front(), branch: s.branch(), rank: s.rank(), join: s.join(), m: s.moves().iter().map(|m| { let a = m.arc(); A { turn: matches!(m.kind(), h::MoveKind::Turn | h::MoveKind::Biarc), biarc: m.kind() == h::MoveKind::Biarc, cx: a.centre().x, cy: a.centre().y, r: a.radius(), s: a.start(), w: a.sweep() } }).collect() }).collect(), notes.iter().map(|n| n.text().to_string()).collect())),
    Ok(_) => panic!("other verdict"),
    Err(e) => Err((e.reason().chars().take(60).collect(), format!("{:?}", e.place()))),
  };
  (out, el) }} }

/// Largest load of cuts/returns, of half circles, and the largest load above its limit. `h`: spacing. `refine`: read each interval that can hold more again at h/130.
fn load_h(p: &[S], step: f64, h: f64, refine: bool) -> (f64, f64, f64) {
  let (mut wc, mut wt) = (0.0f64, 0.0f64);
  for s in p.iter().filter(|s| s.front > 0) {
    let mut before: Vec<(usize, A)> = p.iter().filter(|o| o.front < s.front).flat_map(|o| o.m.iter().map(move |m| (o.front, *m))).collect();
    before.sort_by(|a, b| b.0.cmp(&a.0));
    for (i, m) in s.m.iter().enumerate() {
      let n = ((m.r * m.w.abs() / h).ceil() as usize).max(1);
      let rd = |t: f64| { let q = m.pt(t); let mut b = f64::MAX; for a in s.m.iter().take(i) { b = a.d(q, b); } for (_, a) in &before { b = a.d(q, b); } b };
      let v: Vec<f64> = (0..=n).map(|k| rd(k as f64 / n as f64)).collect();
      let w = if m.turn { &mut wt } else { &mut wc }; let lim = if m.turn { 2.0 * step } else { 1.25 * step };
      for x in &v { assert!(x.is_finite()); *w = w.max(*x); }
      if refine { for k in 0..n { if v[k].max(v[k + 1]) + h > lim { for j in 1..130 { *w = w.max(rd((k as f64 + j as f64 / 130.0) / n as f64)); } } } }
    } }
  (wc, wt, (wc - 1.25 * step).max(wt - 2.0 * step))
}
struct Rng(u64);
impl Rng { fn u(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 } fn r(&mut self, a: f64, b: f64) -> f64 { let v = a + (b - a) * self.u(); (v * 100.0).round() / 100.0 } fn i(&mut self, n: usize) -> usize { (self.u() * n as f64) as usize % n } }
fn circ(x: f64, y: f64, r: f64) -> Vec<Point2> { (0..120).map(|i| f64::from(i) * PI / 60.0).map(|a| Point2::new(x + r * a.cos(), y + r * a.sin())).collect() }
fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Point2> { vec![Point2::new(x - w, y - h), Point2::new(x + w, y - h), Point2::new(x + w, y + h), Point2::new(x - w, y + h)] }
fn polyv(v: &[(f64, f64)]) -> Vec<Point2> { v.iter().map(|&(x, y)| Point2::new(x, y)).collect() }
fn case(g: &mut Rng) -> Case {
  if std::env::var("PROBE_POLY").is_ok() { let n = 3 + g.i(8); let r = g.r(16.0, 50.0); let a0 = g.r(0.0, 6.28); let tool = [1.5, 2.0, 3.0, 4.0, 5.0][g.i(5)]; let step = if g.i(4) == 0 { g.r(0.3, 0.8) } else { g.r(0.8, 2.2) }; return Case { fam: "regular polygon", outer: (0..n).map(|i| a0 + TAU * i as f64 / n as f64).map(|a| Point2::new(r * a.cos(), r * a.sin())).collect(), holes: vec![], desc: format!("{n}-gon R{r} at {a0}"), at: Point2::new(0.0, 0.0), tool, leave: [0.0, 0.2, 0.5][g.i(3)], step, cap: g.r(1.5, 5.0) * tool }; }
  if std::env::var("PROBE_BIAS").is_ok() { return biased(g); }
  let tool = [2.0, 3.0, 4.0, 4.0, 5.0][g.i(5)]; let step = [0.8, 1.0, 1.2, 1.4, 1.6, 1.6][g.i(6)]; let leave = [0.0, 0.2, 0.5][g.i(3)];
  let cap = [2.0 * tool, 3.0 * tool, 4.0 * tool, 5.0 * tool][g.i(4)];
  let fam = ["round+pin", "round+pin", "round+2pins", "rect", "rect+island", "rect+pin near wall", "neck", "diamond", "convex polygon", "round+box"][g.i(10)];
  let mut holes = vec![]; let mut desc;
  let outer = match fam {
    "round+pin" | "round+2pins" | "round+box" => { let r = g.r(28.0, 55.0); desc = format!("circle R{r}");
      let n = if fam == "round+2pins" { 2 } else { 1 };
      for i in 0..n { let (x, y) = (if n == 2 { if i == 0 { g.r(-0.6 * r, -8.0) } else { g.r(8.0, 0.6 * r) } } else { g.r(-0.4 * r, 0.4 * r) }, g.r(-0.4 * r, 0.4 * r));
        if fam == "round+box" { let (w, h) = (g.r(2.0, 14.0), g.r(2.0, 14.0)); desc += &format!(" box@({x},{y}) {w}x{h} half"); holes.push(rect(x, y, w, h)); }
        else { let q = g.r(1.0, if n == 2 { 7.0 } else { 18.0 }); desc += &format!(" pin@({x},{y}) R{q}"); holes.push(circ(x, y, q)); } }
      circ(0.0, 0.0, r) }
    "neck" => { let (w, n, h, l) = (g.r(14.0, 26.0), g.r(5.0, 15.0), g.r(16.0, 40.0), g.r(2.0, 14.0)); desc = format!("neck rooms {w} deep, half height {h}, neck half {n}, half length {l}");
      polyv(&[(-l - w, -h), (-l, -h), (-l, -n), (l, -n), (l, -h), (l + w, -h), (l + w, h), (l, h), (l, n), (-l, n), (-l, h), (-l - w, h)]) }
    "diamond" => { let r = g.r(20.0, 50.0); desc = format!("diamond R{r}"); polyv(&[(r, 0.0), (0.0, r), (-r, 0.0), (0.0, -r)]) }
    "convex polygon" => { let n = 3 + g.i(5); let r = g.r(28.0, 55.0); let a0 = g.r(0.0, 6.0); desc = format!("{n}-gon R{r} at {a0}"); (0..n).map(|i| a0 + TAU * i as f64 / n as f64).map(|a| Point2::new(r * a.cos(), r * a.sin())).collect() }
    _ => { let (w, h) = (g.r(20.0, 55.0), g.r(15.0, 50.0)); desc = format!("rect half {w}x{h}");
      if fam == "rect+island" { let (x, y, a, b) = (g.r(-0.4 * w, 0.4 * w), g.r(-0.4 * h, 0.4 * h), g.r(2.0, 0.3 * w), g.r(2.0, 0.3 * h)); desc += &format!(" box@({x},{y}) {a}x{b} half"); holes.push(rect(x, y, a, b)); }
      if fam == "rect+pin near wall" { let q = g.r(2.0, 6.0); let gap = g.r(2.0 * tool + 1.0, 3.5 * tool + 2.0); let (x, y) = (g.r(-0.6 * w, 0.6 * w), h - q - gap); desc += &format!(" pin@({x},{y}) R{q}"); holes.push(circ(x, y, q)); }
      rect(0.0, 0.0, w, h) }
  };
  let at = if holes.is_empty() && fam != "neck" && g.i(3) > 0 { Point2::new(0.0, 0.0) } else { let (mx, my) = outer.iter().fold((0.0f64, 0.0f64), |m, p| (m.0.max(p.x), m.1.max(p.y))); Point2::new(g.r(-mx, mx), g.r(-my, my)) };
  Case { fam, outer, holes, desc, at, tool, leave, step, cap }
}
fn biased(g: &mut Rng) -> Case {
  let tool = [2.0, 3.0, 4.0, 5.0][g.i(4)]; let step = g.r(0.6, 2.0); let leave = [0.0, 0.2, 0.5][g.i(3)]; let cap = g.r(2.0 * tool, 5.0 * tool); let mut holes = vec![]; let mut desc;
  let (fam, outer): (&'static str, Vec<Point2>) = match g.i(5) {
    0 | 1 => { let n = 3 + g.i(9); let (rx, ry) = (g.r(18.0, 55.0), g.r(18.0, 55.0)); let a0 = g.r(0.0, 6.0); desc = format!("{n}-gon half axes {rx}x{ry} at {a0}"); ("stretched polygon", (0..n).map(|i| a0 + TAU * i as f64 / n as f64).map(|a| Point2::new(rx * a.cos(), ry * a.sin())).collect()) }
    2 => { let n = 5 + g.i(6); let mut a: Vec<f64> = (0..n).map(|_| g.r(0.0, 6.28)).collect(); a.sort_by(f64::total_cmp); a.dedup_by(|x, y| (*x - *y).abs() < 0.2); let r = g.r(28.0, 55.0); desc = format!("polygon on R{r} at angles {a:?}"); ("irregular polygon", a.iter().map(|a| Point2::new(r * a.cos(), r * a.sin())).collect()) }
    3 => { let (w, h, d) = (g.r(18.0, 55.0), g.r(15.0, 50.0), g.r(-14.0, 14.0)); desc = format!("trapezoid {w}x{h} skew {d}"); ("trapezoid", polyv(&[(-w, -h), (w, -h - d.min(0.0)), (w - d.abs(), h), (-w, h)])) }
    _ => { let r = g.r(25.0, 55.0); let (x, y, q) = (g.r(-0.3 * r, 0.3 * r), g.r(-0.3 * r, 0.3 * r), g.r(1.0, 9.0)); desc = format!("circle R{r} pin@({x},{y}) R{q}"); holes.push(circ(x, y, q)); ("round+pin", circ(0.0, 0.0, r)) }
  };
  let at = if fam == "round+pin" { let (a, r) = (g.r(0.0, 6.28), g.r(8.0, 35.0)); Point2::new(r * a.cos(), r * a.sin()) } else { Point2::new(g.r(-6.0, 6.0), g.r(-6.0, 6.0)) };
  desc += " ;"; Case { fam, outer, holes, desc, at, tool, leave, step, cap }
}
struct Setup { sel: Selection, bounds: Bounds, tool: ToolShape, entry: EntryChoice, plane: WorkPlane }
fn setup(c: &Case) -> Result<Setup, String> {
  let e = |s: &str, r: Refusal| format!("{s}: {}", r.reason().chars().take(50).collect::<String>());
  let sq = Region::new(vec![Loop::new(rect(0.0, 0.0, 60.0, 60.0)).unwrap()]).unwrap();
  Ok(Setup { bounds: Bounds::new(Some(sq), Region::empty(), 0.0, -10.0).map_err(|r| e("bounds", r))?, sel: Selection::face(c.outer.clone(), c.holes.clone()).map_err(|r| e("selection", r))?,
    tool: ToolShape::disc(c.tool, 0.0, false, 20.0).map_err(|r| e("tool", r))?, plane: WorkPlane::setup_xy(-4.0).map_err(|r| e("plane", r))?,
    entry: EntryChoice::new(EntryKind::Helix, 1.0, vec![]).and_then(|x| MaterialChoice::new(3.0, Some(0.75 * c.tool)).map(|m| x.with_material(m))).and_then(|x| x.with_pick(c.at)).map_err(|r| e("entry", r))? })
}
type St = Mutex<BTreeMap<String, u64>>;
fn add(st: &St, k: impl Into<String>, n: u64) { *st.lock().unwrap().entry(k.into()).or_default() += n; }
fn stages(c: &Case) -> Result<(KernelRegion, camcraft_pathkernel::distance::DistanceField, camcraft_pathkernel::order::BranchOrder), String> {
  let s = setup(c)?; let e = |s: &str, r: &str| format!("before the stage: {s}: {}", r.chars().take(50).collect::<String>());
  let r = region(&s.sel, MaterialSide::Inside, &s.bounds, s.plane, s.tool, c.leave).map_err(|x| e("region", x.reason()))?;
  let sd = seed(&r, &s.entry).map_err(|_| "before the stage: seed".to_string())?;
  let i = DistInput::new(c.step, c.cap + c.step, 0.001).map_err(|x| e("dist input", x.reason()))?;
  let f = distance_field(&r, &sd, &i).map_err(|x| e("distance", x.reason()))?.out().ok_or("before the stage: distance refused")?.clone();
  let o = branch_order(&f).map_err(|x| e("order", x.reason()))?.out().ok_or("before the stage: order refused")?.clone();
  Ok((r, f, o))
}
fn show(c: &Case) -> String { format!("{} | {} S({},{}) tool R{} leave {} step {} cap {}", c.fam, c.desc, c.at.x, c.at.y, c.tool, c.leave, c.step, c.cap) }
/// The fronts where a branch of rank > 0 dropped the biarc before it.
fn drops(notes: &[String]) -> Vec<(usize, usize)> { notes.iter().filter(|n| n.contains("so it is dropped")).map(|n| { let w: Vec<&str> = n.split([' ', ':']).collect(); (w[1].parse().unwrap(), w[3].parse().unwrap()) }).collect() }

fn one(c: &Case, st: &St, hits: &Mutex<Vec<String>>, worst: &Mutex<(f64, String)>, tm: &[AtomicU64; 3]) {
  add(st, "cases", 1);
  let (r, f, o) = match stages(c) { Ok(x) => x, Err(_) => { add(st, "refused before the stage", 1); return } };
  add(st, "reached the hairpin stage", 1);
  let (b, tb) = conv!(hairpin_base, &r, &f, &o, c.step, 0.001);
  let (h, th) = conv!(hairpin, &r, &f, &o, c.step, 0.001);
  let (p, tp) = conv!(hairpin_both, &r, &f, &o, c.step, 0.001);
  for (i, t) in [tb, th, tp].iter().enumerate() { tm[i].fetch_add(t.as_micros() as u64, Ordering::Relaxed); }
  { let k = th.as_micros() as f64 / tb.as_micros().max(1) as f64; if k > 5.0 && th.as_millis() > 200 { hits.lock().unwrap().push(format!("SLOWER base {tb:?} head {th:?} | {}", show(c))); } }
  let key = |x: &Result<(Vec<S>, Vec<String>), (String, String)>| match x { Ok(_) => "planned".to_string(), Err((e, _)) => e.clone() };
  add(st, format!("MAIN {}", key(&b)), 1); add(st, format!("HEAD {}", key(&h)), 1); add(st, format!("BOTH {}", key(&p)), 1);
  if key(&b) != key(&h) { add(st, format!("CHANGE main {} -> head {}", key(&b), key(&h)), 1); hits.lock().unwrap().push(format!("LOSTDIFF main={} head={} | {}", key(&b), key(&h), show(c))); }
  match (&b, &h) { (Ok((x, nx)), Ok((y, ny))) => { let same = x.len() == y.len() && nx == ny && x.iter().zip(y).all(|(p, q)| p.front == q.front && p.branch == q.branch && p.rank == q.rank && p.join == q.join && p.m.len() == q.m.len() && p.m.iter().zip(&q.m).all(|(a, b)| a.turn == b.turn && a.biarc == b.biarc && [a.cx, a.cy, a.r, a.s, a.w].iter().zip([b.cx, b.cy, b.r, b.s, b.w]).all(|(u, v)| u.to_bits() == v.to_bits())));
      add(st, format!("PLANS bit for bit the same on main and head: {same}"), 1); if !same { hits.lock().unwrap().push(format!("LOSTPLAN differs | {}", show(c))); } }
    (Err(x), Err(y)) => { add(st, format!("REFUSALS the same reason and place: {}", x == y), 1); if x != y { hits.lock().unwrap().push(format!("LOSTREF place differs {:?} {:?} | {}", x.1, y.1, show(c))); } }
    _ => {} }
  if key(&p) != key(&h) { add(st, format!("CHANGE head {} -> both {}", key(&h), key(&p)), 1); hits.lock().unwrap().push(format!("BOTH differs head={} both={} | {}", key(&h), key(&p), show(c))); }
  if let Ok((s, _)) = &b { let l = load_h(s, c.step, 0.13f64.min(0.1 * c.step), true); if l.2 > 1e-6 { add(st, "MAIN plan above the limit", 1); if key(&h) != "planned" { add(st, "LOST plan that main had above the limit", 1); } }
    else if key(&h) != "planned" { let why = if l.2 > -c.step / 1600.0 - 1e-9 { "LOST plan that main had within the least room of the limit" } else { "LOST plan that main had with room" }; add(st, why, 1); hits.lock().unwrap().push(format!("{why}: over {:.6} head={} {:?} | {}", l.2, key(&h), h.as_ref().err().map(|e| e.1.clone()), show(c))); } }
  if let Ok((s, _)) = &h { let l = load_h(s, c.step, 0.13f64.min(0.1 * c.step), true); if l.2 > 1e-9 { add(st, "HEAD plan above the limit", 1); hits.lock().unwrap().push(format!("OVER HEAD by {:.6} cut {:.4} turn {:.4} | {}", l.2, l.0, l.1, show(c))); }
    if l.2 > -1.0e-3 * c.step { add(st, "HEAD plan within 0.001 step of the limit", 1); }
    { let mut w = worst.lock().unwrap(); if l.2 / c.step > w.0 { *w = (l.2 / c.step, show(c)); } }
    if b.is_err() { add(st, "NEW plans", 1); let t = Instant::now(); let d = load_h(s, c.step, 0.005, false); add(st, format!("NEW plans read at each 0.005 mm, above the limit: {}", d.2 > 0.0), 1); let _ = t; let m = s.iter().flat_map(|x| &x.m).count(); add(st, format!("NEW plans of family {}", c.fam), 1); if hits.lock().unwrap().len() < 300 { hits.lock().unwrap().push(format!("NEW {} moves, over {:.5} main={} | {}", m, d.2, key(&b), show(c))); } } }
}

#[test]
fn sweep() {
  let n: usize = std::env::var("PROBE_N").unwrap().parse().unwrap(); let salt: u64 = std::env::var("PROBE_SALT").unwrap().parse().unwrap();
  let (st, hits, worst) = (St::default(), Mutex::new(vec![]), Mutex::new((-9.0, String::new())));
  let tm = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)]; let left = AtomicU64::new(32); let panics = AtomicU64::new(0); let start = Instant::now();
  std::thread::scope(|sc| { for t in 0..32u64 { let (st, hits, worst, tm, panics, left) = (&st, &hits, &worst, &tm, &panics, &left); sc.spawn(move || { let mut g = Rng(0x9E37_79B9_7F4A_7C15 ^ ((t + 1 + 100 * salt) * 7_919_123)); for _ in 0..50 { g.u(); } for _ in 0..n { let c = case(&mut g); if !std::env::var("PROBE_BIAS").is_ok() { g.i(4); }
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(&c, st, hits, worst, tm))).is_err() { panics.fetch_add(1, Ordering::Relaxed); println!("PANIC {}", show(&c)); } } left.fetch_sub(1, Ordering::Relaxed); }); }
    loop { for _ in 0..30 { std::thread::sleep(Duration::from_secs(2)); if left.load(Ordering::Relaxed) == 0 { break; } } let done = left.load(Ordering::Relaxed) == 0; println!("REPORT at {:?} threads left {}", start.elapsed(), left.load(Ordering::Relaxed));
      for (k, v) in st.lock().unwrap().iter() { println!("SWEEP {k} = {v}"); }
      println!("SWEEP panics {} | stage time us main {} head {} both {}", panics.load(Ordering::Relaxed), tm[0].load(Ordering::Relaxed), tm[1].load(Ordering::Relaxed), tm[2].load(Ordering::Relaxed));
      { let w = worst.lock().unwrap(); println!("SWEEP nearest head plan (load less limit, share of step) {:.6} {}", w.0, w.1); }
      let mut h = hits.lock().unwrap().clone(); h.sort(); for tag in ["OVER", "LOST", "BOTH", "SLOWER", "NEW"] { for x in h.iter().filter(|x| x.starts_with(tag)).take(25) { println!("{x}"); } }
      if done || start.elapsed() > Duration::from_secs(std::env::var("PROBE_CAP").ok().and_then(|x| x.parse().ok()).unwrap_or(900)) { std::process::exit(0); } } });
}

fn fixed(desc: &str, outer: Vec<Point2>, holes: Vec<Vec<Point2>>, at: (f64, f64), step: f64, cap: f64) -> Case { Case { fam: "fixed", outer, holes, desc: desc.into(), at: Point2::new(at.0, at.1), tool: 4.0, leave: 0.2, step, cap } }
#[test]
fn named() {
  let ngon = |n: usize, r: f64, a: f64| (0..n).map(|i| a + TAU * i as f64 / n as f64).map(|a| Point2::new(r * a.cos(), r * a.sin())).collect::<Vec<_>>();
  let mut v = vec![fixed("control 4", circ(0.0, 0.0, 50.0), vec![circ(0.0, 5.0, 15.0)], (29.1395, -11.8237), 1.6, 20.0), fixed("diamond R25", ngon(4, 25.0, 0.0), vec![], (0.0, 0.0), 1.6, 10.4), fixed("slot 100x40", rect(0.0, 0.0, 50.0, 20.0), vec![], (0.0, 0.0), 1.6, 20.0), fixed("square 110 step 0.4", rect(0.0, 0.0, 55.0, 55.0), vec![], (0.0, 0.0), 0.4, 20.0), fixed("square 60 step 0.1", rect(0.0, 0.0, 30.0, 30.0), vec![], (0.0, 0.0), 0.1, 20.0)];
  for (n, r, a, lv, cap) in [(7, 32.93, 3.57, 0.5, 6.0), (4, 22.39, 0.0, 0.0, 4.0), (4, 20.9534, 4.4336, 0.5, 6.0)] { let mut c = fixed(&format!("{n}-gon R{r} at {a}"), ngon(n, r, a), vec![], (0.0, 0.0), 1.2, cap); c.tool = 2.0; c.leave = lv; v.push(c); }
  { let mut c = fixed("diamond R31.29", ngon(4, 31.29, 0.0), vec![], (0.0, 0.0), 1.6, 6.0); c.tool = 3.0; v.push(c); }
  for (r, x, y, q, sx, sy) in [(53.49, 0.46, -6.25, 10.85, -28.31, 11.99)] { let mut c = fixed("round R53.49 pin R10.85", circ(0.0, 0.0, r), vec![circ(x, y, q)], (sx, sy), 1.6, 12.0); c.leave = 0.0; v.push(c); }
  for c in &v { let (r, f, o) = match stages(c) { Ok(x) => x, Err(e) => { println!("NAMED {} {e}", show(c)); continue } };
    let (b, tb) = conv!(hairpin_base, &r, &f, &o, c.step, 0.001); let (h, th) = conv!(hairpin, &r, &f, &o, c.step, 0.001); let (p, tp) = conv!(hairpin_both, &r, &f, &o, c.step, 0.001);
    let s = |x: &Result<(Vec<S>, Vec<String>), (String, String)>| match x { Ok((s, n)) => { let l = load_h(s, c.step, 0.13f64.min(0.1 * c.step), true); format!("planned {} strokes, {} dropped, cut {:.4} turn {:.4} over {:.5}", s.len(), drops(n).len(), l.0, l.1, l.2) } Err(e) => format!("refused {} {}", e.0, e.1) };
    println!("NAMED {}\n  main {} [{tb:?}]\n  head {} [{th:?}]\n  both {} [{tp:?}]", show(c), s(&b), s(&h), s(&p)); }
}
