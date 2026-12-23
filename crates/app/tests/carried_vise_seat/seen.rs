//! #8305: what the document cannot judge, the user can check at the machine.
//! The word makes the line go, and a change of the stock, the part or a fixture
//! brings it back.
//! Provenance: our own fixtures over plain bar and vise practice.

use super::*;

use camcraft_app::commands::{ConfirmHang, EditOperationParams, MoveFixture};

fn confirm(world: &World, h: &mut History, name: &str) {
    let cmd = ConfirmHang::new(world, name).expect("it can be checked by eye");
    h.execute(world, cmd);
}

#[test]
fn an_imported_vise_is_quiet_after_a_look_until_something_changes() {
    let (world, mut h, plate) = plated(-60.0, 150.0);
    let p = Point3::new;
    import(&world, &mut h, "My vise", &[(p(-40.0, -60.0, -60.0), p(40.0, 60.0, 0.0))]);
    let said = || seat_check::findings(&world);
    assert!(!said().is_empty() && said().iter().all(|f| f.by_eye() && f.text().contains("Look at the machine")), "{:?}", said());
    confirm(&world, &mut h, "My vise");
    assert!(said().is_empty(), "{:?}", said());

    // The vise or the plate moves, and a deeper cut ahead: it asks again.
    for name in ["My vise", plate.as_str()] {
        let pos = pose(&world, name);
        let to = Location { pos: Point3::new(pos.x + 1.0, pos.y, pos.z), ..Location::default() };
        h.execute(&world, MoveFixture::new(&world, name, to).expect("move"));
        assert!(!said().is_empty(), "{name} moved");
        assert!(h.undo(&world) && said().is_empty(), "and back: {:?}", said());
    }
    h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("edit"));
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("generate"));
    assert!(!said().is_empty(), "the stock changed");
}

#[test]
fn a_lying_bar_that_was_cut_is_held_until_a_look_at_the_machine() {
    let (world, mut h, _) = uncut::lying(60.0, 120.0);
    activate(&world, &mut h, "Setup1");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    // The bar reaches from Z -16.5 to 43.5: a flat 5 deep.
    op(&world, &mut h, "Flat", SrcRef::Stock, face(38.5));
    activate(&world, &mut h, "Setup2");
    let cmd = InsertVise::new(&world, &low_vise(40.0).with_opening(60.0), Some("Setup2"), VisePlacement::At(at(0.0, 30.0, 0.0))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && found[0].fixture == name && found[0].what.contains("side faces are read to"), "{found:?}");
    assert!(found[0].by_eye() && !found[0].seats(), "{found:?}");
    confirm(&world, &mut h, &name);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
    h.execute(&world, EditOperationParams::new(&world, "Flat", face(37.0)).expect("edit"));
    h.execute(&world, GenerateOperation::new(&world, "Flat").expect("generate"));
    assert_eq!(of(&world, Level::Hold).len(), 1, "a deeper flat asks again");
}

#[test]
fn a_look_does_not_answer_a_gap_that_the_document_knows() {
    let (world, _, plate) = plated(-2.0, 150.0);
    let found = of(&world, Level::Hold);
    assert!(found.len() == 1 && !found[0].by_eye(), "{found:?}");
    assert!(ConfirmHang::new(&world, &plate).is_ok(), "the word for the height is another one");
}
