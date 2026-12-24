//! #8305: a setup that takes over the stock keeps an own copy, which does not follow
//! the block that it was copied from. Nothing reads the copy: a zero, a height, a
//! profile and the first cut stand on the source.
//! Provenance: our own fixtures over plain milling and lathe practice.

use super::*;

use camcraft_app::commands::{DeleteEntity, DeleteSetup, SetSetupStockSource, SetWcsOrigin};
use camcraft_app::geometry::Aabb;
use camcraft_app::operation::resolve_height;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::{setup_origin, sketch, stock_sim};

fn boxed(dz: f64) -> StockShape {
    StockShape::Box { dx: 60.0, dy: 60.0, dz }
}

/// Three setups with a copy of a block 20 high each, that take over the stock; then
/// the block of Setup1 is corrected to 19.
fn corrected(preset: Option<AlignPreset>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 15.0))));
    h.execute(&world, SetStock::new(&world, boxed(20.0), Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    for (name, from) in [("Setup2", "Setup1"), ("Setup3", "Setup2")] {
        h.execute(&world, CreateSetup::new(&world, Some(name), Some(from)).expect(name));
    }
    if let Some(p) = preset {
        for name in ["Setup2", "Setup3"] {
            h.execute(&world, AlignPartToSetup::preset(&world, name, p).expect("turn"));
        }
    }
    for name in ["Setup2", "Setup3"] {
        if setup_stock::effective(&world, name) != Some(StockSource::FromPrevious) {
            h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::FromPrevious).expect("takes it over"));
        }
    }
    activate(&world, &mut h, "Setup1");
    h.execute(&world, SetStock::new(&world, boxed(19.0), Location::default()).expect("19 high"));
    activate(&world, &mut h, "Setup2");
    (world, h)
}

fn high(b: &Aabb) -> f64 {
    b.max.z - b.min.z
}

#[test]
fn an_old_copy_is_read_by_nothing() {
    for preset in [None, Some(AlignPreset::FlipX)] {
        let (world, mut h) = corrected(preset);
        let s2 = Some("Setup2");
        let real = setup_stock::effective_stock_aabb(&world, s2).expect("the source");
        assert!(near(high(&real), 19.0), "{preset:?}: {real:?}");
        let b = held_stock::reference(&world, s2).expect("known").expect("a block").bounds;
        assert!(near(b.max.z, real.max.z) && near(b.min.z, real.min.z), "{preset:?}: the zero and the hole tops: {b:?}, not {real:?}");
        let face = sketch::stock_face(&world, s2).expect("flat").expect("a face");
        assert!(near(face.pos.z, real.max.z), "{preset:?}: a profile lies at {}", face.pos.z);
        let top = resolve_height(&world, s2, None, Height { reference: camcraft_app::operation::HeightReference::TopOfStock, offset: 0.0 });
        assert!(top.is_some_and(|z| near(z, real.max.z)), "{preset:?}: {top:?}");
        let (lo, hi) = stock_sim::stock_bounds(&world, s2).expect("bounds");
        assert!(near(hi.z, real.max.z) && near(lo.z, real.min.z), "{preset:?}: the simulation starts at {lo:?} {hi:?}");

        let top = camcraft_app::stock_fit::part_bounds(&world, s2).expect("the part").max.z;
        // A first cut in Setup2 beside the middle: Setup3 takes over 19, not 20.
        op(&world, &mut h, "Sides", SrcRef::Entity("part".into()), contour(top, top - 5.0));
        let all = held_stock::held(&world, Some("Setup3")).expect("known").expect("carried").whole().expect("box");
        assert!(near(high(&all), 19.0), "{preset:?}: Setup3 takes over {all:?}");
        let i = setup_stock::incoming(&world, "Setup3").expect("known");
        assert!(near(i.max[2] - i.min[2], 19.0), "{preset:?}: {i:?}");
        // The sheet for the man at the machine has the block that comes in, and no other.
        let sheet = camcraft_app::setup_sheet::render(&world, s2).expect("sheet");
        let stock = sheet.split("STOCK\n").nth(1).and_then(|s| s.split("\n\n").next()).unwrap_or_default().to_owned();
        assert!(stock.contains("Z 19.000") && !stock.contains("20.000") && !stock.contains("Setup2/Stock"), "{preset:?}: {stock}");
    }
}

/// The copy of Setup2 is 20 high and its source is 10 now. A cut at Z12 over the
/// part, which is 15 high, is in the air for the source and in the part for the
/// copy. The gate reads both, and the stricter one counts.
#[test]
fn a_program_must_pass_the_simulation_with_the_old_copy_too() {
    let deep = |world: &World| camcraft_app::posting::verification_gate(world).into_iter().filter(|p| p.contains("the copy of the stock that a setup kept")).collect::<Vec<_>>();
    for (now, held) in [(20.0, false), (10.0, true)] {
        let (world, mut h) = corrected(None);
        activate(&world, &mut h, "Setup1");
        h.execute(&world, SetStock::new(&world, boxed(now), Location::default()).expect("the source"));
        activate(&world, &mut h, "Setup2");
        op(&world, &mut h, "Slot", SrcRef::Stock, contour(16.0, 12.0));
        let gate = camcraft_app::posting::verification_gate(&world);
        assert_eq!(!deep(&world).is_empty(), held, "source {now}: {gate:?}");
    }
}

#[test]
fn a_zero_keeps_its_review_when_the_setup_that_left_the_stock_is_deleted() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 15.0))));
    h.execute(&world, SetStock::new(&world, boxed(20.0), Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("takes it over"));
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(18.0));
    activate(&world, &mut h, "Setup2");
    let zero = SetWcsOrigin::new(&world, at(0.0, 0.0, 18.0)).expect("zero").with_stock_source(&world, Some("Setup2"));
    h.execute(&world, zero);
    let review = || setup_origin::review(&world, Some("Setup2"));
    assert!(review().is_none(), "placed on the milled face: {:?}", review());
    h.execute(&world, DeleteEntity::new(&world, "Top").expect("the cut goes"));
    assert!(review().is_some_and(|r| r.contains("2.000 mm below the top")), "{:?}", review());
    h.execute(&world, DeleteSetup::new(&world, "Setup1").expect("the empty setup goes"));
    assert!(review().is_some_and(|r| r.contains("2.000 mm below the top")), "{:?}", review());
    assert!(h.undo(&world) && h.undo(&world) && review().is_none(), "{:?}", review());
}

#[test]
fn a_deleted_setup_comes_back_with_its_copy_as_a_copy() {
    let (world, mut h) = corrected(None);
    let copied = || !setup_stock::has_declared_stock(&world, Some("Setup3"));
    assert!(copied());
    h.execute(&world, DeleteSetup::new(&world, "Setup3").expect("delete"));
    assert!(h.undo(&world) && copied(), "nobody edited it");
}

/// A bar of 40 faced in Setup1, held in a collet that is closed on it in Setup2.
#[test]
fn a_collet_on_a_cut_bar_is_judged_by_its_drawn_flats() {
    for off in [0.0, 0.5] {
        let (world, mut h) = bare(
            Some(cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 48.0))),
            None,
            StockShape::Cylinder { diameter: 40.0, height: 50.0 },
        );
        let small = catalog().into_iter().filter(|(_, t)| (t.diameter - 5.0).abs() < 1.5).map(|(n, t)| (n.to_owned(), t)).find(|(n, _)| n.starts_with("EM-")).expect("a small end mill");
        h.execute(&world, AddTool::new(&world, &small.0, small.1.clone()).expect("tool"));
        if setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("takes it over"));
        }
        let cut = |h: &mut History, setup: &str, name: &str, z: f64| {
            activate(&world, h, setup);
            let mut p = face(z);
            if let OpParams::Face { stepover, clearance_z, .. } = &mut p {
                (*stepover, *clearance_z) = (2.0, Height::fixed(70.0));
            }
            h.execute(&world, CreateOperation::new(&world, name, &small.0, SrcRef::Stock, p).expect(name));
            h.execute(&world, GenerateOperation::new(&world, name).expect(name));
        };
        cut(&mut h, "Setup1", "Top", 49.0);
        activate(&world, &mut h, "Setup2");
        let collet = Accessory::default_of("collet_chuck").expect("collet");
        let cmd = InsertAccessory::new(&world, &collet, Some("Setup2"), AccessoryPlacement::OnStock).expect("fits");
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        if off != 0.0 {
            let to = pose(&world, &name);
            h.execute(&world, camcraft_app::commands::MoveFixture::new(&world, &name, at(to.x + off, to.y, to.z)).expect("move"));
        }
        cut(&mut h, "Setup2", "Next", 48.0);
        let inside = posting::verification_gate(&world).into_iter().filter(|p| p.contains("stands inside the stock")).count();
        assert!(inside > 0, "{off} off, tool {}: {:?}", small.0, posting::verification_gate(&world));
    }
}
