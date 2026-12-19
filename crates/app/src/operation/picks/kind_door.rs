//! The feature-kind door (#7627): a picked feature that the operation's
//! kind cannot use is refused at the pick, by name, in the one check that
//! `SetOperationGeometry` runs for the viewport and for MCP alike. The
//! refusals that the generation walks would make later are said here,
//! before anything lands in the History; Generate stays the backstop.
//! One arm for each family of kinds, so a new rule is one more arm (the
//! other kinds: #7644).
//!
//! Provenance: our own rule over this crate's selection model (which
//! feature a kind reads); no vendor material.

use flecs_ecs::prelude::World;

use super::super::{FeatureSel, GeoSel, OpParams};

/// The refusal of the first pick in `items` that the kind of `params`
/// cannot use, or `None` when each pick is of a usable type.
#[must_use]
pub fn feature_kind_refusal(world: &World, params: &OpParams, items: &[GeoSel]) -> Option<String> {
    let label = params.kind().info().label;
    let first = |pred: fn(&FeatureSel) -> bool| items.iter().find(|g| pred(&g.feature));
    let name = |g: &GeoSel| crate::pick::geo_label(world, g);
    match params {
        // The hole kinds machine the holes of their list, found on a
        // round wall or a round edge (Detect holes, or a hole pick). A
        // flat face or a point is never a hole, so the kind could never
        // use it: Generate would say "no holes" later.
        OpParams::Drill { .. } | OpParams::Bore { .. } | OpParams::Thread { .. } => {
            let what = match params {
                OpParams::Thread { external: true, .. } => "bosses",
                _ => "holes",
            };
            first(|f| matches!(f, FeatureSel::Face(_) | FeatureSel::Vertex(_))).map(|g| {
                let shape = if matches!(g.feature, FeatureSel::Vertex(_)) { "a point" } else { "a flat face" };
                format!(
                    "{} is {shape} - a {label} operation machines {what}: pick a round wall or a round edge, or use Detect holes",
                    name(g)
                )
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use flecs_ecs::prelude::World;

    use super::feature_kind_refusal;
    use crate::commands::{AddTool, CreateOperation, History, ImportModel, SetOperationGeometry};
    use crate::geometry::{Mesh, Point3};
    use crate::operation::{Carried, FeatureSel, GeoSel, Height, KindInfo, OpParams, OpType, SrcRef};

    fn seeded(ty: OpType) -> OpParams {
        let c = Carried {
            feed: 500.0,
            plunge: 100.0,
            climb: true,
            clearance: Height::fixed(30.0),
            stepover: 1.0,
            stepdown: 2.0,
            top: Height::fixed(20.0),
            bottom: Height::fixed(10.0),
            retract: Height::fixed(25.0),
            tilt: None,
        };
        let row = KindInfo::ALL.iter().find(|r| r.ty == ty).expect("a catalog row");
        (row.seed)(&c)
    }

    /// A 40 x 30 x 20 block, a drill, an end mill, and a Drill and a Bore
    /// on the block - the viewport's own door is `SetOperationGeometry`.
    fn hole_job() -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        let block = crate::accessory::mesh::cuboid(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 30.0, 20.0));
        h.execute(&world, ImportModel::from_mesh("block", Mesh::from_facets(block)));
        for name in ["DR-0500", "EM-0200-2FL"] {
            let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        let src = || SrcRef::Entity("block".into());
        h.execute(&world, CreateOperation::new(&world, "D1", "DR-0500", src(), seeded(OpType::Drill)).expect("drill op"));
        h.execute(&world, CreateOperation::new(&world, "B1", "EM-0200-2FL", src(), seeded(OpType::Bore)).expect("bore op"));
        world
    }

    #[test]
    fn a_flat_face_on_drill_or_bore_is_refused_at_the_pick() {
        let world = hole_job();
        let e = crate::model::find_by_name(&world, "block").expect("the block");
        let features = crate::model::features_of(&world, &e).expect("features");
        let face = features.faces.first().expect("a face").id;
        let pick = vec![GeoSel { entity: "block".into(), feature: FeatureSel::Face(face) }];
        for (op, label) in [("D1", "Drill"), ("B1", "Bore")] {
            let Err(err) = SetOperationGeometry::new(&world, op, pick.clone()) else {
                panic!("{op}: a flat face was taken as a {label} pick");
            };
            let msg = err.to_string();
            assert!(msg.contains("is a flat face") && msg.contains(&format!("a {label} operation machines holes")), "{op}: {msg}");
            assert!(msg.contains("of 'block'"), "the pick is named: {msg}");
        }
    }

    #[test]
    fn the_hole_kinds_refuse_faces_and_points_but_not_round_features() {
        let world = crate::world::new_world();
        let sel = |feature| vec![GeoSel { entity: "block".into(), feature }];
        let face = sel(FeatureSel::Face(Default::default()));
        let point = sel(FeatureSel::Vertex(Default::default()));
        let wall = sel(FeatureSel::Patch(Default::default()));
        let edge = sel(FeatureSel::Chain(Default::default()));
        for ty in [OpType::Drill, OpType::Bore, OpType::Thread] {
            let p = seeded(ty);
            let flat = feature_kind_refusal(&world, &p, &face).expect("a flat face is refused");
            assert!(flat.contains("is a flat face"), "{flat}");
            let dot = feature_kind_refusal(&world, &p, &point).expect("a point is refused");
            assert!(dot.contains("is a point"), "{dot}");
            assert_eq!(feature_kind_refusal(&world, &p, &wall), None, "{ty:?}: a round wall can be a hole");
            assert_eq!(feature_kind_refusal(&world, &p, &edge), None, "{ty:?}: a round edge can be a hole");
        }
        // A kind with no rule for faces keeps taking them.
        assert_eq!(feature_kind_refusal(&world, &seeded(OpType::Pocket), &face), None);
    }
}
