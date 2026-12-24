//! Chain resolution memoized per feature set (#2235): `feature::
//! resolve_chain` walks the whole model's chains (and its runs and lone
//! edges) on every call, and the operation page, the overlay and the
//! selection account call it per picked chain on every frame. Our own
//! design notes; the `Weak` identity key is the law of
//! `pick::feature_graph_shared`. No vendor material consulted.

use std::cell::{Cell, RefCell};
use std::sync::{Arc, Weak};

use crate::geometry::feature::{ChainIndex, Chain, ChainId, Features, SourceSides};

/// How many live feature sets the memo remembers.
const CAP: usize = 32;

/// One feature set and its source sides, if any (weak: they never keep a
/// model alive), and their complete chain index.
type Entry = (Weak<Features>, Option<Weak<[SourceSides]>>, Arc<ChainIndex>);

thread_local! {
    static MEMO: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    /// Real `feature::resolve_chain` walks on this thread - the counter
    /// the #2235 pins read.
    static WALKS: Cell<u64> = const { Cell::new(0) };
}

/// [`feature::resolve_chain`] for a shared feature set, memoized by the
/// set's allocation and the id. The held `Weak` keeps the address from
/// being reused, and `Features` behind an `Arc` never changes, so a hit
/// is the answer a fresh walk gives. Pure fuel: correctness is
/// independent of hits.
#[must_use]
pub fn resolve_chain(features: &Arc<Features>, id: ChainId) -> Option<Chain> {
    resolve_chain_in(features, None, id)
}

/// [`resolve_chain`] with the source sides of the graph the pick was made
/// on (#6930, `feature::resolve_chain_in`), memoized by both allocations.
/// Callers with a world use `pick::resolve_chain_of`, which finds them.
#[must_use]
pub fn resolve_chain_in(features: &Arc<Features>, sides: Option<&Arc<[SourceSides]>>, id: ChainId) -> Option<Chain> {
    chain_index(features, sides).get(id)
}

pub(crate) fn chain_index(features: &Arc<Features>, sides: Option<&Arc<[SourceSides]>>) -> Arc<ChainIndex> {
    let key = Arc::downgrade(features);
    let skey = sides.map(Arc::downgrade);
    let hit = MEMO.with(|m| {
        let mut m = m.borrow_mut();
        m.retain(|(w, s, _)| w.strong_count() > 0 && s.as_ref().is_none_or(|s| s.strong_count() > 0));
        m.iter().find(|(w, s, _)| w.ptr_eq(&key) && match (s, &skey) {
            (None, None) => true,
            (Some(a), Some(b)) => a.ptr_eq(b),
            _ => false,
        }).map(|(_, _, index)| index.clone())
    });
    if let Some(index) = hit {
        return index;
    }
    WALKS.with(|n| n.set(n.get().saturating_add(1)));
    let index = Arc::new(ChainIndex::new(features, sides.map(AsRef::as_ref)));
    remember_chains(features, sides, index.clone());
    index
}

pub(crate) fn remember_chains(f: &Arc<Features>, sides: Option<&Arc<[SourceSides]>>, index: Arc<ChainIndex>) {
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if m.iter().any(|(_, _, i)| Arc::ptr_eq(i, &index)) { return; }
        if m.len() >= CAP {
            m.remove(0);
        }
        m.push((Arc::downgrade(f), sides.map(Arc::downgrade), index));
    });
}

/// How many real chain walks [`resolve_chain`] made on this thread.
#[must_use]
pub fn chain_walks() -> u64 {
    WALKS.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{chain_walks, resolve_chain};
    use crate::geometry::feature::{self, features_of_facets};
    use crate::geometry::{Point3, cube};

    #[test]
    fn reordered_facets_get_one_fresh_index_for_graph_and_resolver() {
        let tris = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(13.0, 11.0, 7.0)).facets;
        let first = crate::pick::feature_graph_cached(&tris);
        assert!(!first.chains().is_empty());
        let mut next = tris.to_vec();
        next.reverse();
        let fresh = features_of_facets(&next);
        let before = chain_walks();
        let graph = crate::pick::feature_graph_cached(&next);
        assert_eq!(graph.features.facet_patch, fresh.facet_patch);
        let expected = feature::chains(&fresh);
        assert_eq!(graph.chains().len(), expected.len());
        for chain in expected {
            let resolved = resolve_chain(&graph.features, chain.id).expect("reordered chain");
            assert_eq!(resolved.edges, chain.edges);
        }
        assert_eq!(chain_walks() - before, 1, "the new order needs its own shared index");
    }

    #[test]
    fn owner_contour_one_walk_answers_all_ids_and_misses() {
        let tris = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 5.0)).facets;
        let f = Arc::new(features_of_facets(&tris));
        let ids: Vec<_> = feature::chains(&f).into_iter().map(|c| c.id).collect();
        assert!(!ids.is_empty(), "a box has edge chains");
        let before = chain_walks();
        for &id in &ids {
            let fresh = feature::resolve_chain(&f, id).map(|c| c.edges);
            assert_eq!(resolve_chain(&f, id).map(|c| c.edges), fresh);
            assert_eq!(resolve_chain(&f, id).map(|c| c.edges), fresh);
            assert_eq!(chain_walks() - before, 1, "all chains share one walk");
        }
        assert!(resolve_chain(&f, 12345).is_none());
        assert!(resolve_chain(&f, 12345).is_none(), "a miss is remembered too");
        assert_eq!(chain_walks() - before, 1);
        // A new feature set (a landing) is a new key: it walks again.
        let g = Arc::new(features_of_facets(&tris));
        let before = chain_walks();
        let _ = resolve_chain(&g, ids[0]);
        assert_eq!(chain_walks() - before, 1, "another allocation never reads this one's answers");
    }
}
