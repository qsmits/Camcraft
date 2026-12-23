//! Closed, level picks from CamCraft's welded planar face boundaries.
//! Provenance: our own feature graph, setup transforms and edge-run law.

use std::collections::{HashMap, HashSet};

use super::FeatureGraph;
use crate::geometry::{Point3, feature::LoopKind, transform_point};
use crate::operation::{FeatureSel, GeoSel, OpParams};
use crate::schema::Location;

pub const LEVEL: f64 = 1e-6;

/// Kinds whose selection spells a planar outline. A 3D Trace takes its
/// actual drive curves. Indexed selections have their own refusal.
#[must_use]
pub fn takes_outline(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Contour { tilt: None, .. }
            | OpParams::Trace {
                edge: None,
                tilt: None,
                ..
            }
            | OpParams::Chamfer2D { tilt: None, .. }
    )
}

pub struct Ring {
    pub z: f64,
    pub outer: bool,
    pub edges: Vec<u32>,
    pub picks: Vec<GeoSel>,
}

fn pair(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

fn edge_picks(
    name: &str,
    graph: &FeatureGraph,
    by_edge: &HashMap<u32, usize>,
    edges: &[u32],
) -> Option<Vec<GeoSel>> {
    let mut rest: HashSet<_> = edges.iter().copied().collect();
    if rest.len() != edges.len() {
        return None;
    }
    let mut picks = Vec::new();
    for &edge in edges {
        if !rest.contains(&edge) {
            continue;
        }
        let run = by_edge.get(&edge).and_then(|&i| graph.runs().get(i));
        let id = if let Some(run) = run.filter(|r| r.edges.iter().all(|e| rest.contains(e))) {
            for e in &run.edges {
                rest.remove(e);
            }
            run.id
        } else {
            rest.remove(&edge);
            graph.segment(edge)?
        };
        picks.push(GeoSel {
            entity: name.to_owned(),
            feature: FeatureSel::Chain(id),
        });
    }
    Some(picks)
}

/// The model edges of a proven closed face loop, in ring order. Never
/// bridge a missing edge or take a run beyond the loop it belongs to.
#[must_use]
pub fn rings(name: &str, graph: &FeatureGraph, pose: Location) -> Vec<Ring> {
    let f = &graph.features;
    let at = |v: u32| {
        let p = f.verts.get(v as usize)?;
        let w = transform_point(Point3::new(p[0], p[1], p[2]), pose.pos, pose.rot);
        (w.x.is_finite() && w.y.is_finite() && w.z.is_finite()).then_some(w)
    };
    let mut map = HashMap::new();
    for &i in &graph.edges {
        if let Some(e) = f.edges.get(i as usize) {
            map.insert(pair(e.a, e.b), i);
        }
    }
    let mut by_edge = HashMap::new();
    for (i, run) in graph.runs().iter().enumerate() {
        for &e in &run.edges {
            by_edge.insert(e, i);
        }
    }
    let mut out = Vec::new();
    for face in &f.faces {
        for rim in &face.loops {
            let vs = &rim.verts;
            if rim.kind == LoopKind::Open || vs.len() < 3 {
                continue;
            }
            let Some(first) = at(vs[0]) else { continue };
            let mut area = 0.0;
            let edges = vs
                .iter()
                .zip(vs.iter().cycle().skip(1))
                .map(|(&a, &b)| {
                    let (p, q) = (at(a)?, at(b)?);
                    if (p.z - first.z).abs() > LEVEL {
                        return None;
                    }
                    area += (p.x - first.x) * (q.y - first.y) - (p.y - first.y) * (q.x - first.x);
                    map.get(&pair(a, b)).copied()
                })
                .collect::<Option<Vec<_>>>();
            let Some(edges) = edges else { continue };
            if !area.is_finite() || area.abs() < 2e-9 {
                continue;
            }
            if let Some(picks) = edge_picks(name, graph, &by_edge, &edges) {
                out.push(Ring {
                    z: first.z,
                    outer: rim.kind == LoopKind::Outer,
                    edges,
                    picks,
                });
            }
        }
    }
    out
}
