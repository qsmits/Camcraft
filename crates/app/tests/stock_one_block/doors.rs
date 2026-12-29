//! #9632: each door through which the material in force of an operation changes. The feeds and
//! the steps only go down with it, and undo gives them back.
//! Provenance: our own tests.

use camcraft_app::commands::turn_places::Places;
use camcraft_app::commands::operation::ReorderSetup;
use camcraft_app::commands::{AlignPartToSetup, ApplyCutRecipe, DeleteSetup, ImportModel, PasteOperation, SetOperationSetup};
use camcraft_app::cut_recipe::CutRecipe;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::OpParams;
use camcraft_app::schema::Operation;

use super::*;

/// Brass at S4000 F240 and steel at S1500 F120.
pub(super) const ROWS: [(Option<WorkMaterial>, f64, f64); 2] = [(STEEL, 1500.0, 120.0), (BRASS, 4000.0, 240.0)];

pub(super) fn op(d: &Doc, name: &str) -> Operation {
    model::find_by_name(&d.w, name).and_then(|e| model::operation_of(&d.w, &e)).expect("operation")
}

/// The speed and the feed of an operation.
pub(super) fn runs(d: &Doc, name: &str) -> (f64, f64) {
    let op = op(d, name);
    let t = model::find_by_name(&d.w, &op.tool).and_then(|e| model::tool_of(&d.w, &e)).expect("tool");
    (posting::posted_rpm_in(&d.w, &op, &t), camcraft_app::cutting::feed_of(&op.params).expect("a feed"))
}

/// `setups` setups with a block of the material each; no operation.
fn blocks(materials: &[Option<WorkMaterial>]) -> Doc {
    let mut d = Doc::empty((4000.0, 800.0), &ROWS);
    for (i, m) in materials.iter().enumerate() {
        d.setup(None);
        d.on(i + 1);
        d.stock();
        if m.is_some() {
            d.material(i + 1, *m);
        }
    }
    d
}

/// A copy of the datum that no operation uses stands between: the simulation goes past it, so
/// its old word is not read.
#[test]
fn an_unused_copy_of_the_datum_does_not_give_its_old_material() {
    let mut d = blocks(&[BRASS]);
    d.setup(Some("Setup1"));
    d.material(1, STEEL);
    d.setup(Some("Setup1"));
    d.source(3, StockSource::FromPrevious);
    for setup in [1, 3] {
        d.on(setup);
        d.face(setup);
    }
    assert_eq!(d.reads(2), BRASS, "the copy has its old word");
    assert_eq!((d.reads(3), runs(&d, "Op3")), (STEEL, (1500.0, 120.0)));
    for setup in [1, 3] {
        d.h.execute(&d.w, GenerateOperation::new(&d.w, &format!("Op{setup}")).expect("generate"));
    }
    let text = posting::post_setup_unwritten(&d.w).expect("the post").program;
    assert!(text.contains("S1500") && !text.contains("S4000"), "{text}");
}

/// The turn moves the places of the slot in the same command.
#[test]
fn a_turn_that_moves_the_places_lowers_the_feed_too() {
    let mut d = Doc::empty((4000.0, 800.0), &ROWS);
    d.h.execute(&d.w, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 15.0))));
    for (i, m) in [BRASS, STEEL].into_iter().enumerate() {
        d.setup(None);
        d.on(i + 1);
        d.stock();
        d.material(i + 1, m);
    }
    d.h.execute(&d.w, AlignPartToSetup::angles(&d.w, "Setup2", [0.0, 0.0, 90.0]).expect("turn"));
    assert_eq!(d.reads(2), BRASS, "it takes over the brass");
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Slot").expect("kind"));
    let t = model::find_by_name(&d.w, "T").and_then(|e| model::tool_of(&d.w, &e)).expect("tool");
    seed_for_tool(&d.w, &mut p, &t);
    let OpParams::Slot { a, b, .. } = &mut p else { panic!("a slot") };
    (a.x, a.y, b.x, b.y) = (5.0, 8.0, 15.0, 8.0);
    d.h.execute(&d.w, CreateOperation::new(&d.w, "Slot", "T", SrcRef::Stock, p).expect("slot"));
    let (before, start) = (op(&d, "Slot"), |d: &Doc| match op(d, "Slot").params {
        OpParams::Slot { a, .. } => (a.x, a.y),
        other => panic!("{other:?}"),
    });
    let from = start(&d);
    assert_eq!(runs(&d, "Slot"), (4000.0, 240.0));
    d.h.execute(&d.w, AlignPartToSetup::new(&d.w, "Setup2", None).expect("back"));
    assert_eq!(d.reads(2), STEEL);
    assert_ne!(start(&d), from, "the places went along");
    assert_eq!(runs(&d, "Slot"), (1500.0, 90.0), "the feed per tooth that ran, under the F120 of the row");
    d.h.undo(&d.w);
    assert_eq!(op(&d, "Slot"), before);
}

/// F300 is the feed of the tool with no material too. A typed one stays F300 or less.
#[test]
fn a_typed_feed_that_equals_a_row_does_not_go_up() {
    let mut d = Doc::empty((4000.0, 300.0), &[(BRASS, 5000.0, 600.0)]);
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, BRASS).expect("the document"));
    d.setup(None);
    d.on(1);
    d.stock();
    d.material(1, STEEL);
    d.face(1);
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op1", &json!({ "feed": 300.0 })).expect("typed"));
    assert_eq!(runs(&d, "Op1"), (4000.0, 300.0));
    d.delete_stock(1);
    assert_eq!(runs(&d, "Op1"), (5000.0, 300.0), "the brass of the document");
    d.on(1);
    d.stock();
    d.material(1, STEEL);
    let (s, f) = runs(&d, "Op1");
    assert!(s == 4000.0 && f <= 300.0, "S{s} F{f}");
}

/// Setup1 is steel, Setup2 has a block of brass and takes over the steel, Setup3 is brass.
fn brass_in_steel() -> Doc {
    let mut d = blocks(&[STEEL, BRASS, BRASS]);
    d.source(2, StockSource::FromPrevious);
    d.on(3);
    d.face(3);
    assert_eq!(runs(&d, "Op3"), (4000.0, 240.0));
    d
}

#[test]
fn an_operation_that_moves_to_another_setup_goes_down_with_the_speed() {
    let mut d = brass_in_steel();
    let before = op(&d, "Op3");
    d.h.execute(&d.w, SetOperationSetup::new(&d.w, "Op3", Some("Setup2")).expect("move"));
    assert_eq!(runs(&d, "Op3"), (1500.0, 90.0));
    d.h.undo(&d.w);
    assert_eq!(op(&d, "Op3"), before);
    d.h.redo(&d.w);
    assert_eq!(runs(&d, "Op3"), (1500.0, 90.0));
}

/// The setup changes between the copy and the paste.
#[test]
fn a_paste_brings_the_speed_of_the_copy() {
    let mut d = blocks(&[STEEL, BRASS]);
    d.on(2);
    d.face(2);
    let mut copy = op(&d, "Op2");
    let places = Places::copy(&d.w, &copy);
    d.source(2, StockSource::FromPrevious);
    let mut notes = Vec::new();
    places.place(&d.w, "Again", &mut copy, &mut notes).expect("place");
    d.h.execute(&d.w, PasteOperation::new(&d.w, "Again", copy, notes).expect("paste"));
    assert_eq!((runs(&d, "Again"), runs(&d, "Op2")), ((1500.0, 90.0), (1500.0, 90.0)));
}

/// A paste where nothing changed keeps each number.
#[test]
fn a_paste_on_the_same_block_is_the_same() {
    let mut d = blocks(&[BRASS]);
    d.face(1);
    let (before, mut copy) = (op(&d, "Op1"), op(&d, "Op1"));
    Places::copy(&d.w, &copy).place(&d.w, "Again", &mut copy, &mut Vec::new()).expect("place");
    assert_eq!(copy, before);
}

/// A recipe that was saved with no material goes on steel.
#[test]
fn a_cut_recipe_without_a_material_is_held_to_the_speed_here() {
    let mut d = Doc::empty((4000.0, 800.0), &ROWS);
    d.setup(None);
    d.on(1);
    d.stock();
    d.face(1);
    let (_, was) = runs(&d, "Op1");
    let recipe = CutRecipe::capture(&d.w, "Op1", "Saved").expect("recipe");
    d.material(1, STEEL);
    d.h.execute(&d.w, ApplyCutRecipe::new(&d.w, &recipe, "Again", SrcRef::Stock).expect("apply"));
    let (s, f) = runs(&d, "Again");
    assert!(s == 1500.0 && f <= was * 1500.0 / 4000.0, "S{s} F{f}, saved at F{was}");
}

/// Setup3 takes what the setups before it leave; `cut`: those with an operation.
fn third_takes(materials: [Option<WorkMaterial>; 2], cut: &[usize]) -> Doc {
    let mut d = blocks(&[materials[0], materials[1], None]);
    d.source(3, StockSource::FromPrevious);
    for setup in cut {
        d.on(*setup);
        d.face(*setup);
    }
    d.on(3);
    d.face(3);
    d
}

fn second_brass(document: Option<WorkMaterial>, first: Option<WorkMaterial>, second: Option<WorkMaterial>) -> Doc {
    let mut d = Doc::empty((4000.0, 800.0), &ROWS);
    if document.is_some() {
        d.h.execute(&d.w, SetWorkMaterial::new(&d.w, document).expect("the document"));
    }
    for (i, m) in [(1, first), (2, second)] {
        d.setup(None);
        d.on(i);
        d.stock();
        if m.is_some() {
            d.material(i, m);
        }
    }
    d.face(2);
    d
}

/// One pick, both laws. The operation of the setup with the stock has the result that it had
/// before this change: a seed goes to the row, also up, and a typed feed stays. The one of the
/// setup that takes over the stock only goes down.
#[test]
fn a_pick_goes_up_for_its_own_stock_and_only_down_for_a_setup_that_takes_it_over() {
    let mut d = blocks(&[STEEL, None]);
    d.source(2, StockSource::FromPrevious);
    for setup in 1..=2 {
        d.on(setup);
        d.face(setup);
    }
    assert_eq!((runs(&d, "Op1"), runs(&d, "Op2")), ((1500.0, 120.0), (1500.0, 120.0)));
    d.material(1, BRASS);
    assert_eq!((runs(&d, "Op1"), runs(&d, "Op2")), ((4000.0, 240.0), (4000.0, 120.0)));
    for op in ["Op1", "Op2"] {
        d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, op, &json!({ "feed": 500.0 })).expect("typed"));
    }
    d.material(1, STEEL);
    assert_eq!((runs(&d, "Op1"), runs(&d, "Op2")), ((1500.0, 500.0), (1500.0, 187.0)));
}

/// Each other door that changes the material. The operation had brass at S4000 F240. A pick for
/// its own stock or for its document gives the F120 of the row, as before.
#[test]
fn each_door_lowers_the_feed_and_undo_gives_it_back() {
    type Door = fn(&mut Doc);
    let doors: [(&str, &str, Doc, f64, Door); 8] = [
        ("the stock source", "Op2", second_brass(None, STEEL, BRASS), 90.0, |d| d.source(2, StockSource::FromPrevious)),
        ("a stock that is deleted", "Op2", second_brass(STEEL, BRASS, BRASS), 90.0, |d| d.delete_stock(2)),
        ("a pick for the stock", "Op2", second_brass(None, STEEL, BRASS), 120.0, |d| d.h.execute(&d.w, SetStockMaterial::new(&d.w, STEEL).expect("steel"))),
        ("a pick for the stock that it takes over", "Op3", third_takes([BRASS, None], &[1]), 90.0, |d| d.material(1, STEEL)),
        ("a pick for the document", "Op2", second_brass(BRASS, None, None), 120.0, |d| d.h.execute(&d.w, SetWorkMaterial::new(&d.w, STEEL).expect("steel"))),
        ("the cut between is deleted", "Op3", third_takes([STEEL, BRASS], &[1, 2]), 90.0, |d| d.h.execute(&d.w, DeleteOperation::new(&d.w, "Op2").expect("delete"))),
        ("the cut between is off", "Op3", third_takes([STEEL, BRASS], &[1, 2]), 90.0, |d| d.h.execute(&d.w, EditOperationParams::with_suppressed(&d.w, "Op2", true).expect("off"))),
        ("a cut between is made", "Op3", third_takes([BRASS, STEEL], &[1]), 90.0, |d| {
            d.h.execute(&d.w, ActivateSetup::new(&d.w, Some("Setup2")).expect("active"));
            d.face(2);
        }),
    ];
    for (what, name, mut d, feed, door) in doors {
        let before = op(&d, name);
        assert_eq!(runs(&d, name), (4000.0, 240.0), "{what}");
        door(&mut d);
        assert_eq!(runs(&d, name), (1500.0, feed), "{what}");
        let after = op(&d, name);
        d.h.undo(&d.w);
        assert_eq!(op(&d, name), before, "{what}: undo");
        d.h.redo(&d.w);
        assert_eq!(op(&d, name), after, "{what}: redo");
    }
}

/// Setup2, whose brass is taken over, is deleted. The block is the steel of Setup1 then.
#[test]
fn a_setup_that_is_deleted_lowers_the_feed_of_the_next_one() {
    let mut d = third_takes([STEEL, BRASS], &[]);
    let before = op(&d, "Op3");
    assert_eq!((d.reads(3), runs(&d, "Op3")), (BRASS, (4000.0, 240.0)));
    d.h.execute(&d.w, DeleteSetup::new(&d.w, "Setup2").expect("delete"));
    assert_eq!((d.reads(3), runs(&d, "Op3")), (STEEL, (1500.0, 90.0)));
    d.h.undo(&d.w);
    assert_eq!(op(&d, "Op3"), before);
}

/// Another order of the setups. One that changes the setup before the one that takes over is
/// refused. One further back is not: the last cut is in steel now.
#[test]
fn another_order_of_the_setups_lowers_the_feed() {
    let mut d = blocks(&[None, STEEL, BRASS, None, None]);
    d.source(5, StockSource::FromPrevious);
    for setup in [2, 3, 5] {
        d.on(setup);
        d.face(setup);
    }
    let before = op(&d, "Op5");
    assert_eq!((d.reads(5), runs(&d, "Op5")), (BRASS, (4000.0, 240.0)));
    assert!(ReorderSetup::new(&d.w, "Setup3", 3).is_err());
    d.h.execute(&d.w, ReorderSetup::new(&d.w, "Setup3", 1).expect("the order"));
    assert_eq!((d.reads(5), runs(&d, "Op5")), (STEEL, (1500.0, 90.0)));
    d.h.undo(&d.w);
    assert_eq!(op(&d, "Op5"), before);
}

/// Setup2 kept its own material from a project of before. The file says so by itself, also when
/// both readings are the same at the moment of the save.
#[test]
fn a_setup_that_keeps_its_own_material_keeps_it_after_a_save_with_one_material() {
    let mut d = second_brass(BRASS, STEEL, None);
    let mut file: Value = serde_json::from_str(&project::save_text(&d.w).expect("save")).expect("json");
    let setup = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2").expect("Setup2");
    setup["setup"]["stock_source"] = json!("from_previous");
    d = Doc::open(&file.to_string());
    assert_eq!((d.reads(1), d.reads(2)), (STEEL, BRASS));
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, STEEL).expect("steel"));
    assert_eq!((d.reads(1), d.reads(2)), (STEEL, STEEL));
    let mut again = Doc::open(&project::save_text(&d.w).expect("save"));
    for d in [&mut d, &mut again] {
        d.h.execute(&d.w, SetWorkMaterial::new(&d.w, BRASS).expect("brass"));
        assert_eq!((d.reads(1), d.reads(2)), (STEEL, BRASS));
    }
}
