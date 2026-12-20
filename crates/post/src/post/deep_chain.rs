//! The deep-hole pecking chain of a toolpath (#4095): its holes post as the plain moves of
//! the chain, so no cycle record of theirs reaches a post, and the dump marks the section so
//! that a post may allow its drill the axial feed that the chain makes outside a cycle. A
//! second parameter carries the numbers of the group, for a post whose control has a cycle
//! that makes the same chain ([`C205_JS`], the two Heidenhain posts).
//!
//! Provenance: our own design (section parameters beside the existing comment parameters).

use super::cnc::{CycleRec, Record};
use crate::cl::{MoveKind, Toolpath};
use serde_json::json;

mod c205;
pub(super) use c205::C205_JS;

/// `PARAM DeepPeckChain true` when any cycle of `t` carries the deep-hole pecking group, and
/// then `PARAM DeepPeck` ([`numbers`]) when one set of numbers holds for every hole.
pub(super) fn mark(t: &Toolpath, out: &mut Vec<Record>) {
    if t.cycles.iter().any(|c| c.deep.is_some()) {
        out.push(Record::Param { name: "DeepPeckChain".into(), value: json!(true) });
        if let Some(text) = numbers(t) {
            out.push(Record::Param { name: "DeepPeck".into(), value: json!(text) });
        }
    }
}

/// The numbers of the section's deep-hole pecking holes, as one text:
/// `R P0 D M C H A S Fpre F : depth depth ...`. In millimetres: the R plane, the first peck,
/// the decrement, the minimum peck, the chip-break depth and retract, the advance stop and
/// the deepened start. In mm/min, as the stream writes a feed: the feed of the move to the
/// deepened start (0 without one) and the plunge feed. Then the depth below R of each hole,
/// in hole order. `None` when the holes do not share one group, one R plane on the stream's
/// lattice and one pair of feeds: a post then has the chain only, which is always right.
fn numbers(t: &Toolpath) -> Option<String> {
    let mut holes: Vec<_> = t.cycles.iter().collect();
    holes.sort_by_key(|c| c.first_move);
    let first = *holes.first()?;
    let g = first.deep?;
    let r = first.r_z;
    if !(g.is_finite() && first.peck.is_finite() && r.is_finite() && (r * 1000.0 - (r * 1000.0).round()).abs() <= 1e-6) {
        return None;
    }
    // A feed as the stream text carries it (`F` in thousandths of a mm/min).
    let as_written = |f: f64| (f * 1000.0).round() / 1000.0;
    let mut feeds: Option<(u64, u64)> = None;
    let mut depths = Vec::with_capacity(holes.len());
    for (i, c) in holes.iter().enumerate() {
        let depth = c.r_z - c.bottom_z;
        if c.deep != Some(g) || c.peck.to_bits() != first.peck.to_bits() || c.r_z.to_bits() != r.to_bits() || !(depth.is_finite() && depth > 0.0) {
            return None;
        }
        let end = holes.get(i + 1).map_or(t.moves.len(), |next| next.first_move.min(t.moves.len()));
        let mut cuts = t.moves.get(c.first_move..end)?.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.feed);
        let head = cuts.next()??;
        let plunge = as_written(cuts.next_back().unwrap_or(Some(head))?);
        let pre = if g.start_depth > 0.0 { as_written(head) } else { 0.0 };
        let pair = (pre.to_bits(), plunge.to_bits());
        if !(pre.is_finite() && plunge.is_finite() && plunge > 0.0) || feeds.is_some_and(|f| f != pair) {
            return None;
        }
        feeds = Some(pair);
        depths.push(depth.to_string());
    }
    let (pre, plunge) = feeds.map(|(a, b)| (f64::from_bits(a), f64::from_bits(b)))?;
    Some(format!(
        "{r} {} {} {} {} {} {} {} {pre} {plunge} : {}",
        first.peck,
        g.decrement,
        g.min_peck,
        g.chip_break_depth,
        g.chip_break_retract,
        g.advance_stop,
        g.start_depth,
        depths.join(" ")
    ))
}

/// The cycle records of `owned` that a post sees: not those of a chain hole.
pub(super) fn plain_cycles<'a>(t: &Toolpath, owned: &'a [CycleRec]) -> Vec<&'a CycleRec> {
    let chain_only: std::collections::BTreeSet<usize> = t.cycles.iter().filter(|c| c.deep.is_some()).map(|c| c.first_move).collect();
    owned.iter().filter(|c| !chain_only.contains(&c.first_move)).collect()
}
