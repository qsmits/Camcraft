//! Wire EDM: a punch held by one tab, its passes cut back and forth
//! (#538 x #539, flow slice 53c-1). The punch is the product, so the
//! tab must hold it until every pass has cut its profile; the wire is
//! threaded once and never cut between passes.
//!
//! - The main cut: a straight lead from the start hole to the nearest
//!   point of the stretch between the tab's two edges on the rough
//!   ring; if that point is not an edge, the cut runs out first to the
//!   nearer edge - cutting that stretch of profile the other way round
//!   (its run out) - and back along its own kerf, then round to the far
//!   edge. Nothing after it depends on the start hole.
//! - Each skim begins at the edge where the pass before ended, by a
//!   short diagonal connector down to its own offset (cut under the
//!   skim's own, smaller offset), and walks the other way round to the
//!   tab's other edge.
//! - The last pass's connector climbs back to the rough line (under the
//!   last pass's offset), and the tab cut crosses the gap on the rough
//!   line, one move - the punch falls free there and the program ends
//!   in the kerf. The post stops before the tab cut; the plan marks
//!   where it begins ([`PASS_NOTE`], its last mark).
//!
//! Laws: the kerf law per pass at that pass's own offset, the tab law
//! (`laws::tab_clear`): no move before the tab cut brings its kerf onto
//! the tab's bridge, and the hold law (`shuttle_hold`): the waste beyond
//! the tab stays joined to the plate after the main cut. Two or more
//! tabs, or a skim stated reversed, are refused by name. Each refusal
//! says what helps: the start hole, the tab or the skims.
//!
//! The pass marks and each pass's way ride one note (`shuttle_marks`).
//!
//! Provenance: general wire EDM practice as the public literature that
//! umbrella #290 cites describes it - a tab holds the part that stays
//! until a separate cut-off; skims follow at decreasing offsets - read
//! through the owner's sketch of 22 Dec (passes back and forth from one
//! tab) and plain 2D arc-length geometry. Our own code; no vendor post,
//! control manual or CAM product behaviour was consulted.

use super::laws::{self, sharp_note};
use super::plan::{lay_out, named, tab_door, Laid, PassWay};
use super::ring::dist;
use super::skims::{say_skim, WirePass};
use super::tabs::{self, Gap, MIN_RUN};
use super::{cut_pass, invalid, pass_notes, WireParams, MIN_LEAD, PATH_TOL};
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Loop, Point2};
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::sheet::arclen::ArcRing;

#[path = "shuttle_hold.rs"]
mod hold;
#[cfg(test)]
#[path = "shuttle_hold_tests.rs"]
mod hold_tests;
#[cfg(test)]
#[path = "shuttle_law_tests.rs"]
mod law_tests;
#[path = "shuttle_marks.rs"]
mod marks;

pub(super) use marks::split;
pub use marks::PASS_NOTE;

/// How near (mm) the two arcs from the lead's foot to the tab's edges
/// are a tie: rounding, not geometry.
const TIE: f64 = 1e-9;
/// What helps when the lead's kerf reaches the tab.
const MOVE_START: &str = "place the start hole beside the tab or farther along the profile";
/// What helps when another stretch's kerf reaches the tab.
const MOVE_TAB: &str = "move the tab away from that stretch, to where the profile is wider";
/// What helps when a pass of the plan fails its own law.
const REGENERATE: &str = "move the start hole or the tab, and generate again";

/// Who a pass is, as the tab law names its moves.
#[derive(Clone, Copy)]
enum Who {
    /// The main cut, threaded at this start hole (move 0 is the lead).
    Main(Point2),
    /// Skim `j` (1-based); `true` when it is the last pass, whose last
    /// move is the connector into the tab cut.
    Skim(usize, bool),
    /// The tab cut, judged by the kerf law only.
    TabCut,
}

impl Who {
    /// Move `i` of a pass of `n` moves by name, and what helps when its
    /// kerf reaches the tab.
    fn say(self, i: usize, n: usize) -> (String, &'static str) {
        match self {
            Who::Main(s) if i == 0 => (format!("the lead from the start hole at X{:.3} Y{:.3}", s.x, s.y), MOVE_START),
            Who::Main(_) => (format!("move {i} of the main cut"), MOVE_TAB),
            Who::Skim(j, _) if i == 0 => (format!("the connector into skim {j}"), MOVE_TAB),
            Who::Skim(_, true) if i + 1 == n => ("the connector into the tab cut".into(), MOVE_TAB),
            Who::Skim(j, _) => (format!("move {i} of skim {j}"), MOVE_TAB),
            Who::TabCut => ("the tab cut".into(), MOVE_TAB),
        }
    }
}

/// One pass: its points after the pass before, its offset, who it is,
/// and its way: the points `way` whose moves cut the profile one way,
/// counter-clockwise when `ccw` (empty for the tab cut). `run_out`: the
/// main cut's points from the lead's foot out to the tab's nearer edge,
/// cut the other way round (empty when the foot is that edge, and for
/// every other pass).
struct Pass {
    pts: Vec<Point2>,
    k: f64,
    who: Who,
    way: std::ops::Range<usize>,
    ccw: bool,
    run_out: std::ops::Range<usize>,
}

/// A pass's ring with the stretch it cuts: from `a` (the gap's high
/// edge) round to `b` (its low edge one lap on), `a < b`.
struct Edges<'a> {
    r: ArcRing<'a>,
    a: f64,
    b: f64,
}

impl Edges<'_> {
    fn edge(&self, hi: bool) -> f64 {
        if hi {
            self.a
        } else {
            self.b
        }
    }
}

/// The one tab's gap on `ring` at offset `k`, and the stretch to cut.
fn edges(ring: &[Point2], at: Point2, k: f64, width: f64) -> Result<(Edges<'_>, Gap), GenError> {
    let r = tabs::arc_ring(ring)?;
    let g = tabs::gap_at(&r, ring, 1, at, k, width)?;
    let (a, b) = (g.hi, g.lo + r.len);
    if b - a < MIN_RUN {
        return Err(tabs::no_room(1));
    }
    Ok((Edges { r, a, b }, g))
}

/// The tab's bridge: its width on the profile, out across the rough
/// kerf's band (`0 <= n <= 2 k`), from the rough ring's gap `g`.
fn bridge(e: &Edges, g: &Gap, k: f64, width: f64) -> [Point2; 4] {
    let c = 0.5 * (g.lo + g.hi);
    let (p0, p1) = (e.r.at(c - 0.5 * width), e.r.at(c + 0.5 * width));
    let l = dist(p0, p1).max(f64::MIN_POSITIVE);
    // The ring runs counter-clockwise: its outward normal is on the right.
    let n = Point2::new((p1.y - p0.y) / l * k, -(p1.x - p0.x) / l * k);
    let off = |p: Point2, s: f64| Point2::new(p.x + s * n.x, p.y + s * n.y);
    [off(p0, -1.0), off(p1, -1.0), off(p1, 1.0), off(p0, 1.0)]
}

fn turn(ccw: bool) -> &'static str {
    if ccw {
        "counter-clockwise"
    } else {
        "clockwise"
    }
}

/// The passes of a punch held by the tab at `at` (module head), before
/// they are laid, and what the notes say of them.
struct Plan {
    passes: Vec<Pass>,
    foot: Point2,
    bridge: [Point2; 4],
    /// The gap in the wire path at the rough offset.
    gap: f64,
    retrace: bool,
    rests: Vec<Option<String>>,
}

/// Plan the passes of the punch laid out as `l` (the rough pass) with
/// `skims`, held by one tab of `width` at `at`.
fn plan(l: &Laid, loops: &[Loop], chains: &[Vec<Point2>], rough: &WireParams, skims: &[WirePass], at: Point2, width: f64) -> Result<Plan, GenError> {
    let kr = rough.kerf_offset();
    let s = skims.len();
    let (er, gr) = edges(&l.ring, at, kr, width)?;
    let start = l.start;
    // The main cut: the lead to the stretch's nearest point (an edge
    // when the start hole stands beside the tab).
    let f = er.r.nearest_on(er.a, er.b, start);
    let foot = er.r.at(f);
    let clear = l.given.iter().enumerate().map(|(j, q)| tabs::seg_seg(start, foot, *q, l.given[(j + 1) % l.given.len()])).fold(f64::INFINITY, f64::min);
    if !(dist(start, foot) > MIN_LEAD && clear >= kr - PATH_TOL) {
        return Err(GenError::invalid_at(
            format!(
                "wire contour: the start hole at X{:.3} Y{:.3} cannot reach the punch's profile by a straight lead without the kerf entering the punch - place it where a straight line reaches the profile through the waste",
                start.x, start.y
            ),
            Point3::new(start.x, start.y, rough.plane_z),
        ));
    }
    // A tie (within TIE) goes to the high edge first, always (Q-b).
    let near_hi = f - er.a <= er.b - f + TIE;
    let (near, far) = (er.edge(near_hi), er.edge(!near_hi));
    let retrace = (f - near).abs() >= MIN_RUN;
    // The run out cuts the profile from the foot to the near edge, the
    // other way round; the way starts back along its kerf (the retrace,
    // already the way's turn) and runs on round to the far edge.
    let mut main = vec![foot];
    let mut run_out = 0..0;
    if retrace {
        main.extend(er.r.walk(f, near));
        run_out = 1..main.len();
    }
    let from = main.len();
    if retrace {
        main.extend(er.r.walk(near, f));
    }
    main.extend(er.r.walk(f, far));
    let way = from..main.len();
    let mut passes = vec![Pass { pts: main, k: kr, who: Who::Main(start), way, ccw: f < far, run_out }];
    // Each skim: from the edge the pass before ended at, the other way.
    let mut end_hi = !near_hi;
    let mut rests = Vec::with_capacity(s);
    for (i, sk) in skims.iter().enumerate() {
        let p = sk.params(rough);
        let k = p.kerf_offset();
        let li = lay_out(loops, chains, &p).map_err(|e| named(e, i, sk))?;
        let (e, _) = edges(&li.ring, at, k, width).map_err(|e| named(e, i, sk))?;
        let (from, to) = (e.edge(end_hi), e.edge(!end_hi));
        let mut pts = vec![e.r.at(from)];
        pts.extend(e.r.walk(from, to));
        rests.push(li.rest.map(|r| sharp_note(r, k)));
        end_hi = !end_hi;
        let way = 1..pts.len();
        passes.push(Pass { pts, k, who: Who::Skim(i + 1, i + 1 == s), way, ccw: from < to, run_out: 0..0 });
    }
    // The last pass climbs back to the rough line under its own offset;
    // the tab cut crosses the gap there, one move.
    if let Some(last) = passes.last_mut() {
        last.pts.push(er.r.at(er.edge(end_hi)));
    }
    passes.push(Pass { pts: vec![er.r.at(er.edge(!end_hi))], k: kr, who: Who::TabCut, way: 0..0, ccw: false, run_out: 0..0 });
    let bridge = bridge(&er, &gr, kr, width);
    Ok(Plan { passes, foot, bridge, gap: gr.hi - gr.lo, retrace, rests })
}

/// A punch held by one tab, its rough pass and `skims` cut back and
/// forth (module head). `skims::check_passes` has judged the offsets.
pub(super) fn punch_shuttle(loops: &[Loop], chains: &[Vec<Point2>], rough: &WireParams, skims: &[WirePass]) -> Result<Toolpath, GenError> {
    // No tabs, no skims or an open run: the single pass and its refusals.
    let Some(t) = rough.tabs.as_ref().filter(|_| chains.is_empty() && !skims.is_empty()) else {
        return cut_pass(loops, chains, rough, false);
    };
    rough.door()?;
    tab_door(rough, false)?;
    let kr = rough.kerf_offset();
    let (count, width, cut_id) = tabs::door(t, kr)?;
    let s = skims.len();
    if count != 1 {
        return Err(invalid(format!(
            "a punch held by {count} tabs is stated with {s} skim pass(es) - the passes of a tabbed punch go back and forth between the two edges of one tab, and a second tab would need a cutting return over a finished surface or a tab cut early; state one tab, or remove the skims"
        )));
    }
    if let Some((i, sk)) = skims.iter().enumerate().find(|(_, sk)| sk.reverse) {
        return Err(invalid(format!(
            "skim {} (condition {}) is stated reversed on a punch held by a tab - each pass already walks the other way from the pass before, back and forth between the tab's edges; clear Reverse on that skim",
            i + 1,
            sk.condition
        )));
    }
    let Some(&at) = t.at.first() else {
        return Err(invalid("tabs are on but no tab position is stated - give each tab its place on the profile".into()));
    };
    let l = lay_out(loops, chains, rough)?;
    let pl = plan(&l, loops, chains, rough, skims, at, width)?;
    let z = rough.plane_z;
    let (mut path, marks, ways, run_out) = lay_passes(l.start, &pl.passes, &l.given, &pl.bridge, z)?;
    hold::tab_holds(&l.ring, (l.start, pl.foot), &pl.bridge, kr, at, z)?;
    // What the path says of itself.
    let start = l.start;
    let lead = dist(start, pl.foot);
    let mut said = pass_notes(rough, start, lead, false);
    let main_turn = turn(pl.passes.first().is_some_and(|p| p.ccw));
    let route = if pl.retrace {
        format!("first to the tab's nearer edge and back along its own kerf, then {main_turn} round")
    } else {
        format!("{main_turn} round")
    };
    let line = format!(
        "wire EDM: 1 tab of {width:.3} mm at X{:.3} Y{:.3} (a gap of {:.3} mm in the wire path) holds the punch through every pass; threaded at X{:.3} Y{:.3}, a straight lead of {lead:.3} mm, the main cut {route} to the tab's other edge; the wire stays threaded through every pass, back and forth between the tab's edges",
        at.x, at.y, pl.gap, start.x, start.y
    );
    if let Some(m) = said.get_mut(1) {
        *m = line;
    }
    said.extend(l.rest.map(|r| sharp_note(r, kr)));
    path.notes.extend(said);
    for (i, (sk, (p, rest))) in skims.iter().zip(pl.passes.iter().skip(1).zip(pl.rests)).enumerate() {
        let how = format!("{} from one edge of the tab to the other, the other way from the pass before", turn(p.ccw));
        say_skim(&mut path, (i, s), sk, &how, rest.into_iter().collect());
    }
    // The stretch of profile only the tab cut touches: the tab and the
    // last pass's offset past each edge, where it stopped.
    let finish = skims.last().map_or(kr, |sk| sk.params(rough).kerf_offset());
    path.notes.push(format!(
        "wire EDM: the tab cut comes last, after skim {s}, with condition {cut_id} on the rough pass's line ({kr:.4} mm from the profile) - it frees the punch, and the program ends in the kerf at the tab; a small mark stays at the tab, about {:.3} mm wide; its height depends on the last pass",
        width + 2.0 * finish
    ));
    path.notes.push(marks::note(&marks, run_out.as_ref(), &ways));
    Ok(path)
}

/// A refusal of the shuttle's own laws, with what helps.
fn helped(e: GenError, help: &str) -> GenError {
    let say = |m: String| format!("{}; {help}", m.strip_suffix("; refused").unwrap_or(&m));
    match e {
        GenError::Invalid(m) => GenError::Invalid(say(m)),
        GenError::At { msg, at } => GenError::At { msg: say(msg), at },
        e => e,
    }
}

/// The moves laid: the path, each pass's first move after the main cut
/// (the marks), the main cut's and each skim's way in moves, and the
/// main cut's run out, if it has one.
type Shuttled = (Toolpath, Vec<usize>, Vec<PassWay>, Option<PassWay>);

/// Lay `passes` after the threading point `start` as feed moves: each
/// pass judged by the kerf law at its own offset, every pass but the
/// tab cut by the tab law. Returns the path, the marks and the ways
/// and the run out ([`Shuttled`]); the tab cut is exactly one move.
fn lay_passes(start: Point2, passes: &[Pass], given: &[Point2], bridge: &[Point2; 4], z: f64) -> Result<Shuttled, GenError> {
    let mut b = PathBuilder::new(Point3::new(start.x, start.y, z));
    let mut spans = Vec::with_capacity(passes.len());
    let mut ways = Vec::with_capacity(passes.len());
    let mut run_out = None;
    for p in passes {
        let first = b.moves_len();
        // The move count before each point: a point on the cursor lays
        // no move, so the way is counted in moves, not points.
        let mut before = Vec::with_capacity(p.pts.len() + 1);
        for q in &p.pts {
            before.push(b.moves_len());
            b.push(MoveKind::Feed, Point3::new(q.x, q.y, z), None);
        }
        before.push(b.moves_len());
        spans.push(first..b.moves_len());
        let at = |i: usize| before.get(i).copied().unwrap_or(first);
        if !p.way.is_empty() {
            ways.push(PassWay { profile: at(p.way.start)..at(p.way.end), ccw: p.ccw });
        }
        if !p.run_out.is_empty() {
            run_out = Some(PassWay { profile: at(p.run_out.start)..at(p.run_out.end), ccw: !p.ccw });
        }
    }
    let path = b.finish();
    for (p, r) in passes.iter().zip(&spans) {
        let moves = path.moves.get(r.clone()).unwrap_or(&[]);
        let tab_cut = matches!(p.who, Who::TabCut);
        if moves.is_empty() || (tab_cut && moves.len() != 1) {
            return Err(invalid(format!("a pass of the punch cut back and forth lays down no cut of its own; {REGENERATE}")));
        }
        laws::kerf_moves(moves, r.start, given, p.k, z).map_err(|e| helped(e, REGENERATE))?;
        if !tab_cut {
            laws::tab_clear(moves, bridge, p.k, z, |i| p.who.say(i, moves.len()))?;
        }
    }
    Ok((path, spans.iter().skip(1).map(|r| r.start).collect(), ways, run_out))
}
