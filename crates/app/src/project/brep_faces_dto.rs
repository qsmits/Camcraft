//! The file mirror of a STEP model's B-rep face table (#6594,
//! `schema::BrepFaces`): the exact surface of each face, the exact curve of
//! each edge and the facet ranges each face became.
//!
//! No version step (the `source_faces` and `solids` precedent, condition (a)
//! of the order): the key is optional, and `EntityDto` does not deny unknown
//! keys, so an older build drops it and reads the model exactly as it did.
//! The key never refuses a file. A table that does not read, does not tile
//! the facets it rides, or has a vertex off its face (past the chord it was
//! made at plus one micrometre) is dropped at load with a logged note, never
//! trusted; the model still opens.
//! Provenance: our own DTO, the pattern of the other entity keys.

use std::ops::Range;
use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};
use serde::{Deserialize, Deserializer, Serialize};

use camcraft_geometry::brep_faces::{BodyKind, BodySpan, BrepEdge, BrepFace, BrepFaces, EdgeCurve, FaceSurface};
use camcraft_geometry::face_ranges::FacetRange;
use camcraft_geometry::geometry::Triangle;

use crate::model;

type V3 = [f64; 3];

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
enum SurfaceDto {
    Plane { origin: V3, normal: V3 },
    Cylinder { origin: V3, axis: V3, radius: f64 },
    Cone { origin: V3, axis: V3, radius_at_origin: f64, half_angle: f64 },
    Spline,
    Other,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct FaceDto {
    surface: SurfaceDto,
    forward: bool,
    edges: Vec<u32>,
    body: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
enum CurveDto {
    Line { a: V3, b: V3 },
    Circle { center: V3, axis: V3, x: V3, radius: f64, start: f64, sweep: f64 },
    Other,
    Unread,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct EdgeDto {
    curve: CurveDto,
    faces: Vec<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    seam: bool,
    tolerance: f64,
    ends: [V3; 2],
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum KindDto {
    Solid,
    Sheet,
    Partial,
}

/// `[start, end]` pairs: the body's facets, faces and edges.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct BodyDto {
    kind: KindDto,
    facets: [usize; 2],
    faces: [usize; 2],
    edges: [usize; 2],
}

/// The table: `ranges` are `[start, end, face]` triples (facets
/// `start..end` came from face `face`), as in `source_faces`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BrepFacesDto {
    chord_mm: f64,
    ranges: Vec<[usize; 3]>,
    faces: Vec<FaceDto>,
    edges: Vec<EdgeDto>,
    bodies: Vec<BodyDto>,
}

fn span(r: &Range<usize>) -> [usize; 2] {
    [r.start, r.end]
}

fn range(p: [usize; 2]) -> Range<usize> {
    p[0]..p[1]
}

impl BrepFacesDto {
    #[must_use]
    pub fn of(t: &BrepFaces) -> Self {
        BrepFacesDto {
            chord_mm: t.chord_mm,
            ranges: t.ranges.iter().map(|r| [r.start, r.end, r.face as usize]).collect(),
            faces: t
                .faces
                .iter()
                .map(|f| FaceDto {
                    surface: match f.surface {
                        FaceSurface::Plane { origin, normal } => SurfaceDto::Plane { origin, normal },
                        FaceSurface::Cylinder { origin, axis, radius } => SurfaceDto::Cylinder { origin, axis, radius },
                        FaceSurface::Cone { origin, axis, radius_at_origin, half_angle } => {
                            SurfaceDto::Cone { origin, axis, radius_at_origin, half_angle }
                        }
                        FaceSurface::Spline => SurfaceDto::Spline,
                        FaceSurface::Other => SurfaceDto::Other,
                    },
                    forward: f.forward,
                    edges: f.edges.clone(),
                    body: f.body,
                })
                .collect(),
            edges: t
                .edges
                .iter()
                .map(|e| EdgeDto {
                    curve: match e.curve {
                        EdgeCurve::Line { a, b } => CurveDto::Line { a, b },
                        EdgeCurve::Circle { center, axis, x, radius, start, sweep } => {
                            CurveDto::Circle { center, axis, x, radius, start, sweep }
                        }
                        EdgeCurve::Other => CurveDto::Other,
                        EdgeCurve::Unread => CurveDto::Unread,
                    },
                    faces: e.faces.clone(),
                    seam: e.seam,
                    tolerance: e.tolerance,
                    ends: e.ends,
                })
                .collect(),
            bodies: t
                .bodies
                .iter()
                .map(|b| BodyDto {
                    kind: match b.kind {
                        BodyKind::Solid => KindDto::Solid,
                        BodyKind::Sheet => KindDto::Sheet,
                        BodyKind::Partial => KindDto::Partial,
                    },
                    facets: span(&b.facets),
                    faces: span(&b.faces),
                    edges: span(&b.edges),
                })
                .collect(),
        }
    }

    /// The table for a model of `facets`, or `None` with a logged note
    /// naming `owner`: a face index past `u32`, ranges or ids that do not
    /// tile the facets, or a vertex off its face. One pass over the facets.
    #[must_use]
    pub fn to_table(&self, facets: &[Triangle], owner: &str) -> Option<BrepFaces> {
        let dropped = |why: &str| {
            tracing::warn!(
                "project: model '{owner}' has a B-rep face table that {why}; it is dropped, and the model opens without it"
            );
            None
        };
        let mut ranges = Vec::with_capacity(self.ranges.len());
        for &[start, end, face] in &self.ranges {
            let Ok(face) = u32::try_from(face) else {
                return dropped("names a face past the list");
            };
            ranges.push(FacetRange { start, end, face });
        }
        let table = BrepFaces {
            ranges,
            faces: self
                .faces
                .iter()
                .map(|f| BrepFace {
                    surface: match f.surface {
                        SurfaceDto::Plane { origin, normal } => FaceSurface::Plane { origin, normal },
                        SurfaceDto::Cylinder { origin, axis, radius } => FaceSurface::Cylinder { origin, axis, radius },
                        SurfaceDto::Cone { origin, axis, radius_at_origin, half_angle } => {
                            FaceSurface::Cone { origin, axis, radius_at_origin, half_angle }
                        }
                        SurfaceDto::Spline => FaceSurface::Spline,
                        SurfaceDto::Other => FaceSurface::Other,
                    },
                    forward: f.forward,
                    edges: f.edges.clone(),
                    body: f.body,
                })
                .collect(),
            edges: self
                .edges
                .iter()
                .map(|e| BrepEdge {
                    curve: match e.curve {
                        CurveDto::Line { a, b } => EdgeCurve::Line { a, b },
                        CurveDto::Circle { center, axis, x, radius, start, sweep } => {
                            EdgeCurve::Circle { center, axis, x, radius, start, sweep }
                        }
                        CurveDto::Other => EdgeCurve::Other,
                        CurveDto::Unread => EdgeCurve::Unread,
                    },
                    faces: e.faces.clone(),
                    seam: e.seam,
                    tolerance: e.tolerance,
                    ends: e.ends,
                })
                .collect(),
            bodies: self
                .bodies
                .iter()
                .map(|b| BodySpan {
                    kind: match b.kind {
                        KindDto::Solid => BodyKind::Solid,
                        KindDto::Sheet => BodyKind::Sheet,
                        KindDto::Partial => BodyKind::Partial,
                    },
                    facets: range(b.facets),
                    faces: range(b.faces),
                    edges: range(b.edges),
                })
                .collect(),
            chord_mm: self.chord_mm,
        };
        if !table.tiles(facets.len()) {
            return dropped(&format!("does not tile its {} facets", facets.len()));
        }
        if let Err(why) = table.vertex_check(facets) {
            return dropped(&format!("does not fit its facets ({why})"));
        }
        Some(table)
    }
}

/// Read the key without ever refusing the file: a value that is not a table
/// is dropped with a logged note (the key carries no version step, so a file
/// must open as it would without it).
pub(super) fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<BrepFacesDto>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    match serde_json::from_value::<BrepFacesDto>(value) {
        Ok(dto) => Ok(Some(dto)),
        Err(e) => {
            tracing::warn!("project: a B-rep face table does not read ({e}); it is dropped");
            Ok(None)
        }
    }
}

/// The saved form of `entity`'s table: only one that stands for the facets
/// the model holds now (`brep_faces::of` is none for a stale table).
#[must_use]
pub(super) fn collect(world: &World, entity: &Entity) -> Option<BrepFacesDto> {
    crate::brep_faces::of(world, entity).map(|t| BrepFacesDto::of(&t))
}

/// Land a loaded table on model `entity`, after its facets and its revision
/// (the table is read only at the revision it lands with).
pub(super) fn land(world: &World, entity: &Entity, dto: Option<&BrepFacesDto>, owner: &str) {
    let facets = model::facets_of(world, entity);
    let table = dto
        .zip(facets.as_deref())
        .and_then(|(d, f)| d.to_table(f, owner))
        .map(Arc::new);
    crate::brep_faces::set(world, entity, table.as_ref());
}
