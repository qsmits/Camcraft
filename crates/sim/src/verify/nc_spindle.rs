//! Feeds, plunges and arcs judged against the stock still standing (#7966).
//! Provenance: the column probe of the rapid check in this module. A hit
//! is a move whose flute meets stock that the earlier moves have not cut.
//! A move that a widened probe cannot prove clear is named: the grid
//! cannot tell a cut thinner than its cell from a touch.

use super::{
    Cutter, PROGRAM_STATIONS, RapidProbe, RapidStockOut, StationBudget, StockRapidSection, cut,
    first_non_upright, rapid_probe,
};
use crate::cl::{Move, MoveKind};
use crate::stock_sim::{Dexel, POSED_REFUSAL, StockError, check_ops};
use crate::verify::Warning;

/// What a watched feed, plunge or arc does to the standing stock.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Watched {
    Clear,
    /// A column inside the shrunk footprint of the rapid law stands over the tip: a cut.
    Hit,
    /// A column that the cutter can reach stands over the tip, and none proves a cut.
    Near,
    /// The move has more stations than one probe reads.
    TooLong,
    /// The program's station budget is spent.
    Spent,
}

/// The rapid law's probe proves a cut. It reads the columns whose centres are inside the
/// footprint less the tolerance, so a clear answer does not prove no cut. A flat cutter
/// 1.5 cells wider reads each column that the true footprint can overlap between two
/// stations (half a cell diagonal, plus half a station step): clear there is clear.
fn watched_probe(dex: &Dexel, m: &Move, cutter: &Cutter, tol: f64, z_tol: f64, budget: &mut StationBudget) -> Watched {
    let named = |probe: RapidProbe, left: usize, clear: Watched, hit: Watched| match probe {
        RapidProbe::Clear => clear,
        RapidProbe::Hit => hit,
        RapidProbe::NotJudged if left == 0 => Watched::Spent,
        RapidProbe::NotJudged => Watched::TooLong,
    };
    let sure = rapid_probe(dex, m, cutter, tol, z_tol, budget);
    if sure != RapidProbe::Clear {
        return named(sure, budget.left, Watched::Clear, Watched::Hit);
    }
    let wide = Cutter {
        radius: cutter.radius + 1.5 * dex.cell,
        corner_r: 0.0,
        tip_angle: 0.0,
        body: None,
        neck: None,
        undercut: None,
        pilot: None,
        ..*cutter
    };
    let near = rapid_probe(dex, m, &wide, 0.0, z_tol, budget);
    named(near, budget.left, Watched::Clear, Watched::Near)
}

pub(super) fn check(
    dex: &mut Dexel,
    sections: &[StockRapidSection<'_>],
    tol: f64,
    z_tol: f64,
) -> Result<RapidStockOut, StockError> {
    let ops: Vec<_> = sections.iter().map(|s| s.op).collect();
    check_ops(&ops)?;
    for (i, op) in ops.iter().enumerate() {
        if let Some(k) = first_non_upright(op.moves) {
            return Err(StockError::Invalid(format!(
                "op {i} move {k}: {POSED_REFUSAL}"
            )));
        }
    }

    let chord_tol = (dex.cell * 0.25).max(1e-9);
    let mut budget = StationBudget {
        left: PROGRAM_STATIONS,
        spent: false,
    };
    // The watched feeds of the whole program share one budget of the same size (#6030).
    // It is not the rapids' budget: a stopped spindle does not change a rapid verdict.
    let mut watch = StationBudget {
        left: PROGRAM_STATIONS,
        spent: false,
    };
    let mut out = RapidStockOut {
        warnings: Vec::new(),
        spindle_hits: Vec::new(),
        spindle_unjudged: Vec::new(),
        spindle_near: Vec::new(),
        spindle_spent: None,
    };
    for (sec_idx, section) in sections.iter().enumerate() {
        let moves = section.op.moves;
        let mut pending_start = 0usize;
        let mut warns = Vec::new();
        for (i, m) in moves.iter().enumerate() {
            if m.kind != MoveKind::Rapid {
                if !section.watch_spindle || watch.spent {
                    continue;
                }
                let mut probe = watched_probe(dex, m, &section.cutter, tol, z_tol, &mut watch);
                // Cutting only lowers the grid: a move clear before the pending cuts is
                // clear after them. Any other answer is read again on the exact grid.
                if !matches!(probe, Watched::Clear | Watched::Spent) && pending_start < i {
                    cut(dex, section, &moves[pending_start..i], chord_tol);
                    pending_start = i;
                    probe = watched_probe(dex, m, &section.cutter, tol, z_tol, &mut watch);
                }
                match probe {
                    Watched::Clear => {}
                    Watched::Hit => out.spindle_hits.push((sec_idx, i)),
                    Watched::Near => out.spindle_near.push((sec_idx, i)),
                    Watched::TooLong => out.spindle_unjudged.push((sec_idx, i)),
                    Watched::Spent => {}
                }
                if watch.left == 0 || probe == Watched::Spent {
                    watch.spent = true;
                    // A hit on the last station is judged: the moves after it are not.
                    let first = if probe == Watched::Spent { Some((sec_idx, i)) } else { next_watched(sections, sec_idx, i) };
                    out.spindle_spent = first;
                }
                continue;
            }
            if budget.spent {
                warns.push(Warning::RapidNotJudged { at: i });
                continue;
            }
            let mut probe = rapid_probe(dex, m, &section.cutter, tol, z_tol, &mut budget);
            if probe == RapidProbe::Hit && pending_start < i {
                cut(dex, section, &moves[pending_start..i], chord_tol);
                pending_start = i + 1;
                probe = rapid_probe(dex, m, &section.cutter, tol, z_tol, &mut budget);
            } else if pending_start == i {
                pending_start = i + 1;
            }
            match probe {
                RapidProbe::Clear => {}
                RapidProbe::Hit => warns.push(Warning::RapidInStock { at: i }),
                RapidProbe::NotJudged => warns.push(Warning::RapidNotJudged { at: i }),
            }
            if budget.left == 0 || probe == RapidProbe::NotJudged {
                budget.spent = true;
            }
        }
        if pending_start < moves.len() {
            cut(dex, section, &moves[pending_start..], chord_tol);
        }
        if !warns.is_empty() {
            out.warnings.push((sec_idx, warns));
        }
    }
    Ok(out)
}

/// The first watched feed, plunge or arc after move `at` of section `sec`.
fn next_watched(sections: &[StockRapidSection<'_>], sec: usize, at: usize) -> Option<(usize, usize)> {
    sections.iter().enumerate().skip(sec).filter(|(_, s)| s.watch_spindle).find_map(|(k, s)| {
        let from = if k == sec { at + 1 } else { 0 };
        s.op.moves.iter().enumerate().skip(from).find(|(_, m)| m.kind != MoveKind::Rapid).map(|(i, _)| (k, i))
    })
}

#[cfg(test)]
#[path = "nc_spindle_tests.rs"]
mod tests;
