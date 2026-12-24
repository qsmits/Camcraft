//! Owned inputs of a plain Drill silhouette. Provenance: CamCraft
//! region_turn_of, setup_align::facets_in, material::usable and region_core.

use std::sync::Arc;
use flecs_ecs::prelude::World;
use crate::geo2d::Region;
use crate::geometry::{Triangle, transform_point};
use crate::schema::{Location, Operation};
use crate::{model, setup_align};
use crate::operation::{OpParams, SrcRef, material};

pub struct DrillPreview {
    facets: Arc<[Triangle]>,
    pose: Location,
    params: OpParams,
}

impl DrillPreview {
    /// Other source and area laws still use the full world resolver.
    #[must_use]
    pub fn capture(world: &World, op: &Operation) -> Option<Self> {
        let (OpParams::Drill { .. }, SrcRef::Entity(name)) = (&op.params, &op.src) else { return None };
        if op.area.has_boundary_edits() || op.params.tilt().is_some() || crate::sketch_model::generation_problem(world, op).is_some() {
            return None;
        }
        let entity = model::find_by_name(world, name)?;
        if crate::sketch::is_sketch(world, &entity) {
            return None;
        }
        let facets = model::facets_of(world, &entity)?;
        let own = model::transform_of(world, &entity).unwrap_or_default();
        let pose = setup_align::alignment(world, op.setup.as_deref())
            .filter(|_| setup_align::is_part(world, &entity))
            .map_or(own, |a| setup_align::compose(a, own));
        Some(Self { facets, pose, params: op.params.clone() })
    }

    /// The planar region uses the projection, the axial rims and whether
    /// the request is radial. Height is read separately by the window.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        let (OpParams::Drill { holes: a, cross: ca, .. }, OpParams::Drill { holes: b, cross: cb, .. }) =
            (&self.params, &other.params) else { return false };
        Arc::ptr_eq(&self.facets, &other.facets) && self.pose == other.pose && ca.is_empty() == cb.is_empty() && a == b
    }

    #[must_use]
    pub fn build(&self) -> Option<Region> {
        let point = |p| transform_point(p, self.pose.pos, self.pose.rot);
        let facets: Vec<_> = self.facets.iter().map(|t| Triangle::new(point(t.a), point(t.b), point(t.c))).collect();
        let top = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
        let material = material::usable(facets, top, "Drill preview").ok()?;
        crate::operation::material_source::region_core(&material, &self.params, None, Ok(0.0)).ok()
    }

    /// A discarded request need not even project its mesh. The receiver
    /// is scoped to the snapshot and cannot write back to the world.
    pub fn prepare(self: &Arc<Self>, done: impl FnOnce(Option<Region>) + Send + 'static) {
        self.prepare_with_projection(None, done);
    }

    /// A fill retry may supply the projection of a matching `same` snapshot.
    pub fn prepare_with_projection(self: &Arc<Self>, projected: Option<Region>, done: impl FnOnce(Option<Region>) + Send + 'static) {
        let weak = Arc::downgrade(self);
        rayon::spawn(move || {
            if let Some(input) = weak.upgrade() && std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                done(projected.or_else(|| input.build()));
            })).is_err() {
                tracing::warn!("Drill preview stopped while building the region");
            }
        });
    }
}
