//! The stock that a playback starts from when setups before it cut the same
//! body: their moves cut the first block in this display field, each in the
//! frame of its own setup, and the field is turned into the next setup.
//! Display only: no check, no verdict and no post reads it, and the checks'
//! own carried body (`stock_sim::CarriedStock`) is not touched.
//! This view is not a check: it may show a little less than the checks' columns,
//! inside one cell (0.8 % of the volume after a 3D Finish), because a column keeps
//! its highest point.
//!
//! ## The laws here
//!
//! - **Turned, never sampled again.** `SdfField::turned` copies each cell under
//!   the turn's signed permutation; what is left is the turn's translation. The
//!   lattice of a field stands on the origin, so the translation is taken out
//!   beforehand: each setup is cut at an offset, chosen from the last setup back,
//!   that the turns bring to zero in the setup that plays.
//! - **A refusal shows no wrong stock.** A rotary or a turning operation before
//!   the turn, and a turn off the lattice, refuse by name; the caller then shows
//!   the checks' body without the cuts.
//! - **It ends in time.** The window waits for the worker's end, so `stop` is read
//!   between runs of moves that take a fraction of a second. After `LIMIT` the
//!   start is given up by name: the playhead stands still at the border so long.
//!
//! Provenance: our own design over the carry's re-index law (#637).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::{Clock, PlayOpPlan};
use crate::cl::Move;
use crate::field_view::build_stock;
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::{shifted_move, LatticeTurn, SdfField, SimOp, Stock};

/// The words of a start that was stopped: nobody reads them.
const STOPPED: &str = "the playback ended";

/// The words of a start that would hold the playhead too long.
pub const TOO_LONG: &str = "the cuts of the setups before take more than 10 seconds to show";

/// The longest wait at a setup border.
const LIMIT: Duration = Duration::from_secs(10);

/// A run of moves is aimed at this time: `stop` is read after each.
const RUN_TIME: Duration = Duration::from_millis(30);

/// A setup before the one that plays: its operations in its own frame, and the
/// turn that brings its body into the next setup.
#[derive(Clone, Debug)]
pub struct PlayStage {
    pub ops: Vec<PlayOpPlan>,
    pub turn: LatticeTurn,
}

fn plus(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

/// The offset of each setup's frame: a point `p` of setup `k` is cut at
/// `p + offsets[k]`. After the turn (the permutation alone) of each setup the
/// body stands in the playing setup with no offset left.
fn offsets(stages: &[PlayStage]) -> Vec<Point3> {
    let mut next = Point3::ZERO;
    let mut out: Vec<Point3> = stages
        .iter()
        .rev()
        .map(|s| {
            // `unapply` takes the shift off, then turns back: R^-1 (next + t).
            let t = s.turn.shift();
            next = s.turn.unapply(plus(next, plus(t, t)));
            next
        })
        .collect();
    out.reverse();
    out
}

/// The body that `stages` leave, in the frame of the setup after the last one.
/// `block` is the stock of the first one, in its frame.
pub(super) fn start(block: &[Triangle], stages: &[PlayStage], cell: f64, (now, stop): (Clock, &(dyn Fn() -> bool + Sync))) -> Result<Stock, String> {
    let begun = now();
    let at = offsets(stages);
    let first = at.first().copied().unwrap_or(Point3::ZERO);
    let block: Vec<Triangle> = block.iter().map(|t| Triangle::new(plus(t.a, first), plus(t.b, first), plus(t.c, first))).collect();
    let mut stock = build_stock(&block, cell)?;
    for (stage, offset) in stages.iter().zip(at) {
        if let Some(op) = stage.ops.iter().find(|op| op.rotary.is_some() || op.lathe.is_some()) {
            return Err(format!("the view does not carry the cuts of {} into another setup", op.name));
        }
        let back = Point3::ZERO - offset;
        let ops: Vec<PlayOpPlan> = stage.ops.iter().map(|op| PlayOpPlan { moves: op.moves.iter().map(|m| shifted_move(m, back)).collect::<Vec<Move>>(), ..op.clone() }).collect();
        let Stock::Field(mut field) = stock else { return Err("the view cut no field".into()) };
        field.set_dirty_tracking(false);
        cut_all(&mut field, &ops, &|| {
            if stop() {
                return Err(STOPPED.into());
            }
            if now().saturating_sub(begun) > LIMIT { Err(TOO_LONG.into()) } else { Ok(now()) }
        })?;
        let mut turned = field.turned(&stage.turn).0;
        turned.set_dirty_tracking(true);
        stock = Stock::Field(turned);
    }
    Ok(stock)
}

/// Cut `ops` into `field`, tile by tile on the threads of this computer. The
/// result does not depend on their number (`field_tiles`). `go` gives the time,
/// or the reason to end.
fn cut_all(field: &mut SdfField, ops: &[PlayOpPlan], go: &(dyn Fn() -> Result<Duration, String> + Sync)) -> Result<(), String> {
    let threads = threads();
    // More tiles than threads: the tools do not work in each tile as long.
    let tiles = field.tiles(threads.saturating_mul(6));
    let next = AtomicUsize::new(0);
    let whole = &*field;
    let work = || -> Result<Vec<(usize, SdfField)>, String> {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(tile) = tiles.get(i) else { return Ok(done) };
            let mut part = Stock::Field(whole.in_tile(*tile));
            for op in ops {
                cut_op(&mut part, op, go)?;
            }
            if let Stock::Field(part) = part {
                done.push((i, part));
            }
        }
    };
    let parts: Vec<Result<Vec<(usize, SdfField)>, String>> = if threads < 2 {
        vec![work()]
    } else {
        std::thread::scope(|scope| {
            let running: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
            running.into_iter().map(|t| t.join().unwrap_or_else(|_| Err("a cutting thread stopped (a bug; please report it)".into()))).collect()
        })
    };
    for part in parts {
        for (i, part) in part? {
            if let Some(tile) = tiles.get(i) {
                field.join_tile(*tile, part);
            }
        }
    }
    Ok(())
}

/// All cores but one: the window needs that one. One in the browser, which has
/// no threads.
fn threads() -> usize {
    if cfg!(target_arch = "wasm32") {
        return 1;
    }
    std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, 16)
}

/// The moves of `op`, in runs that each take about `RUN_TIME`.
fn cut_op(stock: &mut Stock, op: &PlayOpPlan, go: &(dyn Fn() -> Result<Duration, String> + Sync)) -> Result<(), String> {
    let (mut at, mut run) = (0usize, 16usize);
    let mut from = go()?;
    while at < op.moves.len() {
        let to = at.saturating_add(run).min(op.moves.len());
        let moves = op.moves.get(at..to).unwrap_or_default();
        let sim = [SimOp { moves, radius: op.radius, ball: op.ball, cone: op.cone, corner: op.corner }];
        let cut = match &op.undercut {
            Some((cutter, neck_len)) => stock.simulate_undercut(moves, cutter, *neck_len),
            None if op.drill => stock.simulate_drill_display(&sim),
            None => stock.simulate_display(&sim),
        };
        cut.map_err(|e| format!("playback could not cut {}: {e}", op.name))?;
        at = to;
        let now = go()?;
        run = if now.saturating_sub(from) < RUN_TIME { run.saturating_mul(2) } else { (run / 2).max(1) };
        from = now;
    }
    Ok(())
}

#[cfg(test)]
#[path = "play_carry_tests.rs"]
mod tests;
