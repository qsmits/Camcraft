//! What a drawing's chains do not hold (#9556): each chain with two free ends, and each piece
//! that is in no chain, with its place. A cut that takes "the whole drawing" reads this list,
//! because the closed chains alone do not say that an outline is missing.
//!
//! A repeat of kept geometry is no fault: nothing of the drawing is lost. A piece within the
//! join tolerance is no fault by itself (#5610): its loop is kept, or it is a dot. A run of such
//! pieces that is wider than the tolerance is one, because it can hold an outline open.
//!
//! Provenance: our own reading of the chainer's result (issue 1861); no vendor material.

use super::connect::clusters;
use super::curve::{Piece, dist};
use super::{Budget, ChainError, ChainId, SketchChains, WORK_LIMIT};
use crate::drawing::LayeredEntity as LayeredPrimitive;
use crate::geo2d::Point2;
use std::collections::{BTreeMap, BTreeSet};

/// One fault of a drawing's outlines. Points are in millimetres, as the primitives are.
#[derive(Clone, Debug, PartialEq)]
pub enum OutlineFault {
    /// Geometry that is in no chain, at the place that names it best.
    Lost {
        layer: String,
        at: Point2,
        error: ChainError,
    },
    /// A chain with two free ends.
    Open {
        chain: ChainId,
        layer: String,
        start: Point2,
        end: Point2,
        /// The pieces within the join tolerance that were left out at its ends and that hold it
        /// open. 0: the drawing itself has the gap.
        dropped: usize,
    },
}

/// The faults of `chains`, which `chain` made of `primitives` with `tol`: lost geometry first,
/// then the open chains, then lost runs of short pieces. `Err` only over the work limit, or for
/// primitives that `chain` refuses too.
pub fn outline_faults(
    primitives: &[LayeredPrimitive],
    chains: &SketchChains,
    tol: f64,
) -> Result<Vec<OutlineFault>, ChainError> {
    let piece_of = |index: usize| {
        primitives
            .get(index)
            .map(|p| Piece::from_primitive(index, &p.primitive))
            .transpose()
    };
    let mut out = Vec::new();
    // The short pieces of each layer, then its open chains as one line from end to end.
    let mut layers: BTreeMap<&str, Vec<(usize, Piece)>> = BTreeMap::new();
    for rejected in &chains.rejected {
        let Some(&first) = rejected.primitives.first() else {
            continue;
        };
        let Some(piece) = piece_of(first)? else {
            continue;
        };
        let at = match rejected.error {
            ChainError::DuplicatePrimitive { .. } | ChainError::DuplicateChain { .. } => continue,
            ChainError::DegenerateSegment { .. } if rejected.primitives.len() == 1 => {
                layers
                    .entry(&rejected.layer)
                    .or_default()
                    .push((first, piece));
                continue;
            }
            ChainError::Branch { at, .. } | ChainError::SelfCrossing { at } => at,
            _ => piece.a,
        };
        out.push(OutlineFault::Lost {
            layer: rejected.layer.clone(),
            at,
            error: rejected.error.clone(),
        });
    }

    let mut dropped = vec![0usize; chains.open.len()];
    let mut runs = Vec::new();
    let mut budget = Budget(WORK_LIMIT);
    for (layer, mut items) in layers {
        let shorts = items.len();
        let open: Vec<usize> = (0..chains.open.len())
            .filter(|&i| chains.open.get(i).is_some_and(|c| c.layer == layer))
            .collect();
        for &i in &open {
            if let Some(c) = chains.open.get(i) {
                items.push((i, Piece::line(c.start, c.end)));
            }
        }
        // The two ends of a short piece are one joint, so a run of them is one cluster.
        for ends in clusters(&items, tol, &mut budget)?.members {
            let run: BTreeSet<usize> = ends.iter().map(|e| e / 2).filter(|&i| i < shorts).collect();
            let Some((index, first)) = run.first().and_then(|&i| items.get(i).copied()) else {
                continue;
            };
            let free: Vec<usize> = ends.iter().map(|e| e / 2).filter(|&i| i >= shorts).collect();
            let wide = span(run.iter().filter_map(|&i| items.get(i))) > tol;
            if free.is_empty() && wide {
                runs.push(OutlineFault::Lost {
                    layer: layer.into(),
                    at: first.a,
                    error: ChainError::DegenerateSegment { primitive: index },
                });
            }
            if wide || free.len() > 1 {
                for i in free.into_iter().collect::<BTreeSet<_>>() {
                    let slot = open.get(i - shorts).and_then(|&c| dropped.get_mut(c));
                    if let Some(count) = slot {
                        *count += run.len();
                    }
                }
            }
        }
    }
    for (chain, dropped) in chains.open.iter().zip(dropped) {
        out.push(OutlineFault::Open {
            chain: chain.id,
            layer: chain.layer.clone(),
            start: chain.start,
            end: chain.end,
            dropped,
        });
    }
    out.append(&mut runs);
    Ok(out)
}

/// The diagonal of the box round the ends of `pieces`.
fn span<'a>(pieces: impl Iterator<Item = &'a (usize, Piece)>) -> f64 {
    let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in pieces.flat_map(|(_, piece)| [piece.a, piece.b]) {
        lo = Point2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    dist(lo, hi)
}
