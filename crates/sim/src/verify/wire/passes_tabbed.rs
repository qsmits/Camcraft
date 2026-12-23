//! The wire laws' pass ranges of a tabbed cut (#539, with skims #538,
//! flow slice 53b). The path returns to its threading point once per
//! tabbed run and once per tab, so the return-count split of `passes`
//! cannot tell its passes apart; the caller reads them from the
//! generator's own count law and hands them over as move ranges. Here
//! they become passes, each at its own kerf offset: the main cut and
//! the tab cut-off at the rough pass's, each skim at its own.
//!
//! A die's skims are full laps after the tab cut-off (the slug is out
//! before them), so the hold law's prefix - everything before the
//! cut-off - is the main cut alone. A punch held by one tab (flow slice
//! 53c-2) cuts its passes back and forth between the tab's edges: the
//! main cut, each skim (its connector from the pass before is its first
//! move), the tab cut last; the hold law runs after every pass
//! ([`TabbedCut::holds`]).
//! Provenance: public wire EDM practice (tabs hold the piece that stays
//! until a separate cut-off; skims follow at decreasing offsets); our
//! own code.

use std::ops::Range;

use super::passes::Pass;
use super::CutSide;

/// Where a tabbed cut's passes lie in its path's moves (0-based move
/// indices). The main cut is every move before the first range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabbedCut {
    /// The tab cut-off's moves.
    pub cutoff: Range<usize>,
    /// Each skim's moves, in cut order.
    pub skims: Vec<Range<usize>>,
}

impl TabbedCut {
    /// A tabbed cut without skims whose cut-off begins at move `from`
    /// and runs to the end of a path of `moves` moves.
    #[must_use]
    pub fn cutoff_only(from: usize, moves: usize) -> Self {
        Self { cutoff: from..moves, skims: Vec::new() }
    }

    /// Where the tabs must still hold, as (moves cut, pass: 0 the main
    /// cut, `j` skim `j`): a punch cut back and forth after each pass
    /// before the tab cut, its connectors included; any other tabbed cut
    /// before its cut-off.
    pub(super) fn holds(&self, side: CutSide) -> Vec<(usize, usize)> {
        match self.skims.first() {
            Some(first) if side == CutSide::Punch => std::iter::once((first.start, 0)).chain(self.skims.iter().enumerate().map(|(j, r)| (r.end, j + 1))).collect(),
            _ => vec![(self.cutoff.start, 0)],
        }
    }
}

/// The passes of a tabbed cut on `side` over a path of `moves` moves:
/// the main cut and the cut-off at `k`, each skim at its own offset in
/// `skims` (cut order). Pass `first..=last` are wire vertices, and move
/// `i` runs from vertex `i` to vertex `i + 1` (a tabbed path holds no
/// arcs).
///
/// # Errors
/// An open run with skims, a skim count that is not the path's (R8 on
/// a punch), a skim offset that is not a positive number, or ranges
/// that do not tile the path in the side's order (a die: main, cut-off,
/// skims; a punch: main, skims, the tab cut) - the passes cannot then be
/// read, so nothing is judged at a guess.
pub(super) fn split(moves: usize, k: f64, skims: &[f64], cut: &TabbedCut, side: CutSide) -> Result<Vec<Pass>, String> {
    let regen = |why: &str| Err(format!("{why} - regenerate it"));
    let punch = side == CutSide::Punch && !skims.is_empty();
    if !skims.is_empty() && !punch && side != CutSide::Die {
        return Err(format!("a tabbed {} cut states {} skim pass(es) - skims are planned with tabs on a die or a punch only", side.word(), skims.len()));
    }
    if cut.skims.len() != skims.len() {
        return regen(&if punch {
            format!("the path holds {} pass mark(s) of a punch cut back and forth, and the cut states {} skim pass(es) and a tab cut", cut.skims.len() + 1, skims.len())
        } else {
            format!("the path holds {} skim pass(es) after its tab cut-off, and the cut states {}", cut.skims.len(), skims.len())
        });
    }
    if let Some(bad) = skims.iter().find(|s| !(s.is_finite() && **s > 0.0)) {
        return Err(format!("a skim's kerf offset {bad} is not a positive number"));
    }
    let skim_passes = cut.skims.iter().zip(skims).map(|(r, &sk)| Pass { first: r.start, last: r.end, k: sk });
    let off = Pass { first: cut.cutoff.start, last: cut.cutoff.end, k };
    // Cut order on a die: the main cut, the cut-off, then each skim; on
    // a punch: the main cut, each skim, the tab cut last.
    let main_end = if punch { cut.skims.first().map_or(cut.cutoff.start, |r| r.start) } else { cut.cutoff.start };
    let mut out = vec![Pass { first: 0, last: main_end, k }];
    if punch {
        out.extend(skim_passes);
        out.push(off);
    } else {
        out.push(off);
        out.extend(skim_passes);
    }
    if main_end == 0 {
        return regen(if punch { "the first skim begins at the path's first move, leaving no main cut" } else { "the tab cut-off begins at the path's first move, leaving no main cut" });
    }
    let tiles = out.windows(2).all(|w| w[0].last == w[1].first) && out.iter().all(|p| p.first < p.last);
    if !tiles || out.last().map(|p| p.last) != Some(moves) {
        return regen(if punch { "the skims and the tab cut do not follow the main cut in order to the path's end" } else { "the tab cut-off and the skims do not follow the main cut in order to the path's end" });
    }
    Ok(out)
}

#[cfg(test)]
#[path = "tabbed_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "punch_tests.rs"]
mod punch_tests;
