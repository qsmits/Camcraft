//! #9632: a typed number is no start value of a tool, a pick leaves the others alone, the page and
//! the simulation both name the block, and the edges of the tool count.
//! Provenance: our own tests.

use camcraft_app::commands::operation::remember;
use camcraft_app::commands::turn_places::Places;
use camcraft_app::commands::{AlignPartToSetup, ChangeTool, ImportModel, PasteOperation};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::OpParams;

use super::doors::{ROWS, op, runs};
use super::*;

fn typed(d: &mut Doc, name: &str, patch: Value) {
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, name, &patch).expect("typed"));
}

fn steps(d: &Doc, name: &str) -> (Option<f64>, f64) {
    let OpParams::Face { stepdown, stepover, .. } = op(d, name).params else { panic!("a Face") };
    (stepdown, stepover)
}

/// F200 is typed in brass. In the steel of the document its feed per tooth gives F100, and that
/// is the feed of the row. In brass again it does not go up: not to the F600 of the row, and not
/// above the F100 that stands.
#[test]
fn a_typed_feed_that_comes_down_to_a_row_does_not_go_up_at_a_pick() {
    let mut d = Doc::empty((3000.0, 900.0), &[(STEEL, 2000.0, 100.0), (BRASS, 4000.0, 600.0)]);
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, STEEL).expect("the document"));
    d.setup(None);
    d.on(1);
    d.stock();
    d.material(1, BRASS);
    d.face(1);
    typed(&mut d, "Op1", json!({ "feed": 200.0 }));
    d.delete_stock(1);
    assert_eq!(runs(&d, "Op1"), (2000.0, 100.0));
    d.on(1);
    d.stock();
    d.material(1, BRASS);
    assert_eq!(runs(&d, "Op1"), (4000.0, 100.0));
}

/// The same for steps, and for a feed that already is the one of the new row.
#[test]
fn a_typed_step_that_equals_a_row_stays() {
    let mut d = Doc::empty((4000.0, 800.0), &[]);
    let t = model::find_by_name(&d.w, "T").and_then(|e| model::tool_of(&d.w, &e)).expect("tool");
    let row = |m, s, f, down, over| CuttingRow { stepdown: Some(down), stepover: Some(over), ..CuttingRow::plain(m, s, f) };
    let t = Tool { cutting: vec![row(STEEL, 4000.0, 200.0, 0.7, 2.0), row(BRASS, 4000.0, 600.0, 3.0, 6.0)], ..t };
    d.h.execute(&d.w, ChangeTool::new(&d.w, "T", t).expect("rows"));
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, STEEL).expect("the document"));
    d.setup(None);
    d.on(1);
    d.stock();
    d.material(1, BRASS);
    d.face(1);
    typed(&mut d, "Op1", json!({ "feed": 200.0, "stepdown": 0.7, "stepover": 2.0 }));
    d.delete_stock(1);
    assert_eq!((runs(&d, "Op1").1, steps(&d, "Op1")), (200.0, (Some(0.7), 2.0)));
    d.on(1);
    d.stock();
    d.material(1, BRASS);
    assert_eq!((runs(&d, "Op1").1, steps(&d, "Op1")), (200.0, (Some(0.7), 2.0)));
}

/// Setup2 takes over the brass of Setup1, and its own stock states nothing. The document gets
/// steel: that is not the material of its operation.
#[test]
fn a_pick_for_the_document_does_not_touch_an_operation_on_another_material() {
    let mut d = Doc::empty((8000.0, 800.0), &[(STEEL, 8000.0, 600.0), (BRASS, 8000.0, 1600.0)]);
    for i in 1..=2 {
        d.setup(None);
        d.on(i);
        d.stock();
    }
    d.material(1, BRASS);
    d.on(2);
    d.face(2);
    typed(&mut d, "Op2", json!({ "feed": 1200.0 }));
    d.source(2, StockSource::FromPrevious);
    let before = op(&d, "Op2");
    assert_eq!((d.reads(2), runs(&d, "Op2")), (BRASS, (8000.0, 1200.0)));
    d.h.execute(&d.w, SetWorkMaterial::new(&d.w, STEEL).expect("the document"));
    assert_eq!((d.reads(2), op(&d, "Op2")), (BRASS, before));
}

/// Setup1 is turned, and nobody picked a stock source. Setup3 holds the part as Setup2 does, so
/// its page says that it has its own stock. The simulation comes from Setup1 and carries that
/// block. The two do not agree, so the own word of Setup3 counts.
#[test]
fn a_setup_that_starts_from_its_own_stock_reads_its_own_material() {
    let mut d = Doc::empty((4000.0, 800.0), &ROWS);
    d.h.execute(&d.w, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 15.0))));
    for (i, m) in [(1, BRASS), (2, STEEL), (3, STEEL)] {
        d.setup(None);
        d.on(i);
        d.stock();
        d.material(i, m);
    }
    d.h.execute(&d.w, AlignPartToSetup::angles(&d.w, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    for setup in [1, 3] {
        d.on(setup);
        d.face(setup);
    }
    assert_eq!(camcraft_app::setup_stock::effective(&d.w, "Setup3"), Some(StockSource::Own));
    assert_eq!((d.reads(3), runs(&d, "Op3")), (STEEL, (1500.0, 120.0)));
}

/// The tool has four edges at the copy and two at the paste.
#[test]
fn a_paste_brings_the_edges_of_the_copy() {
    let mut d = Doc::empty((4000.0, 800.0), &ROWS);
    for (i, m) in [(1, STEEL), (2, BRASS)] {
        d.setup(None);
        d.on(i);
        d.stock();
        d.material(i, m);
    }
    d.face(2);
    typed(&mut d, "Op2", json!({ "feed": 240.0 }));
    let mut copy = remember(&d.w, &op(&d, "Op2"));
    let places = Places::copy(&d.w, &copy);
    let t = model::find_by_name(&d.w, "T").and_then(|e| model::tool_of(&d.w, &e)).expect("tool");
    assert_eq!(t.flutes, Some(4));
    let cutting = vec![CuttingRow::plain(STEEL, 2000.0, 120.0), CuttingRow::plain(BRASS, 8000.0, 240.0)];
    d.h.execute(&d.w, ChangeTool::new(&d.w, "T", Tool { flutes: Some(2), cutting, ..t }).expect("two edges"));
    d.source(2, StockSource::FromPrevious);
    let mut notes = Vec::new();
    places.place(&d.w, "Again", &mut copy, &mut notes).expect("place");
    d.h.execute(&d.w, PasteOperation::new(&d.w, "Again", copy, notes).expect("paste"));
    // 0.015 mm per tooth: 240 / (4000 x 4) = 60 / (2000 x 2).
    assert_eq!(runs(&d, "Again"), (2000.0, 60.0));
}
