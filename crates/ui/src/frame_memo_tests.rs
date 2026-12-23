//! Gate map: ui::frame_memo and egui_app::world::scene_fills.
//! Provenance: CamCraft's kept region identity and Drill rim rules.

use std::sync::Arc;
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::{Point2, Region};
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams, OpType, SrcRef};
use camcraft_app::schema::Operation;
use crate::state::State;

use super::{region_with_id, scene_scope, triangles};

fn document() -> (State, Operation) {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    let e = model::find_by_name(&state.world, "Contour1").expect("operation");
    let mut op = model::operation_of(&state.world, &e).expect("definition");
    op.params = operation::seed_params(OpType::Drill.ordinal());
    op.src = SrcRef::Entity("Block".into());
    if let OpParams::Drill { holes, .. } = &mut op.params {
        holes.push(Hole {
            xy: Point2::new(20.0, 20.0), radius: 3.0, entry_z: 30.0, floor_z: 20.0,
            through: false, stepped: false,
        });
    }
    (state, op)
}

fn read(state: &State, op: &Operation) -> (Region, u64) {
    let (region, id) = scene_scope(|| region_with_id(&state.world, "Drill1", op));
    (region.expect("region"), id.expect("kept"))
}

#[test]
fn the_fill_is_triangulated_once_across_distinct_scenes() {
    let (state, op) = document();
    let (region, id) = read(&state, &op);
    let expected = region.triangles().expect("triangles");
    assert!(!expected.is_empty());
    let (_, costs) = crate::frame_cost::record(|| {
        let first = triangles(&region, Some(id));
        assert_eq!(*first, expected);
        for _ in 0..3 {
            let (same, key) = read(&state, &op);
            assert!(Arc::ptr_eq(&first, &triangles(&same, Some(key))));
        }
    });
    let count: u32 = costs.iter().filter(|c| c.name == "scene/parts.region_fills.triangulate").map(|c| c.count).sum();
    assert_eq!(count, 1);
}

#[test]
fn a_moved_hole_of_the_same_size_replaces_the_triangles() {
    let (state, mut op) = document();
    let (old, old_id) = read(&state, &op);
    let first = triangles(&old, Some(old_id));
    if let OpParams::Drill { holes, .. } = &mut op.params {
        holes[0].xy.x += 8.0;
    }
    let (new, id) = read(&state, &op);
    assert_ne!(id, old_id);
    let next = triangles(&new, Some(id));
    assert_ne!(first, next);
    assert_eq!(*next, new.triangles().expect("new triangles"));
    // The displaced entry cannot borrow the newer operation's fill.
    assert_eq!(triangles(&old, Some(old_id)), first);
    assert!(Arc::ptr_eq(&next, &triangles(&new, Some(id))));
}

#[test]
fn unresolved_stamps_never_share_a_fill() {
    let small = Region::square(3.0).expect("small");
    let large = Region::square(4.0).expect("large");
    let a = triangles(&small, None);
    let b = triangles(&large, None);
    assert_ne!(a, b);
    assert_eq!(*b, large.triangles().expect("fresh"));
    assert!(!Arc::ptr_eq(&a, &triangles(&small, None)));
}

use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{DrillPreview, Height};

fn snapshot(state: &State, op: &Operation) -> DrillPreview {
    DrillPreview::capture(&state.world, op).expect("an ordinary entity Drill")
}

fn eager(state: &State, op: &Operation) -> Region {
    operation::region_of(&state.world, op).expect("eager preview")
}

#[test]
fn a_new_mesh_with_the_same_facet_count_changes_the_snapshot() {
    let (state, op) = document();
    let w = &state.world;
    let e = model::find_by_name(w, "Block").expect("part");
    let before = snapshot(&state, &op);
    let first = eager(&state, &op);
    let wider = cube(Point3::ZERO, Point3::new(72.0, 60.0, 30.0));
    assert_eq!(model::facets_of(w, &e).expect("facets").len(), wider.facets.len());
    camcraft_app::testkit::land_facets(w, &e, wider.facets);
    let after = snapshot(&state, &op);
    let second = eager(&state, &op);
    assert!(!before.same(&after));
    assert_ne!(first, second);
    // Each pending build still owns the inputs that started it.
    drop(state);
    assert_eq!(before.build(), Some(first));
    assert_eq!(after.build(), Some(second));
}

#[test]
fn the_placement_is_part_of_the_snapshot() {
    let (state, op) = document();
    let w = &state.world;
    let e = model::find_by_name(w, "Block").expect("part");
    let before = snapshot(&state, &op);
    let first = eager(&state, &op);
    let mut loc = model::transform_of(w, &e).unwrap_or_default();
    loc.pos.x += 5.0;
    model::set_transform(w, &e, loc);
    let after = snapshot(&state, &op);
    assert!(!before.same(&after));
    assert_ne!(first, eager(&state, &op));
    assert_eq!(before.build(), Some(first));
    assert_eq!(after.build(), Some(eager(&state, &op)));
}

#[test]
fn replacing_a_hole_changes_the_snapshot_without_changing_the_list_length() {
    let (state, mut op) = document();
    let before = snapshot(&state, &op);
    let first = eager(&state, &op);
    if let OpParams::Drill { holes, .. } = &mut op.params {
        holes[0].xy.y += 8.0;
    }
    let after = snapshot(&state, &op);
    assert!(!before.same(&after));
    assert_ne!(first, eager(&state, &op));
    assert_eq!(before.build(), Some(first));
    assert_eq!(after.build(), Some(eager(&state, &op)));
}

#[test]
fn a_cross_hole_switches_to_the_silhouette_only() {
    let (state, mut op) = document();
    let axial = snapshot(&state, &op);
    if let OpParams::Drill { cross, .. } = &mut op.params {
        cross.push(camcraft_app::drilling::CrossHole {
            origin: Point3::new(60.0, 20.0, 10.0),
            dir: Point3::new(-1.0, 0.0, 0.0),
            radius: 2.0, entry_d: 0.0, floor_d: -10.0, through: false,
        });
    }
    let radial = snapshot(&state, &op);
    assert!(!axial.same(&radial));
    assert_ne!(axial.build(), radial.build());
    assert_eq!(radial.build(), Some(eager(&state, &op)));
    if let OpParams::Drill { cross, .. } = &mut op.params {
        cross[0].radius += 1.0;
    }
    assert!(radial.same(&snapshot(&state, &op)));
}

#[test]
fn the_plane_level_and_feed_can_change_without_a_new_silhouette() {
    let (state, mut op) = document();
    let before = snapshot(&state, &op);
    let level = |op: &Operation| operation::region_z(&state.world, op.setup.as_deref(), Some(&op.src), &op.params);
    if let OpParams::Drill { top_z, .. } = &mut op.params {
        *top_z = Height::fixed(30.0);
    }
    assert_eq!(level(&op), Some(30.0));
    if let OpParams::Drill { top_z, feed, .. } = &mut op.params {
        *top_z = Height::fixed(35.0);
        *feed += 10.0;
    }
    assert_eq!(level(&op), Some(35.0));
    assert!(before.same(&snapshot(&state, &op)));
    assert_eq!(before.build(), Some(eager(&state, &op)));
}

#[test]
fn unsupported_or_earlier_sources_do_not_supply_a_drill_preview() {
    let (state, mut op) = document();
    let eligible = |op: &Operation| DrillPreview::capture(&state.world, op).is_some();
    assert!(eligible(&op));
    op.area.offset = 1.0;
    assert!(!eligible(&op));
    op.area = Default::default();
    op.src = SrcRef::Entity("Gone".into());
    assert!(!eligible(&op));
    op.src = SrcRef::Stock;
    assert!(!eligible(&op));
    op.src = SrcRef::Entity("Block".into());
    op.params = operation::seed_params(OpType::Face.ordinal());
    assert!(!eligible(&op));
}

#[test]
fn the_preview_uses_the_declared_setup_and_follows_alignment_undo() {
    use camcraft_app::commands::{AlignPartToSetup, CreateSetup};
    use camcraft_app::schema::Location;

    let (mut state, mut op) = document();
    let w = &state.world;
    state.history.execute(w, CreateSetup::new(w, Some("Setup1"), None).expect("setup"));
    op.setup = Some("Setup1".into());
    let before = snapshot(&state, &op);
    let at = Location { pos: Point3::new(0.0, 6.0, 0.0), ..Location::default() };
    state.history.execute(w, AlignPartToSetup::new(w, "Setup1", Some(at)).expect("align"));
    let aligned = snapshot(&state, &op);
    assert!(!before.same(&aligned));
    assert_ne!(before.build(), aligned.build());
    assert_eq!(aligned.build(), Some(eager(&state, &op)));
    assert!(state.history.undo(w));
    assert!(before.same(&snapshot(&state, &op)));
}

#[cfg(not(target_arch = "wasm32"))]
mod region_worker {
    use super::*;
    use std::time::{Duration, Instant};

    const NAME: &str = "Contour1";

    fn job() -> (State, Operation) {
        let (mut state, op) = document();
        state.gen_jobs.background = true;
        put(&state, &op);
        (state, op)
    }

    fn put(state: &State, op: &Operation) {
        let e = model::find_by_name(&state.world, NAME).expect("operation");
        e.entity_view(&state.world).set(op.clone());
    }

    fn current(state: &State, op: &Operation) -> (Option<Region>, u64) {
        let (answer, id) = state.frame_cache.drill_regions.read(state, NAME, op).expect("snapshot");
        (answer, id.expect("fill identity"))
    }

    // Only begin publishes a result. The request stays shown until it lands.
    fn finish(state: &State, op: &Operation, id: u64) -> Region {
        let cache = &state.frame_cache.drill_regions;
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            cache.begin();
            let (answer, actual) = current(state, op);
            assert_eq!(id, actual);
            if !cache.pending() {
                let ready = answer.expect("region");
                assert_eq!(ready, eager(state, op));
                assert_eq!(*cache.triangles(id).expect("published fill"), ready.triangles().expect("triangles"));
                return ready;
            }
            assert!(answer.is_none());
            assert!(Instant::now() < deadline, "preview worker did not finish");
            std::thread::yield_now();
        }
    }

    #[test]
    fn still_scenes_and_feed_edits_reuse_the_completed_projection() {
        let (mut state, mut op) = job();
        let (_, costs) = crate::frame_cost::record(|| {
            let (answer, id) = current(&state, &op);
            assert!(answer.is_none());
            assert!(state.frame_cache.drill_regions.pending());
            assert_eq!(current(&state, &op), (None, id), "no mid-scene publication");
            let ready = finish(&state, &op, id);
            let cache = &state.frame_cache.drill_regions;
            let tris = cache.triangles(id).expect("fill");
            for _ in 0..3 {
                cache.begin();
                assert_eq!(current(&state, &op), (Some(ready.clone()), id));
                assert!(Arc::ptr_eq(&tris, &cache.triangles(id).expect("kept fill")));
            }
            if let OpParams::Drill { feed, .. } = &mut op.params {
                *feed += 7.0;
            }
            put(&state, &op);
            assert_eq!(current(&state, &op), (Some(ready.clone()), id));
            state.history.clear();
            assert_eq!(current(&state, &op), (Some(ready), id));
            assert!(!cache.pending());
        });
        let count: u32 = costs.iter().filter(|c| c.name == "region/queue").map(|c| c.count).sum();
        assert_eq!(count, 1);
    }

    #[test]
    fn a_replaced_request_never_publishes_the_old_rim() {
        let (state, mut op) = job();
        let (_, first) = current(&state, &op);
        let old = eager(&state, &op);
        if let OpParams::Drill { holes, .. } = &mut op.params {
            holes[0].xy.x += 8.0;
        }
        put(&state, &op);
        let (answer, next) = current(&state, &op);
        assert!(answer.is_none());
        assert_ne!(first, next);
        let cache = &state.frame_cache.drill_regions;
        assert!(cache.triangles(first).is_none());
        assert!(cache.triangles(next).expect("pending").is_empty());
        assert_ne!(finish(&state, &op, next), old);
        assert!(cache.triangles(first).is_none());
    }

    #[test]
    fn a_hidden_operation_releases_its_pending_projection() {
        let (state, op) = job();
        let (_, id) = current(&state, &op);
        let cache = &state.frame_cache.drill_regions;
        cache.begin();
        // One scene without another read.
        cache.begin();
        assert!(!cache.pending());
        assert!(cache.triangles(id).is_none());
        let (answer, replacement) = current(&state, &op);
        assert!(answer.is_none());
        assert_ne!(id, replacement);
    }
}
