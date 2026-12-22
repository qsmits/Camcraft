//! Wire EDM: a punch held by one tab, its passes cut back and forth
//! (#538 x #539, flow slice 53c-1). The punch is the product, so the
//! tab must hold it until every pass has cut its profile; the wire is
//! threaded once and never cut between passes.
//!
//! - The main cut: a straight lead from the start hole to the nearest
//!   point of the stretch between the tab's two edges on the rough
//!   ring; if that point is not an edge, the cut runs first to the
//!   nearer edge and back along its own kerf, then round to the far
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
//! Laws: the kerf law per pass at that pass's own offset, and the tab
//! law (`laws::tab_clear`): no move before the tab cut brings its kerf
//! onto the tab's bridge. Two or more tabs, or a skim stated reversed,
//! are refused by name.
//!
//! Provenance: general wire EDM practice as the public literature that
//! umbrella #290 cites describes it - a tab holds the part that stays
//! until a separate cut-off; skims follow at decreasing offsets - read
//! through the owner's sketch of 22 Dec (passes back and forth from one
//! tab) and plain 2D arc-length geometry. Our own code; no vendor post,
//! control manual or CAM product behaviour was consulted.

use super::laws::{self, sharp_note};
use super::plan::{lay_out, named, tab_door, PlanSplit};
use super::ring::dist;
use super::skims::{say_skim, WirePass};
use super::tabs::{self, Gap, HOME_TOL, MIN_RUN};
use super::{cut_pass, invalid, pass_notes, WireParams, MIN_LEAD, PATH_TOL};
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Loop, Point2};
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::sheet::arclen::ArcRing;

/// How the note of the pass marks starts; the marks follow it as
/// "58 (skim 1), 64 (skim 2), 71 (the tab cut)" - each the 0-based
/// index of a pass's first move (#538 x #539, flow slice 53c).
pub const PASS_NOTE: &str = "wire EDM: back and forth from one tab - passes begin at move ";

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
    fn say(self, i: usize, n: usize) -> String {
        match self {
            Who::Main(s) if i == 0 => format!("the lead from the start hole at X{:.3} Y{:.3}", s.x, s.y),
            Who::Main(_) => format!("move {i} of the main cut"),
            Who::Skim(j, _) if i == 0 => format!("the connector into skim {j}"),
            Who::Skim(_, true) if i + 1 == n => "the connector into the tab cut".into(),
            Who::Skim(j, _) => format!("move {i} of skim {j}"),
            Who::TabCut => "the tab cut".into(),
        }
    }
}

/// One pass: its points after the pass before, its offset, who it is.
struct Pass {
    pts: Vec<Point2>,
    k: f64,
    who: Who,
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

fn turn(from: f64, to: f64) -> &'static str {
    if from < to {
        "counter-clockwise"
    } else {
        "clockwise"
    }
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
    let near_hi = f - er.a <= er.b - f;
    let (near, far) = (er.edge(near_hi), er.edge(!near_hi));
    let retrace = (f - near).abs() >= MIN_RUN;
    let mut main = vec![foot];
    if retrace {
        main.extend(er.r.walk(f, near));
        main.extend(er.r.walk(near, f));
    }
    main.extend(er.r.walk(f, far));
    let main_turn = turn(f, far);
    let mut passes = vec![Pass { pts: main, k: kr, who: Who::Main(start) }];
    // Each skim: from the edge the pass before ended at, the other way.
    let mut end_hi = !near_hi;
    let mut hows = Vec::with_capacity(s);
    let mut rests = Vec::with_capacity(s);
    for (i, sk) in skims.iter().enumerate() {
        let p = sk.params(rough);
        let k = p.kerf_offset();
        let li = lay_out(loops, chains, &p).map_err(|e| named(e, i, sk))?;
        let (e, _) = edges(&li.ring, at, k, width).map_err(|e| named(e, i, sk))?;
        let (from, to) = (e.edge(end_hi), e.edge(!end_hi));
        let mut pts = vec![e.r.at(from)];
        pts.extend(e.r.walk(from, to));
        hows.push(turn(from, to));
        rests.push(li.rest.map(|r| sharp_note(r, k)));
        end_hi = !end_hi;
        passes.push(Pass { pts, k, who: Who::Skim(i + 1, i + 1 == s) });
    }
    // The last pass climbs back to the rough line under its own offset;
    // the tab cut crosses the gap there, one move.
    if let Some(last) = passes.last_mut() {
        last.pts.push(er.r.at(er.edge(end_hi)));
    }
    passes.push(Pass { pts: vec![er.r.at(er.edge(!end_hi))], k: kr, who: Who::TabCut });
    let (mut path, marks) = lay_passes(start, &passes, &l.given, &bridge(&er, &gr, kr, width), rough.plane_z)?;
    // What the path says of itself.
    let lead = dist(start, foot);
    let mut said = pass_notes(rough, start, lead, false);
    let route = if retrace {
        format!("first to the tab's nearer edge and back along its own kerf, then {main_turn} round")
    } else {
        format!("{main_turn} round")
    };
    let line = format!(
        "wire EDM: 1 tab of {width:.3} mm at X{:.3} Y{:.3} (a gap of {:.3} mm in the wire path) holds the punch through every pass; threaded at X{:.3} Y{:.3}, a straight lead of {lead:.3} mm, the main cut {route} to the tab's other edge; the wire stays threaded through every pass, back and forth between the tab's edges",
        at.x,
        at.y,
        gr.hi - gr.lo,
        start.x,
        start.y
    );
    if let Some(m) = said.get_mut(1) {
        *m = line;
    }
    said.extend(l.rest.map(|r| sharp_note(r, kr)));
    path.notes.extend(said);
    for (i, (sk, (how, rest))) in skims.iter().zip(hows.into_iter().zip(rests)).enumerate() {
        let how = format!("{how} from one edge of the tab to the other, the other way from the pass before");
        say_skim(&mut path, (i, s), sk, &how, rest.into_iter().collect());
    }
    let finish = skims.last().map_or(kr, |sk| sk.params(rough).kerf_offset());
    path.notes.push(format!(
        "wire EDM: the tab cut comes last, after skim {s}, with condition {cut_id} on the rough pass's line ({kr:.4} mm from the profile) - it frees the punch, and the program ends in the kerf at the tab; the tab keeps a witness {:.4} mm proud of the finished profile ({finish:.4} mm)",
        kr - finish
    ));
    let n = marks.len();
    let said: Vec<String> = marks
        .iter()
        .enumerate()
        .map(|(j, m)| if j + 1 == n { format!("{m} (the tab cut)") } else { format!("{m} (skim {})", j + 1) })
        .collect();
    path.notes.push(format!("{PASS_NOTE}{}", said.join(", ")));
    Ok(path)
}

/// Lay `passes` after the threading point `start` as feed moves: each
/// pass judged by the kerf law at its own offset, every pass but the
/// tab cut by the tab law. Returns the path and each pass's first move
/// after the main cut (the marks); the tab cut is exactly one move.
fn lay_passes(start: Point2, passes: &[Pass], given: &[Point2], bridge: &[Point2; 4], z: f64) -> Result<(Toolpath, Vec<usize>), GenError> {
    let mut b = PathBuilder::new(Point3::new(start.x, start.y, z));
    let mut spans = Vec::with_capacity(passes.len());
    for p in passes {
        let first = b.moves_len();
        for q in &p.pts {
            b.push(MoveKind::Feed, Point3::new(q.x, q.y, z), None);
        }
        spans.push(first..b.moves_len());
    }
    let path = b.finish();
    for (p, r) in passes.iter().zip(&spans) {
        let moves = path.moves.get(r.clone()).unwrap_or(&[]);
        let tab_cut = matches!(p.who, Who::TabCut);
        if moves.is_empty() || (tab_cut && moves.len() != 1) {
            return Err(invalid("a pass of the punch cut back and forth lays down no cut of its own - refused".into()));
        }
        laws::kerf_moves(moves, r.start, given, p.k, z)?;
        if !tab_cut {
            laws::tab_clear(moves, bridge, p.k, z, |i| p.who.say(i, moves.len()))?;
        }
    }
    Ok((path, spans.iter().skip(1).map(|r| r.start).collect()))
}

/// The pass marks of a punch cut back and forth: the numbers of the
/// one [`PASS_NOTE`] on `path`, each labelled in order (skim 1, skim 2,
/// ..., the tab cut). No note, two notes, or any label or number out of
/// that form reads `None`.
#[must_use]
pub(super) fn marks(path: &Toolpath) -> Option<Vec<usize>> {
    let mut found = path.notes.iter().filter_map(|n| n.strip_prefix(PASS_NOTE));
    let body = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let parts: Vec<&str> = body.split(", ").collect();
    let n = parts.len();
    parts
        .iter()
        .enumerate()
        .map(|(j, part)| {
            let (num, label) = part.split_once(' ')?;
            let want = if j + 1 == n { "(the tab cut)".to_owned() } else { format!("(skim {})", j + 1) };
            if label != want || !num.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            num.parse::<usize>().ok()
        })
        .collect()
}

/// [`super::plan_split`] of a punch with `skims` skims: one tab;
/// exactly `skims + 1` marks, strictly increasing, the first past the
/// main cut's lead, the last on the path's last move (the tab cut is
/// one move); no move after the lead returns to the threading point.
pub(super) fn split(path: &Toolpath, start: Point2, tabs: usize, skims: usize) -> Option<PlanSplit> {
    if tabs != 1 {
        return None;
    }
    let m = marks(path)?;
    let last = path.moves.len().checked_sub(1)?;
    if m.len() != skims.checked_add(1)? || *m.first()? == 0 || *m.last()? != last || m.windows(2).any(|w| w[0] >= w[1]) {
        return None;
    }
    if path.moves.iter().skip(1).any(|v| (v.to.x - start.x).hypot(v.to.y - start.y) <= HOME_TOL) {
        return None;
    }
    Some(PlanSplit { cutoff: last..path.moves.len(), skims: m.windows(2).map(|w| w[0]..w[1]).collect() })
}
