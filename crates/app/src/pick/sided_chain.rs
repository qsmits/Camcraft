//! A picked chain resolved with the source sides of its pick (#6930).
//!
//! Provenance: our own design notes over `pick::feature_graph`; no vendor
//! material consulted.
//!
//! With a source partition (#6582), the pick graph joins the pieces of a
//! shallow crease between two source faces into one chain
//! ([`FeatureGraph::sides`]), and the pick stores that chain's id. A
//! resolver that reads only the model's `Features` never finds that id.
//! So each resolver that has the world uses [`resolve_chain_of`]: it finds
//! the same sides through the same shared graph. A one-edge pick and every
//! chain that no source line joins resolve the same with and without them.
//!
//! [`FeatureGraph::sides`]: super::FeatureGraph::sides

use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use crate::geometry::feature::{Chain, ChainId, Features, SourceSides};
use crate::model;

use super::{feature_graph_shared_in, source_partition};

/// The source sides of `entity`'s pick graph, for `features` (which the
/// caller read from the same facets). `None` without a source partition,
/// and when the graph's features are not `features`: the sides index the
/// graph's edges, so they never meet another mesh's edges.
#[must_use]
pub fn chain_sides(world: &World, entity: &Entity, features: &Features) -> Option<Arc<[SourceSides]>> {
    let part = source_partition(world, entity)?;
    let tris = model::facets_of(world, entity)?;
    let g = feature_graph_shared_in(&tris, Some(&part));
    let f = &*g.features;
    let same = std::ptr::eq(f, features)
        || (f.verts == features.verts
            && f.edges.len() == features.edges.len()
            && f.edges.iter().zip(&features.edges).all(|(x, y)| (x.a, x.b, x.facets, x.n_facets) == (y.a, y.b, y.facets, y.n_facets)));
    if same { g.sides.clone() } else { None }
}

/// `model::resolve_chain` for a chain picked on `entity`: with the source
/// sides of its pick graph, so a joined source-face edge resolves whole.
#[must_use]
pub fn resolve_chain_of(world: &World, entity: &Entity, features: &Arc<Features>, id: ChainId) -> Option<Chain> {
    let sides = chain_sides(world, entity, features);
    model::resolve_chain_in(features, sides.as_ref(), id)
}

/// Pin the geometry and its chain table for one operation or overlay, even
/// when interleaved picks would evict the interactive memo.
pub struct PickBody {
    pub features: Arc<Features>,
    pub pose: crate::schema::Location,
    entity: Entity,
    index: std::cell::OnceCell<Arc<crate::geometry::feature::ChainIndex>>,
}

impl PickBody {
    #[must_use]
    pub fn new(world: &World, name: &str) -> Option<Self> {
        let entity = model::find_by_name(world, name)?;
        let pose = crate::setup_align::view_pose(world, &entity).unwrap_or_default();
        Self::at(world, entity, pose)
    }

    pub(crate) fn at(world: &World, entity: Entity, pose: crate::schema::Location) -> Option<Self> {
        Some(Self {
            features: model::features_of(world, &entity)?,
            pose,
            entity,
            index: std::cell::OnceCell::new(),
        })
    }

    #[must_use]
    pub fn chain(&self, world: &World, id: ChainId) -> Option<Chain> {
        self.index.get_or_init(|| {
            let sides = chain_sides(world, &self.entity, &self.features);
            model::chain_memo::chain_index(&self.features, sides.as_ref())
        }).get(id)
    }
}
