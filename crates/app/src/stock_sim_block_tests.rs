//! #9632: [`super::block_setup`] names the block that the simulation has, on random chains of
//! setups. The way is read from the questions that the walk of the simulation itself asks.
//! Provenance: our own tests.

use std::cell::RefCell;

use flecs_ecs::prelude::World;

use super::{block_setup, route};
use crate::commands::operation::ReorderSetup;
use crate::commands::{ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, DeleteEntity, History, ImportModel, SetSetupStockSource, SetStock};
use crate::geometry::{Point3, cube};
use crate::operation::{KindInfo, SrcRef, seed_params};
use crate::setup_stock::{self, StockSource};
use crate::stock::StockShape;
use crate::stock_material;
use crate::stock_sim::Planned;
use crate::stock_sim::carry::{Entry, entry, walk};
use crate::tools::WorkMaterial;

thread_local! {
    /// The questions to [`route`]: the setup where the stock is, and the next one.
    pub(super) static ASKED: RefCell<Vec<(Option<String>, Option<String>)>> = const { RefCell::new(Vec::new()) };
}

/// The setup whose block the walk of the simulation has on the first entry of `name`, from the
/// way that it went. `None`: it did not get there.
fn walked(world: &World, name: &str, cuts: &[String]) -> Option<String> {
    let planned: Vec<Planned> = cuts.iter().map(|s| plan(s)).collect();
    ASKED.take();
    let _ = walk(world, &planned, Vec::new(), (None, crate::stock_sim::TiltRead::Exact), false, f64::INFINITY);
    let mut asked = ASKED.take().into_iter();
    let first = asked.next()?;
    let start = route(world, None, first.1.as_deref()).into_iter().next().flatten()?;
    // The block of the start: `first_held_for_carry` takes the stock that this setup stands on.
    let mut on = crate::setup_stock_copy::stands_on(world, &start);
    if start == name {
        return Some(on);
    }
    for (from, to) in asked {
        let mut from = from?;
        for s in route(world, Some(&from), to.as_deref()).into_iter().flatten() {
            match entry(world, Some(&from), Some(&s)) {
                Ok(Entry::NewBlock) => on.clone_from(&s),
                Ok(Entry::Clip) if setup_stock::effective(world, &s) == Some(StockSource::Own) => on.clone_from(&s),
                Ok(_) => {}
                Err(_) => return None,
            }
            if s == name {
                return Some(on);
            }
            from = s;
        }
    }
    None
}

fn plan(setup: &str) -> Planned {
    Planned {
        name: format!("Cut in {setup}"),
        moves: Vec::new(),
        radius: 5.0,
        ball: false,
        cone: None,
        corner: None,
        setup: Some(setup.to_owned()),
        rotary: None,
        lathe: None,
        breaks: Vec::new(),
        walled: false,
        auto_edges: false,
        mark: None,
        electrode: None,
        drill: false,
        undercut: None,
        corner_reliefs: Vec::new(),
        insert_bores: Vec::new(),
    }
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, of: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("a small number") % of
    }
}

/// A chain of three to five setups: own blocks, copies of a datum, blocks that were deleted or
/// changed after the copy, turns, a stock source that the user picked, another order, and an
/// operation in some of them.
fn chain(dice: &mut Dice) -> (World, Vec<String>) {
    let (world, mut h) = (crate::world::new_world(), History::default());
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
    // A setup turns with its part.
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 15.0))));
    let block = |h: &mut History, setup: &str, dz: f64| {
        h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("active"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz }, Default::default()).expect("stock"));
    };
    let count = 3 + dice.roll(3);
    for i in 1..=count {
        let name = format!("Setup{i}");
        let datum = (i > 1 && dice.roll(2) == 0).then(|| format!("Setup{}", 1 + dice.roll(i - 1)));
        h.execute(&world, CreateSetup::new(&world, Some(&name), datum.as_deref()).expect("setup"));
        if datum.is_none() && (i == 1 || dice.roll(4) > 0) {
            block(&mut h, &name, [20.0, 20.0, 30.0][dice.roll(3)]);
        }
    }
    for i in 1..=count {
        let name = format!("Setup{i}");
        match dice.roll(8) {
            0 | 1 => {
                if let Ok(turn) = AlignPartToSetup::angles(&world, &name, [[0.0, 0.0, 90.0], [180.0, 0.0, 0.0]][dice.roll(2)]) {
                    h.execute(&world, turn);
                }
            }
            2 => block(&mut h, &name, 25.0),
            3 if i > 1 => {
                let stock = crate::setup::stock_entity_name(&world, Some(&name));
                if let Ok(gone) = DeleteEntity::new(&world, &stock) {
                    h.execute(&world, gone);
                }
            }
            _ => {}
        }
        let source = [StockSource::Own, StockSource::FromPrevious, StockSource::FromPrevious][dice.roll(3)];
        if dice.roll(3) > 0 && let Ok(source) = SetSetupStockSource::new(&world, &name, source) {
            h.execute(&world, source);
        }
    }
    if dice.roll(3) == 0 && let Ok(order) = ReorderSetup::new(&world, &format!("Setup{}", 1 + dice.roll(count)), dice.roll(count)) {
        h.execute(&world, order);
    }
    let face = KindInfo::ALL.iter().position(|k| k.label == "Face").expect("kind");
    let mut cuts = Vec::new();
    for name in crate::setup::names(&world) {
        h.execute(&world, ActivateSetup::new(&world, Some(&name)).expect("active"));
        if dice.roll(2) == 0 && let Ok(op) = CreateOperation::new(&world, &format!("Op of {name}"), "T", SrcRef::Stock, seed_params(face)) {
            h.execute(&world, op);
            cuts.push(name);
        }
    }
    (world, cuts)
}

#[test]
fn the_block_of_a_setup_is_the_one_that_the_simulation_has() {
    let (mut dice, mut compared, mut taken, mut passed, mut clipped, mut carried) = (Dice(9632), 0, 0, 0, 0, 0);
    for round in 0..900 {
        let (world, cuts) = chain(&mut dice);
        let words = [None, Some(WorkMaterial::MildSteel), Some(WorkMaterial::Brass)];
        for name in crate::setup::names(&world) {
            stock_material::land(&world, &crate::setup::stock_entity_name(&world, Some(&name)), words[dice.roll(3)]);
            stock_material::set_own(&world, &name, dice.roll(4) == 0);
        }
        for (name, material) in stock_material::in_force_each(&world) {
            assert_eq!(material, stock_material::in_force(&world, Some(&name)), "round {round}, {name}");
        }
        for name in &cuts {
            let Some(has) = walked(&world, name, &cuts) else { continue };
            // Where the page says "its own stock" the setup reads that, also where the
            // simulation carries another block in.
            let own = setup_stock::effective(&world, name) != Some(StockSource::FromPrevious);
            carried += usize::from(own && has != *name);
            let has = if own { name.clone() } else { has };
            let of = crate::setup::names(&world);
            let words: Vec<_> = of.iter().map(|n| (n, setup_stock::effective(&world, n), cuts.contains(n))).collect();
            assert_eq!(block_setup(&world, name), has, "round {round}, {name} in {words:?}");
            compared += 1;
            taken += usize::from(has != *name);
            // A setup that takes over, where the simulation clips to its block all the same.
            let from = cuts.iter().take_while(|cut| *cut != name).last();
            let takes = setup_stock::effective(&world, name) == Some(StockSource::FromPrevious);
            clipped += usize::from(takes && from.is_some_and(|from| setup_stock::between(&world, from, name) == StockSource::Own));
            // A walk back from setup to setup names another one here.
            passed += usize::from(crate::setup_stock_copy::stands_on(&world, name) != has);
        }
    }
    println!("compared {compared}, on the block of an earlier setup {taken}, of those past a block between {passed}, clipped {clipped}, its own word {carried}");
    assert!(compared > 1200 && taken > 400 && passed > 20 && clipped > 5 && carried > 5, "{compared} {taken} {passed} {clipped} {carried}");
}
