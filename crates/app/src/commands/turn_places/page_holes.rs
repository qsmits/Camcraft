//! Keep the original frame of a Drill page until a dirty draft follows a turn.
//! Provenance: CamCraft named_material, setup_align::facets_in and holes_of.

use std::cell::RefCell;
use std::sync::{Arc, OnceLock, Weak};

use camcraft_geometry::brep_faces::BrepFaces;

use super::{Location, OpParams, Operation, SrcRef, World, holes::Recognised, model, transform_point};
use crate::geometry::Triangle;
use crate::{brep_faces, drilling, operation, setup_align};

#[derive(Debug)]
pub(super) struct Source {
    local: Arc<[Triangle]>,
    pose: Location,
    table: Option<Arc<BrepFaces>>,
    places: OnceLock<Recognised>,
}

thread_local! {
    // The operation page is mirrored after a command, even when only
    // feeds or the generated path changed. Never own a closed page.
    static LAST: RefCell<Weak<Source>> = const { RefCell::new(Weak::new()) };
}

impl Source {
    pub(super) fn capture(world: &World, op: &Operation) -> Option<Arc<Self>> {
        let (OpParams::Drill { .. }, SrcRef::Entity(name)) = (&op.params, &op.src) else { return None };
        let entity = model::find_by_name(world, name)?;
        if crate::sketch::is_sketch(world, &entity) {
            return None;
        }
        let local = model::facets_of(world, &entity)?;
        let own = model::transform_of(world, &entity).unwrap_or_default();
        let pose = setup_align::alignment(world, op.setup.as_deref())
            .filter(|_| setup_align::is_part(world, &entity))
            .map_or(own, |a| setup_align::compose(a, own));
        let table = brep_faces::of(world, &entity);
        if let Some(old) = LAST.with(|slot| slot.borrow().upgrade())
            && Arc::ptr_eq(&old.local, &local)
            && old.pose == pose
            && old.table.as_ref().map(Arc::as_ptr) == table.as_ref().map(Arc::as_ptr)
        {
            return Some(old);
        }
        let source = Arc::new(Self { local, pose, table, places: OnceLock::new() });
        LAST.with(|slot| slot.replace(Arc::downgrade(&source)));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let pending = Arc::downgrade(&source);
            rayon::spawn(move || {
                if let Some(page) = pending.upgrade() {
                    page.get();
                }
            });
        }
        Some(source)
    }

    // Only a dirty page actually following a turn needs to wait for this
    // result. A normal edit, generation or page switch never waits for it.
    pub(super) fn get(&self) -> &Recognised {
        self.places.get_or_init(|| {
            std::panic::catch_unwind(|| self.read()).unwrap_or_else(|_| {
                tracing::warn!("Drill page recognition failed. Cannot carry hole choices across a turn.");
                Recognised::default()
            })
        })
    }

    fn read(&self) -> Recognised {
        let point = |p| transform_point(p, self.pose.pos, self.pose.rot);
        let facets: Vec<_> = self.local.iter()
            .map(|t| Triangle::new(point(t.a), point(t.b), point(t.c))).collect();
        if facets.is_empty() || facets.iter().any(|t| !t.a.is_finite() || !t.b.is_finite() || !t.c.is_finite()) {
            return Recognised::default();
        }
        // recognize and recognize_cross each call analyze on the same input.
        let (mut holes, cross, _) = drilling::analyze(&facets);
        let _ = operation::refine_hole_centres(&mut holes, self.table.as_deref(), &facets, self.pose);
        Recognised(holes, cross)
    }
}
