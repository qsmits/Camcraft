//! A new Groove Rough or Groove Finish on the whole part is held for the
//! material it leaves, and its first note says what to do: a window on the
//! groove alone. The same operation with that window has no finding.
//! Gate map: covers camcraft_app::operation::groove_words.
//! Provenance: our own regression on the grooved bar of `turning_blade`.

use camcraft_app::commands::{CreateOperation, GenerateOperation};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Toolpath;

use crate::turning_blade::blade_world;

fn cut(kind: OpType, window: Option<(f64, f64)>) -> Toolpath {
    let (world, mut history) = blade_world();
    let mut params = seed_params(kind.ordinal());
    if let (OpParams::GrooveRough { top_z, bottom_z, .. } | OpParams::GrooveFinish { top_z, bottom_z, .. }, Some((top, bottom))) = (&mut params, window) {
        (*top_z, *bottom_z) = (Height::fixed(top), Height::fixed(bottom));
    }
    history.execute(&world, CreateOperation::new(&world, "G1", "GT-0200", SrcRef::Entity("bar".into()), params).expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "G1").expect("generate"));
    let e = model::find_by_name(&world, "G1").expect("op");
    model::toolpath_of(&world, &e).expect("path")
}

#[test]
fn a_groove_that_leaves_material_says_what_to_do_and_that_works() {
    for kind in [OpType::GrooveRough, OpType::GrooveFinish] {
        let whole = cut(kind, None);
        assert!(whole.warnings.iter().any(|w| w.blocks_post()), "{kind:?} is held: {:?}", whole.warnings);
        let note = whole.path.notes.first().map_or("", String::as_str);
        assert!(note.contains("set Top and Bottom to the two walls of the groove"), "{kind:?}: {:?}", whole.path.notes);
        let groove = cut(kind, Some((-3.6, -6.8)));
        assert_eq!(groove.warnings, [], "{kind:?}: the window that the note asks for");
        assert!(!groove.path.notes.iter().any(|n| n.contains("Top and Bottom")), "{:?}", groove.path.notes);
    }
}
