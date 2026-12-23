//! Rule `plan-match`, part three: each move of a planned deep-hole pecking hole (#4095), in order - feed or rapid, level and feed rate. The other holes are judged by their column and bottom (`matcher_holes`).
//! Provenance: clean-room, CamCraft's own read-back contract (plan of #5761); the feed of a chip-break retract is that of HEIDENHAIN 670388-24 p. 92 (behaviour only).

use camcraft_cl::cl::{Move, MoveKind};

use super::matcher::MatchOut;
use super::report::RuleId;
use super::space::{Ctx, Space};
use crate::klartext::CHIP_RETRACT_FEED;

/// One planned move of the hole, to a level in the work frame. `feed` `None`: a rapid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleStep {
    pub z: f64,
    pub feed: Option<f64>,
}

/// The moves of the deep-hole pecking hole `cycle` (index into `OpPlan::cycles`), from its first feed to its bottom.
#[derive(Clone, Debug, PartialEq)]
pub struct DeepHole {
    pub cycle: usize,
    pub steps: Vec<HoleStep>,
}

/// A post may write a feed in whole mm/min: half a step.
const FEED_TOL: f64 = 0.5 + 1e-6;
/// A move shorter than this moves nothing.
const STILL: f64 = 1e-9;

impl HoleStep {
    /// The step of a move in the work frame.
    pub(crate) fn of(m: &Move) -> Self {
        HoleStep { z: m.to.z, feed: if m.kind == MoveKind::Rapid { None } else { Some(m.feed.unwrap_or(0.0)) } }
    }
}

fn say(s: &HoleStep) -> String {
    s.feed.map_or_else(|| format!("a rapid to Z{:.3}", s.z), |f| format!("a feed to Z{:.3} at F{f:.1}", s.z))
}

/// The read move `r` (from level `from`) is the planned move `p`. A control may make the retract of a chip
/// break at its own feed where the plan has a rapid on the same path, straight up.
fn agrees(p: &HoleStep, r: &HoleStep, from: f64, tol: f64) -> bool {
    (p.z - r.z).abs() <= tol
        && match (p.feed, r.feed) {
            (None, None) => true,
            (Some(a), Some(b)) => (a - b).abs() <= FEED_TOL,
            (None, Some(b)) => r.z > from && b >= CHIP_RETRACT_FEED,
            (Some(_), None) => false,
        }
}

/// Compare every planned deep-hole pecking hole with the read moves in its column. A hole that the program
/// does not cut at all is `coverage`'s finding.
pub(crate) fn deep_match(ctx: &mut Ctx<'_>, space: &Space<'_>, out: &mut MatchOut) {
    let mut next = 0;
    for h in &space.holes {
        let Some(op) = space.op(h.op) else { continue };
        let (Some(c), Some(deep)) = (op.cycles.get(h.ci), op.deep.iter().find(|d| d.cycle == h.ci)) else { continue };
        let tol = ctx.tol;
        // The read move `i`, when it stays in the column of the hole.
        let column = |i: usize| {
            let r = ctx.trace.moves.get(i)?;
            let m = ctx.trace.mv(ctx.prog, r)?;
            let on = |p: camcraft_cl::geometry::Point3| (p.x - c.xy[0]).hypot(p.y - c.xy[1]) <= tol;
            (!r.machine_frame && !r.start_unknown && m.arc.is_none() && on(m.from) && on(m.to)).then_some((r.line, m))
        };
        let of_op = |i: usize| out.labels.get(i).is_some_and(|l| l.is_some_and(|l| l.op == h.op));
        let Some(first) = (next..ctx.trace.moves.len()).find(|&i| of_op(i) && column(i).is_some_and(|(_, m)| m.kind != MoveKind::Rapid && m.to.z < m.from.z)) else {
            ctx.work = ctx.work.saturating_add(ctx.trace.moves.len().saturating_sub(next) as u64);
            if ctx.over_work() {
                break;
            }
            continue;
        };
        let mut i = first;
        let mut from = c.r_z;
        let mut wrong = None;
        let mut line = 1;
        for (k, p) in deep.steps.iter().enumerate() {
            let read = loop {
                match column(i) {
                    Some((_, m)) if (m.to.z - m.from.z).abs() <= STILL => i += 1,
                    other => break other,
                }
            };
            let Some((l, m)) = read else {
                wrong = Some(format!("the hole ends before {}", say(p)));
                break;
            };
            (line, i) = (l, i + 1);
            let r = HoleStep::of(m);
            if (m.from.z - from).abs() > tol || !agrees(p, &r, m.from.z, tol) {
                wrong = Some(format!("move {} is {} from Z{:.3}; the plan has {} from Z{from:.3}", k + 1, say(&r), m.from.z, say(p)));
                break;
            }
            from = p.z;
        }
        if wrong.is_none()
            && let Some((l, m)) = column(i)
            && m.kind != MoveKind::Rapid
        {
            line = l;
            wrong = Some(format!("{} follows the planned bottom", say(&HoleStep::of(m))));
        }
        next = i;
        ctx.work = ctx.work.saturating_add(i.saturating_sub(first) as u64);
        if let Some(why) = wrong {
            let what = format!("deep-hole pecking: {why} ({})", op.name);
            out.findings.push(ctx.finding(RuleId::PlanMatch, line, &what));
        }
    }
}
