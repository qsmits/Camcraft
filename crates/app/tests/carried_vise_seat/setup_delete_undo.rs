//! A deleted setup comes back whole, also when the next setup takes over its stock:
//! the zeros with their source, the copies as copies, the seats, the poses, the paths.
//! The single marker is also in `taken_over` and in `setup_stock_copy`.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::commands::{DeleteEntity, DeleteSetup, SetSetupStockSource, SetWcsOrigin};
use camcraft_app::schema::{CopiedStock, ZeroSource};
use camcraft_app::setup;
use camcraft_app::setup_stock::{self, StockSource};
use flecs_ecs::core::EntityViewGet;

/// One line for each thing that an undo has to give back.
fn all(world: &World) -> Vec<String> {
    let mut out: Vec<String> = model::named_entities(world)
        .into_iter()
        .map(|(name, e)| {
            let v = e.entity_view(world);
            let path = model::toolpath_of(world, &e).map(|t| format!("{t:?}"));
            format!(
                "{name}: at {:?} zero {:?} copy {} stock {:?} path {path:?}",
                model::transform_of(world, &e),
                v.try_get::<&ZeroSource>(|z| *z),
                v.has(CopiedStock),
                model::stock_def_of(world, &e),
            )
        })
        .collect();
    out.sort();
    out.extend(seat_check::findings(world).iter().map(|f| format!("{f:?}")));
    out
}

fn same(now: &[String], then: &[String], what: &str) {
    for (a, b) in now.iter().zip(then) {
        assert!(a == b, "{what}:\n now {}\nthen {}", a.chars().take(600).collect::<String>(), b.chars().take(600).collect::<String>());
    }
    assert_eq!(now.len(), then.len(), "{what}");
}

/// Setup1 and Setup2, which takes over its stock: each with the part turned, a
/// work zero, a vise and a path. The vise of Setup2 is not seated right.
/// `own`: a setup before them, so that also Setup1 has a stock and a zero of its own.
fn job(own: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 27.0))));
    h.execute(&world, SetStock::new(&world, RAW, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    if own {
        h.execute(&world, CreateSetup::new(&world, Some("Before"), None).expect("Before"));
    }
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), own.then_some("Before")).expect("Setup1"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup1", AlignPreset::FlipX).expect("turn"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipY).expect("turn"));
    for (name, source) in [("Setup1", StockSource::Own), ("Setup2", StockSource::FromPrevious)] {
        // The first setup always starts from its own stock.
        if setup_stock::effective(&world, name).is_some_and(|now| now != source) {
            h.execute(&world, SetSetupStockSource::new(&world, name, source).expect(name));
        }
    }
    for name in ["Setup1", "Setup2"] {
        activate(&world, &mut h, name);
        let top = setup_stock::effective_stock_aabb(&world, Some(name)).expect("stock").max.z;
        op(&world, &mut h, &format!("Top{name}"), SrcRef::Stock, face(top - 1.0));
        let zero = SetWcsOrigin::new(&world, at(0.0, 0.0, top)).expect("zero");
        h.execute(&world, if name == "Setup2" { zero.with_stock_source(&world, Some(name)) } else { zero });
        let vise = InsertVise::new(&world, &low_vise(12.0).with_opening(53.72), Some(name), VisePlacement::At(at(0.0, 26.86, -7.0))).expect("vise");
        h.execute(&world, vise);
    }
    (world, h)
}

#[test]
fn deleted_setups_come_back_whole_by_undo_redo_and_a_saved_file() {
    for own in [false, true] {
        let (world, mut h) = job(own);
        let first = all(&world);
        // Nothing here is compared empty.
        let zero = |s: &str| setup::wcs_entity(&world, Some(s)).and_then(|e| e.entity_view(&world).try_get::<&ZeroSource>(|z| *z));
        assert!(zero("Setup2").is_some_and(|z| z.stock && z.signature.is_some()) && zero("Setup1") != zero("Setup2"), "{:?} {:?}", zero("Setup1"), zero("Setup2"));
        assert!(!setup_stock::has_declared_stock(&world, Some("Setup2")), "a copy");
        for s in ["Setup1", "Setup2"] {
            let found = seat_check::findings(&world);
            assert!(found.iter().any(|f| f.setup == s), "{own}: a seat answer in {s}: {found:?}");
            assert!(setup::def_of(&world, s).is_some_and(|d| d.part_alignment.is_some()), "{s} is turned");
        }

        // A setup goes when no operation is left in it.
        let mut before = Vec::new();
        for name in ["Setup1", "Setup2"] {
            before.push(all(&world));
            h.execute(&world, DeleteEntity::new(&world, &format!("Top{name}")).expect("its cut goes"));
            before.push(all(&world));
            let stock = setup::stock_entity_name(&world, Some(name));
            h.execute(&world, DeleteSetup::new(&world, name).expect("the empty setup goes"));
            assert!(!setup::exists(&world, name));
            assert_eq!(model::find_by_name(&world, &stock).is_none(), own || name == "Setup2", "{name}: its own stock {stock} goes with it");
        }
        let gone = all(&world);
        for round in 0..2 {
            for (i, then) in before.iter().enumerate().rev() {
                assert!(h.undo(&world));
                same(&all(&world), then, &format!("own {own}, round {round}, undo to step {i}"));
            }
            same(&all(&world), &first, "all undone");
            if round == 0 {
                for then in before.iter().skip(1).chain([&gone]) {
                    assert!(h.redo(&world));
                    same(&all(&world), then, &format!("own {own}, redo"));
                }
            }
        }

        let text = project::save_text(&world).expect("save");
        let opened = new_world();
        project::open(&opened, &text).expect("open");
        same(&all(&opened), &first, "saved after the undo and opened");
    }
}
