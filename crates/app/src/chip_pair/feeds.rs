//! #8143: which feeds an operation writes as F, for the chip check. The
//! generators write more than one number: the pass feed, the feed straight
//! down, the ramp and helix entry feed, and an override for a finish or a
//! boundary pass. A Drill writes only its plunge feed (each cycle of
//! `camcraft_motion::drilling` feeds at it); its `feed` field is not posted.
//!
//! The match in [`posted`] names every kind and has no wildcard arm: a new
//! kind does not compile until it states its feeds here. The table for the
//! reader is in `docs/decisions/8143-stock-material.md`.
//!
//! Not listed, because the move cuts nothing: the return feed of the
//! trochoidal kinds (over the slot's own cut floor) and the retract feed
//! (straight up). Provenance: our own reading of our own generators.

use crate::drilling::CycleChoice;
use crate::links::Links;
use crate::operation::OpParams;

/// How a feed meets the material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// A side pass: the operation's own radial width can thin the chip.
    Pass,
    /// Straight down, or a ramp, a helix and the cut out of it: the tool can
    /// stand in material at its full width, so no chip thinning is allowed.
    Full,
}

/// One feed that the operation can post, mm/min.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostedFeed {
    pub feed: f64,
    /// The row that states it, in the words of the operation page.
    pub what: &'static str,
    pub cut: Cut,
    /// `true`: the kind always posts it. `false`: only some paths do (an
    /// entry that a job does not need), so a generated path decides.
    pub always: bool,
}

const fn pass(feed: f64, what: &'static str) -> PostedFeed {
    PostedFeed { feed, what, cut: Cut::Pass, always: true }
}

const fn full(feed: f64, what: &'static str) -> PostedFeed {
    PostedFeed { feed, what, cut: Cut::Full, always: false }
}

/// The two feeds of a kind with no level links.
fn pair(feed: f64, plunge: f64) -> Vec<PostedFeed> {
    vec![pass(feed, "feed"), full(plunge, "plunge feed")]
}

/// The feeds of a level ladder: its links can state an entry feed of their own
/// (`Approach::plunge`, `descent_feed`, `lead_feed` - the generators' own calls).
fn ladder(feed: f64, plunge: f64, links: &Links) -> Vec<PostedFeed> {
    let a = &links.approach;
    let mut out = pair(feed, plunge);
    if a.plunge_feed > 0.0 {
        out.push(full(a.plunge(plunge), "entry plunge feed"));
    }
    out.push(full(a.descent_feed(feed), "ramp entry feed"));
    out.push(full(a.lead_feed(feed), "lead-in feed"));
    out
}

/// Every feed that `p` can write as F on a move that cuts, for the milling
/// kinds and the Drill. Empty for a kind that no milling or drill table
/// speaks for (the reason stands at its arm).
#[must_use]
pub fn posted(p: &OpParams) -> Vec<PostedFeed> {
    match p {
        OpParams::Drill { plunge_feed, cycle, .. } => match cycle {
            // A tapping cycle feeds at pitch x speed, by construction.
            CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::ChipBreakTap => Vec::new(),
            _ => vec![PostedFeed { always: true, ..full(*plunge_feed, "plunge feed") }],
        },
        OpParams::Contour { feed, plunge_feed, links, finish, finish_feed, .. } => {
            let mut out = ladder(*feed, *plunge_feed, links);
            if let (Some(_), Some(f)) = (finish, finish_feed) {
                out.push(pass(*f, "finish feed"));
            }
            out
        }
        OpParams::Pocket { feed, plunge_feed, links, .. }
        | OpParams::Adaptive2D { feed, plunge_feed, links, .. }
        | OpParams::Offset2D { feed, plunge_feed, links, .. }
        | OpParams::Circular { feed, plunge_feed, links, .. }
        | OpParams::Slot { feed, plunge_feed, links, .. }
        | OpParams::Bore { feed, plunge_feed, links, .. }
        | OpParams::Pocket3D { feed, plunge_feed, links, .. }
        | OpParams::RotaryOffset { feed, plunge_feed, links, .. }
        | OpParams::MultiAxisRough { feed, plunge_feed, links, .. } => ladder(*feed, *plunge_feed, links),
        OpParams::Finish3D { feed, plunge_feed, boundary_pass, boundary_feed, .. } => {
            let mut out = pair(*feed, *plunge_feed);
            if let (true, Some(f)) = (*boundary_pass, boundary_feed) {
                out.push(pass(*f, "boundary feed"));
            }
            out
        }
        OpParams::Face { feed, plunge_feed, .. }
        | OpParams::Engrave { feed, plunge_feed, .. }
        | OpParams::VCarve { feed, plunge_feed, .. }
        | OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Trace { feed, plunge_feed, .. }
        | OpParams::TrochoidalSlot { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. } => pair(*feed, *plunge_feed),
        // Thread mills and undercut cutters: no chip-load table speaks for them
        // (`feed_rating` judges a thread mill against its own row, #2598).
        OpParams::Thread { .. } | OpParams::SlotUndercut(_) => Vec::new(),
        // Turning: the feed is per revolution of the work, another table.
        OpParams::Facing { .. }
        | OpParams::ProfileRough { .. }
        | OpParams::ProfileFinish { .. }
        | OpParams::GrooveRough { .. }
        | OpParams::GrooveFinish { .. }
        | OpParams::Part { .. }
        | OpParams::Threading { .. }
        | OpParams::Chamfering { .. }
        | OpParams::TaperTurning { .. }
        | OpParams::MultiPassTurning { .. }
        | OpParams::FormTurning { .. }
        | OpParams::BoringTurning { .. } => Vec::new(),
        // No spindle cuts a chip here.
        OpParams::Probe { .. }
        | OpParams::PlasmaProfile(_)
        | OpParams::WaterjetProfile(_)
        | OpParams::LaserProfile(_)
        | OpParams::CenterPunch(_)
        | OpParams::WireContour(_)
        | OpParams::SinkerBurn(_)
        | OpParams::SinkerSideBurn(_) => Vec::new(),
    }
}

/// [`posted`] of a generated operation: a feed that only some paths post
/// counts where a move of `path` runs at it. No path yet: every feed counts.
#[must_use]
pub fn posted_on(p: &OpParams, path: Option<&crate::cl::Toolpath>) -> Vec<PostedFeed> {
    let mut out = posted(p);
    if let Some(path) = path.filter(|t| !t.moves.is_empty()) {
        let (kept, dropped): (Vec<_>, Vec<_>) = out.into_iter().partition(|f| f.always || on_its_moves(f, &path.moves));
        out = kept;
        // A number that the path runs on another move than its row names stays
        // judged by that row, unless a kept row states the same number.
        for f in dropped {
            let runs = path.moves.iter().any(|m| m.feed.is_some_and(|v| (v - f.feed).abs() < 1e-6));
            if runs && !out.iter().any(|k| (k.feed - f.feed).abs() < 1e-6) {
                out.push(f);
            }
        }
    }
    out
}

/// Does `path` run `f` on a move of the kind its row names (#8151 v7, S2)?
/// Down is along the tool's axis: in a tilted operation the plunge can lie
/// level in world Z. A ramp entry is a cut that falls while it travels
/// sideways (a ramp, a helix); a plunge feed counts on any cut that falls at it (straight down,
/// or a trochoidal slope at the plunge feed); a lead-in is the first feed
/// move after the tool came down - a ramp, a plunge, a predrill dive or a
/// rapid to a linked level. The number alone matched an unstated ramp feed (it equals the
/// pass feed) on a path with no ramp at all.
fn on_its_moves(f: &PostedFeed, moves: &[crate::cl::Move]) -> bool {
    use crate::cl::MoveKind;
    let at = |m: &crate::cl::Move| m.feed.is_some_and(|v| (v - f.feed).abs() < 1e-6);
    // The travel along the tool's own axis (world Z where the move states
    // none), and square to it: a tilted tool falls along its axis.
    let split = |m: &crate::cl::Move| {
        let a = m.axis.unwrap_or([0.0, 0.0, 1.0]);
        let d = [m.to.x - m.from.x, m.to.y - m.from.y, m.to.z - m.from.z];
        let along = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
        let side = [d[0] - along * a[0], d[1] - along * a[1], d[2] - along * a[2]];
        (along, side[0].hypot(side[1]).hypot(side[2]))
    };
    let falls = |m: &crate::cl::Move| split(m).0 < -1e-9;
    let travels = |m: &crate::cl::Move| m.arc.is_some() || split(m).1 > 1e-6;
    let ramp = |m: &crate::cl::Move| m.kind != MoveKind::Rapid && falls(m) && travels(m);
    // A move the generator calls a plunge is one whatever its direction: a
    // Rotary Contour enters square to its tool axis, from the bar's end.
    let plunge = |m: &crate::cl::Move| m.kind == MoveKind::Plunge || (m.kind != MoveKind::Rapid && falls(m));
    match f.what {
        "plunge feed" | "entry plunge feed" => moves.iter().any(|m| plunge(m) && at(m)),
        "ramp entry feed" => moves.iter().any(|m| ramp(m) && at(m)),
        "lead-in feed" => moves.windows(2).any(|w| (falls(&w[0]) || plunge(&w[0])) && w[1].kind == MoveKind::Feed && at(&w[1])),
        _ => moves.iter().any(at),
    }
}

/// The feeds of moves that cut nothing: a trochoidal return over the slot's
/// own cut floor, and a lift straight up.
fn idle(p: &OpParams) -> [Option<f64>; 2] {
    let back = match p {
        OpParams::TrochoidalSlot { return_feed, .. } => Some(*return_feed),
        OpParams::Adaptive2D { troch, .. } => troch.return_feed,
        _ => None,
    };
    [back, p.links().and_then(|l| l.approach.retract_feed)]
}

/// The feeds on the feed moves of `path` that the table of [`posted`] does not
/// know: a generator that writes another number than the check reads. The
/// suites that generate each kind assert that this is empty. A ladder can run
/// a pass slower than its feed (a corner, a thin wall, the engagement limit),
/// never faster, so there a number under the pass feed is known.
#[must_use]
pub fn unlisted(p: &OpParams, path: &crate::cl::Toolpath) -> Vec<f64> {
    let known = posted(p);
    if known.is_empty() {
        return Vec::new();
    }
    let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let slowed = if p.links().is_some() { known[0].feed } else { 0.0 };
    let mut out: Vec<f64> = Vec::new();
    for v in path.moves.iter().filter_map(|m| m.feed) {
        let listed = known.iter().any(|f| same(f.feed, v)) || idle(p).into_iter().flatten().any(|f| same(f, v)) || v < slowed;
        if !listed && !out.iter().any(|o| same(*o, v)) {
            out.push(v);
        }
    }
    out
}

/// The feeds on the feed moves of `path` that no row judged on this path
/// (`posted_on`) covers: a gap between what the program runs and what the
/// check reads. A ladder may run slower than its pass feed (never faster),
/// and the idle moves cut nothing; but a number that a DROPPED row states
/// (a row of `posted` that `posted_on` left out) is a gap at any speed. The pins of S2 (#8151 v7) assert that
/// every feed move belongs to a judged row.
#[must_use]
pub fn unjudged(p: &OpParams, path: &crate::cl::Toolpath) -> Vec<f64> {
    let all = posted(p);
    if all.is_empty() {
        return Vec::new();
    }
    let judged = posted_on(p, Some(path));
    let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let slowed = if p.links().is_some() { all[0].feed } else { 0.0 };
    let mut out: Vec<f64> = Vec::new();
    for v in path.moves.iter().filter_map(|m| m.feed) {
        let dropped = all.iter().any(|f| same(f.feed, v));
        let covered = judged.iter().any(|f| same(f.feed, v)) || idle(p).into_iter().flatten().any(|f| same(f, v)) || (v < slowed && !dropped);
        if !covered && !out.iter().any(|o| same(*o, v)) {
            out.push(v);
        }
    }
    out
}
