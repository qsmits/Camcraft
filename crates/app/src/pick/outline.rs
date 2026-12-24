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
    pub(super) points: Vec<crate::geo2d::Point2>,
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
            let mut points = Vec::with_capacity(vs.len());
            let edges = vs
                .iter()
                .zip(vs.iter().cycle().skip(1))
                .map(|(&a, &b)| {
                    let (p, q) = (at(a)?, at(b)?);
                    if (p.z - first.z).abs() > LEVEL {
                        return None;
                    }
                    points.push(crate::geo2d::Point2::new(p.x, p.y));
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
                    points,
                    outer: rim.kind == LoopKind::Outer,
                    edges,
                    picks,
                });
            }
        }
    }
    out
}

/// A closed rim and the faces alongside it, derived together. Only the
/// edge picks go to the cutter. The faces are for highlighting.
#[derive(Clone)]
pub struct Wall {
    pub(crate) bottom: f64,
    pub(crate) top: f64,
    pub(crate) items: Vec<GeoSel>,
    pub(crate) walls: Vec<GeoSel>,
}

impl Wall {
    pub fn picks(&self) -> &[GeoSel] {
        &self.items
    }
    pub fn highlights(&self) -> &[GeoSel] {
        &self.walls
    }
}

const OPEN: &str =
    "The rim below this point is open, branches or changes level. Pick a flat horizontal face.";

/// A ray hit uses the displayed setup. Re-express it in the operation's
/// setup before comparing it with any of its level edges.
pub fn setup_contact(
    world: &flecs_ecs::prelude::World,
    pick: &GeoSel,
    pose: Location,
    at: [f64; 3],
) -> [f64; 3] {
    let view = crate::model::find_by_name(world, &pick.entity)
        .and_then(|e| crate::setup_align::view_pose(world, &e))
        .unwrap_or_default();
    let map = crate::setup_align::compose(pose, crate::setup_align::inverse(view));
    let p = transform_point(Point3::new(at[0], at[1], at[2]), map.pos, map.rot);
    [p.x, p.y, p.z]
}

/// The outline that a click at `at` on the wall `pick` takes in `setup`. The light
/// under the pointer asks here, by the walk that the click makes.
///
/// # Errors
/// As [`wall`].
pub fn wall_of(
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    pick: &GeoSel,
    at: [f64; 3],
) -> Result<Option<Wall>, &'static str> {
    let Some(entity) = crate::model::find_by_name(world, &pick.entity) else {
        return Ok(None);
    };
    let Some(graph) = super::graph_of(world, &pick.entity) else {
        return Ok(None);
    };
    let pose = crate::setup_align::pose_in(world, &entity, setup).unwrap_or_default();
    wall(&graph, pose, pick, setup_contact(world, pick, pose, at))
}

/// Follow the clicked wall's bottom edge through level feature edges.
/// Stop at a fork or a gap. A seam between the strips of a round wall
/// is not a feature edge and cannot take the walk off the rim.
pub fn wall(
    graph: &FeatureGraph,
    pose: Location,
    pick: &GeoSel,
    contact: [f64; 3],
) -> Result<Option<Wall>, &'static str> {
    let f = &graph.features;
    let Some(clicked) = graph
        .faces
        .iter()
        .find(|face| face.sel.as_ref() == Some(&pick.feature))
    else {
        return Ok(None);
    };
    let at = |v: u32| {
        let p = f.verts.get(v as usize).ok_or(OPEN)?;
        let w = transform_point(Point3::new(p[0], p[1], p[2]), pose.pos, pose.rot);
        (w.x.is_finite() && w.y.is_finite() && w.z.is_finite())
            .then_some(w)
            .ok_or(OPEN)
    };
    let plane = |t: u32| {
        f.facet_face
            .get(t as usize)
            .and_then(|i| f.faces.get(*i as usize))
    };
    let vertical = |t: u32| {
        plane(t).is_some_and(|face| {
            let [x, y, z] = face.normal;
            transform_point(Point3::new(x, y, z), Point3::ZERO, pose.rot)
                .z
                .abs()
                < LEVEL
        })
    };
    let mut top = f64::NEG_INFINITY;
    let mut visited = HashSet::new();
    for &t in &clicked.facets {
        if !vertical(t) {
            return Ok(None);
        }
        let face = plane(t).ok_or(OPEN)?;
        if visited.insert(face.id) {
            for &v in face.loops.iter().flat_map(|l| &l.verts) {
                let z = at(v)?.z;
                top = top.max(z);
            }
        }
    }
    if !contact.iter().all(|v| v.is_finite()) {
        return Err(OPEN);
    }
    let [x, y, z] = contact;
    let mut bottom = f64::NEG_INFINITY;
    let mut starts = Vec::new();
    // Intersect the vertical line through the actual hit with the
    // boundary of this welded wall. A lower, disconnected portion of
    // the same plane cannot be reached through the first edge below.
    for &i in &graph.edges {
        let e = f.edges.get(i as usize).ok_or(OPEN)?;
        if !e.facets.iter().take(e.n_facets.min(3) as usize).any(|&t| {
            graph.face_of(t as usize).and_then(|face| face.sel.as_ref()) == Some(&pick.feature)
        }) {
            continue;
        }
        let (a, b) = (at(e.a)?, at(e.b)?);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = dx.hypot(dy);
        if length <= LEVEL {
            // Exactly over a riser, either floor might have been intended.
            if (a.x - x).hypot(a.y - y) <= LEVEL && a.z.min(b.z) < z {
                return Err(OPEN);
            }
            continue;
        }
        let t = (((x - a.x) * dx + (y - a.y) * dy) / length.powi(2)).clamp(0.0, 1.0);
        if (a.x + t * dx - x).hypot(a.y + t * dy - y) > LEVEL {
            continue;
        }
        let hit = a.z + t * (b.z - a.z);
        if hit > z + LEVEL || hit < bottom - LEVEL {
            continue;
        }
        if hit > bottom + LEVEL {
            starts.clear();
            bottom = hit;
        }
        starts.push(i);
    }
    if !bottom.is_finite() || top - bottom <= LEVEL {
        return Err(OPEN);
    }
    let mut around: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut side = HashMap::new();
    for &i in &graph.edges {
        let e = f.edges.get(i as usize).ok_or(OPEN)?;
        if (at(e.a)?.z - bottom).abs() > LEVEL || (at(e.b)?.z - bottom).abs() > LEVEL {
            continue;
        }
        for &t in e.facets.iter().take(e.n_facets.min(3) as usize) {
            if !vertical(t) {
                continue;
            }
            let Some(sel) = graph.face_of(t as usize).and_then(|w| w.sel.as_ref()) else {
                continue;
            };
            side.insert(i, sel);
        }
        if side.contains_key(&i) {
            around.entry(e.a).or_default().push(i);
            around.entry(e.b).or_default().push(i);
        }
    }
    let mut i = *starts.first().ok_or(OPEN)?;
    let start = f.edges.get(i as usize).ok_or(OPEN)?.a;
    let mut v = start;
    let mut edges = Vec::new();
    let mut walls = Vec::new();
    let mut lit = HashSet::new();
    let mut seen = HashSet::new();
    let mut area = 0.0;
    loop {
        if !seen.insert(i) {
            return Err(OPEN);
        }
        let e = f.edges.get(i as usize).ok_or(OPEN)?;
        edges.push(i);
        let sel = *side.get(&i).ok_or(OPEN)?;
        if lit.insert(sel) {
            walls.push(GeoSel {
                entity: pick.entity.clone(),
                feature: sel.clone(),
            });
        }
        let p = at(v)?;
        v = if e.a == v { e.b } else { e.a };
        let q = at(v)?;
        let o = at(start)?;
        area += (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
        let [a, b] = around.get(&v).ok_or(OPEN)?.as_slice() else {
            return Err(OPEN);
        };
        if v == start {
            break;
        }
        i = if *a == i { *b } else { *a };
    }
    if edges.len() < 3
        || !area.is_finite()
        || area.abs() < 2e-9
        || !starts.iter().all(|i| seen.contains(i))
    {
        return Err(OPEN);
    }
    let by_edge = graph
        .runs()
        .iter()
        .enumerate()
        .flat_map(|(i, r)| r.edges.iter().map(move |&e| (e, i)))
        .collect();
    let items = edge_picks(&pick.entity, graph, &by_edge, &edges).ok_or(OPEN)?;
    Ok(Some(Wall {
        bottom,
        top,
        items,
        walls,
    }))
}
