//! The bodies whose closed outlines are read, apart from the document so that
//! a worker can read them (#6099), and the proof that a rim is the outside of
//! its part.
//!
//! Provenance: our own feature graph, setup transforms and planar union.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::graph_cache::{install, shared};
use super::outline::{LEVEL, Ring, rings};
use super::{FeatureGraph, SourcePartition, feature_graph_cached_in, source_partition};
use crate::geo2d::{Loop, Region};
use crate::geometry::{Triangle, transform_point};
use crate::model;
use crate::operation::GeoSel;
use crate::schema::Location;

/// One part as the document holds it now. Only [`OutlineInput::visible`]
/// and [`OutlineBody::install`] touch the document thread.
pub struct OutlineInput {
    name: String,
    tris: Arc<[Triangle]>,
    part: Option<SourcePartition>,
    graph: Option<Arc<FeatureGraph>>,
    pose: Location,
}

impl OutlineInput {
    /// The parts of the document in the frame of `setup`: no stock, no
    /// workholding and none that `skip` names.
    #[must_use]
    pub fn visible(world: &World, setup: Option<&str>, skip: impl Fn(&str) -> bool) -> Vec<Self> {
        model::named_entities(world)
            .into_iter()
            .filter_map(|(name, e)| {
                if skip(&name) || !model::is_model(world, &e) || model::is_fixture(world, &e) || model::is_stock(world, &e) {
                    return None;
                }
                let tris = model::facets_of(world, &e)?;
                let part = source_partition(world, &e);
                let graph = shared(&tris, part.as_ref());
                let pose = crate::setup_align::pose_in(world, &e, setup).unwrap_or_default();
                Some(Self { name, tris, part, graph, pose })
            })
            .collect()
    }

    #[must_use]
    pub fn facets(&self) -> usize {
        self.tris.len()
    }

    #[must_use]
    pub fn prepare(self) -> OutlineBody {
        let graph = self.graph.clone().unwrap_or_else(|| feature_graph_cached_in(&self.tris, self.part.as_ref()));
        OutlineBody { input: self, graph }
    }
}

/// A part with its feature graph, which belongs to exactly these facets.
pub struct OutlineBody {
    input: OutlineInput,
    graph: Arc<FeatureGraph>,
}

impl OutlineBody {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.input.name
    }

    /// Every closed level rim of the part.
    #[must_use]
    pub fn rings(&self) -> Vec<Ring> {
        rings(&self.input.name, &self.graph, self.input.pose)
    }

    /// The rims that are an outline of the whole part seen from above, each
    /// with the number of the outline it matches, and how many outlines the
    /// part has. The planar union of every facet fills blind recesses, and a
    /// through opening stays clockwise, so neither can pass for an outside.
    /// Never infer the outside from one face or from a sample of sections.
    #[must_use]
    pub fn exterior(&self) -> (Vec<(usize, Ring)>, usize) {
        let pose = self.input.pose;
        let at = |p| transform_point(p, pose.pos, pose.rot);
        let facets: Vec<_> = self.input.tris.iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).collect();
        let Some(plan) = crate::operation::facet_shadow(&facets) else { return (Vec::new(), 0) };
        // Equal outlines share their quantized bounds.
        let bounds = |l: &Loop| {
            let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
            for p in l.points() {
                b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)];
            }
            b.map(|x| (x + 0.0).to_bits())
        };
        let mut outer: HashMap<[u64; 4], Vec<(usize, Region)>> = HashMap::new();
        let mut count = 0;
        for l in plan.loops().iter().filter(|l| l.is_ccw()) {
            if let Ok(region) = Region::new(vec![l.clone()]) {
                outer.entry(bounds(l)).or_default().push((count, region));
            }
            // An outline that is no region still counts, so it is never matched.
            count += 1;
        }
        let matched = self
            .rings()
            .into_iter()
            .filter(|r| r.outer)
            .filter_map(|r| {
                let rim = Loop::new(r.points.clone()).and_then(|l| Region::new(vec![l])).ok()?;
                let [l] = rim.loops() else { return None };
                let (i, _) = outer.get(&bounds(l))?.iter().find(|(_, part)| {
                    rim.difference(part).is_ok_and(|d| d.is_empty()) && part.difference(&rim).is_ok_and(|d| d.is_empty())
                })?;
                Some((*i, r))
            })
            .collect();
        (matched, count)
    }

    /// Keep the graph that a worker built for the next pick.
    pub fn install(self) {
        let Self { input, graph } = self;
        if shared(&input.tris, input.part.as_ref()).is_none() {
            install(&input.tris, input.part.as_ref(), &graph);
        }
    }
}

/// The outside outline of `part` as edge picks: the lowest level at which
/// each outline of the part, seen from above in `setup`, is one closed rim.
/// `None` where no level has them all (each edge rounded, a cone).
#[must_use]
pub fn outside_outline(world: &World, setup: Option<&str>, part: &str) -> Option<Vec<GeoSel>> {
    let body = OutlineInput::visible(world, setup, |n| n != part).pop()?.prepare();
    let (rims, outlines) = body.exterior();
    body.install();
    let mut levels: Vec<f64> = rims.iter().map(|(_, r)| r.z).collect();
    levels.sort_by(f64::total_cmp);
    levels.into_iter().find_map(|z| {
        let mut seen = HashSet::new();
        let picks: Vec<GeoSel> =
            rims.iter().filter(|(i, r)| (r.z - z).abs() <= LEVEL && seen.insert(*i)).flat_map(|(_, r)| r.picks.clone()).collect();
        (outlines > 0 && seen.len() == outlines).then_some(picks)
    })
}
