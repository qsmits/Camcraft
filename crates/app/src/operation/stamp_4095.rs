//! The scoped salt of #4095: the smallest length of the deep-hole pecking group went from 0.001 mm to
//! 0.005 mm, because an inch program can write the rapid to a shorter advance stop on the cut depth. A
//! cache whose group states a refused length reads Stale; every other operation keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8279 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether the group of this Drill cannot make a chain any more.
fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Drill { deep_peck: Some(d), peck, .. } if d.refusal(*peck).is_some())
}

/// Write the #4095 salt into `h` where [`applies`] holds.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"deep-peck-smallest-length-4095");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::DeepPeck;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::drilling::{CycleChoice, Hole};
    use crate::geo2d::Point2;
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpStatus, OpType, SrcRef, op_stamp, seed_params, status_of};
    use crate::units::{self, Unit};
    use crate::{model, posting};

    const TOOL: &str = "DR-0600";

    fn params(advance_stop: f64) -> OpParams {
        let mut p = seed_params(OpType::Drill.ordinal());
        let OpParams::Drill { cycle, peck, holes, deep_peck, .. } = &mut p else {
            unreachable!("the seed of a Drill");
        };
        *cycle = CycleChoice::Deep;
        *peck = 3.0;
        *holes = vec![Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 10.0, floor_z: 2.0, through: false, stepped: false }];
        *deep_peck = Some(DeepPeck {
            decrement: 0.0,
            min_peck: 0.0,
            chip_break_depth: 0.0,
            chip_break_retract: 0.0,
            advance_stop,
            start_depth: 0.0,
            preposition_feed: None,
        });
        p
    }

    /// A project of the build before: its path was made with an advance stop of 0.001 mm, and its stamp is the
    /// stamp of that build. It reads Stale now, and also under its own stamp no post takes the path, in either unit.
    #[test]
    fn a_cached_path_with_a_shorter_advance_stop_never_posts() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0))));
        h.execute(&world, SetStock::new(&world, crate::stock::StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 }, Default::default()).expect("stock"));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        h.execute(&world, CreateOperation::new(&world, "D", TOOL, SrcRef::Entity("part".into()), params(0.5)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "D").expect("generate"));
        assert!(posting::program_ops(&world).is_ok(), "{:?}", posting::program_ops(&world).err());
        let e = model::find_by_name(&world, "D").expect("op");
        let mut op = model::operation_of(&world, &e).expect("operation");
        op.params = params(0.001);
        SKIP_SALT.with(|c| c.set(true));
        op.stamp = op_stamp(&world, &op, "D");
        e.entity_view(&world).set(op);
        assert_eq!(status_of(&world, &e), OpStatus::Ok, "the stamp of the build before matches");
        let said: Vec<_> = [Unit::Millimeters, Unit::Inches]
            .into_iter()
            .map(|u| {
                units::set(&world, u);
                posting::program_ops(&world).err().unwrap_or_default()
            })
            .collect();
        SKIP_SALT.with(|c| c.set(false));
        assert!(said[0].contains("D: deep-hole pecking: the advance stop 0.001000 mm is under 0.005 mm"), "{said:?}");
        assert!(said[1].contains("D: deep-hole pecking: the advance stop") && said[1].contains("under 0.00020 in"), "{said:?}");
        assert_eq!(status_of(&world, &e), OpStatus::Stale);
    }

    #[test]
    fn only_a_group_that_is_refused_now_takes_the_salt() {
        assert!(applies(&params(0.001)) && !applies(&params(0.5)));
        assert!(!applies(&seed_params(OpType::Drill.ordinal())));
    }
}
