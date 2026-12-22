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
//! cut-off - is the main cut alone. A tabbed punch with skims is not
//! cut yet (each skim stretch would return over its finished surface
//! with the wire cutting): refused by name, never judged at a guess.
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
}

/// The passes of a tabbed cut on `side` over a path of `moves` moves:
/// the main cut and the cut-off at `k`, each skim at its own offset in
/// `skims` (cut order). Pass `first..=last` are wire vertices, and move
/// `i` runs from vertex `i` to vertex `i + 1` (a tabbed path holds no
/// arcs).
///
/// # Errors
/// A punch or an open run with skims, a skim count that is not the
/// path's, a skim offset that is not a positive number, or ranges that
/// do not tile the path in the die's order (main, cut-off, skims) - the
/// passes cannot then be read, so nothing is judged at a guess.
pub(super) fn split(moves: usize, k: f64, skims: &[f64], cut: &TabbedCut, side: CutSide) -> Result<Vec<Pass>, String> {
    let regen = |why: &str| Err(format!("{why} - regenerate it"));
    if !skims.is_empty() && side != CutSide::Die {
        return Err(format!(
            "a tabbed {} cut states {} skim pass(es) - skims are planned with tabs on a die only (a tabbed punch cannot be skimmed yet)",
            side.word(),
            skims.len()
        ));
    }
    if cut.skims.len() != skims.len() {
        return regen(&format!("the path holds {} skim pass(es) after its tab cut-off, and the cut states {}", cut.skims.len(), skims.len()));
    }
    if let Some(bad) = skims.iter().find(|s| !(s.is_finite() && **s > 0.0)) {
        return Err(format!("a skim's kerf offset {bad} is not a positive number"));
    }
    // Cut order on a die: the main cut, the cut-off, then each skim.
    let mut out = vec![Pass { first: 0, last: cut.cutoff.start, k }];
    out.push(Pass { first: cut.cutoff.start, last: cut.cutoff.end, k });
    out.extend(cut.skims.iter().zip(skims).map(|(r, &sk)| Pass { first: r.start, last: r.end, k: sk }));
    if cut.cutoff.start == 0 {
        return regen("the tab cut-off begins at the path's first move, leaving no main cut");
    }
    let tiles = out.windows(2).all(|w| w[0].last == w[1].first) && out.iter().all(|p| p.first < p.last);
    if !tiles || out.last().map(|p| p.last) != Some(moves) {
        return regen("the tab cut-off and the skims do not follow the main cut in order to the path's end");
    }
    Ok(out)
}

#[cfg(test)]
#[path = "tabbed_tests.rs"]
mod tests;
