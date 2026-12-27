//! The twin holds what the document holds, and what happens to it does not happen to
//! the document.
//! Provenance: our own tests.

use super::super::census::{Class, rows};
use super::{CARRIED, of};
use crate::commands::{Command, CreateSetup, InsertVise, SetStock, VisePlacement};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::{project, seat_check, vise};

/// A new component of the document stands in the list too. What is not carried is a
/// memo, which the twin makes again, or a count of the window.
#[test]
fn every_value_of_the_census_is_carried() {
    let by_hand = ["Name", "Facets", "StockDef"];
    for r in rows() {
        let has = CARRIED.contains(&r.name) || by_hand.contains(&r.name);
        assert!(has || r.class == Class::Rederived || r.name == "ToolPickerRevisions", "{} is not in the twin", r.name);
    }
}

/// Each example project: the twin has the same values, the same file and the same
/// findings, and its stock has the same count.
#[test]
fn the_twin_of_an_example_is_the_example() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files = vec![dir.join("first-4axis-part.camproj"), dir.join("first-router-part.camproj")];
    files.push(dir.join("catalog/2d/first-part/first-part.camproj"));
    files.push(dir.join("catalog/multiaxis/indexed/indexed.camproj"));
    files.push(dir.join("catalog/turning/bushing/bushing.camproj"));
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let world = crate::world::new_world();
        project::open(&world, &text).expect("opens");
        let twin = of(&world);
        for r in rows() {
            let differs = r.compare.map(|c| c(&world, &twin)).unwrap_or_default();
            assert!(differs.is_empty(), "{}: {differs:?}", file.display());
        }
        assert_eq!(project::save_text(&world).expect("saves"), project::save_text(&twin).expect("saves"), "{}", file.display());
        assert_eq!(seat_check::findings(&world), seat_check::findings(&twin), "{}", file.display());
    }
}

#[test]
fn a_command_on_the_twin_leaves_the_document() {
    let world = crate::world::new_world();
    CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1").apply(&world);
    SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("stock").apply(&world);
    let was = project::save_text(&world).expect("saves");
    let twin = of(&world);
    SetStock::new(&twin, StockShape::Box { dx: 90.0, dy: 50.0, dz: 20.0 }, Location::default()).expect("stock").apply(&twin);
    let p = vise::size("125 mm").expect("125 mm").half_open();
    let fit = InsertVise::new(&twin, &p, Some("Setup1"), VisePlacement::FitStock).expect("fits");
    fit.apply(&twin);
    assert_eq!(project::save_text(&world).expect("saves"), was);
    // Built on the twin, it runs on the document.
    fit.apply(&world);
    assert!(crate::model::find_by_name(&world, fit.name()).is_some());
}
