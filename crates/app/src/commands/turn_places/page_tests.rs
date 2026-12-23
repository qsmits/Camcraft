//! Gate map: camcraft_app::commands::turn_places, operation::material_holes.
//! Provenance: CamCraft's turn and B-rep hole-centre rules on a round through wall.

use std::sync::Arc;

use camcraft_geometry::brep_faces::{BodyKind, BodySpan, BrepFace, BrepFaces, FaceSurface};
use camcraft_geometry::face_ranges::FacetRange;
use flecs_ecs::prelude::{Entity, World};

use super::{Location, Operation, Places, Point3, SrcRef, holes::Recognised};
use crate::commands::{AlignPartToSetup, CreateSetup, History};
use crate::geometry::Triangle;
use crate::operation::{OpType, seed_params};
use crate::{brep_faces, model, operation, setup_align, world::new_world};

// One inward-facing cylindrical wall. Its axis turns from Z to X.
fn wall(radius: f64) -> Vec<Triangle> {
    let point = |i: i32, z| {
        let angle = -std::f64::consts::TAU * f64::from(i % 48) / 48.0;
        Point3::new(radius * angle.cos(), radius * angle.sin(), z)
    };
    (0..48).flat_map(|i| {
        let (a, b) = (point(i, 0.0), point(i + 1, 0.0));
        let (c, d) = (point(i + 1, 10.0), point(i, 10.0));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    }).collect()
}

fn drill(w: &World) -> (Entity, Operation) {
    let entity = model::spawn(w, "Part");
    model::set_facets(w, &entity, wall(2.0).into());
    model::set_location(w, &entity, Point3::new(8.0, -6.0, 3.0));
    let op = Operation {
        tool: "DR-0400".into(),
        src: SrcRef::Entity("Part".into()),
        params: seed_params(OpType::Drill.ordinal()),
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
        origins: Default::default(),
    };
    (entity, op)
}

fn snapshot(w: &World, op: &Operation) -> (Places, Recognised) {
    let setup = op.setup.as_deref();
    let eager = Recognised(
        operation::holes_of(w, setup, &op.src).expect("axial"),
        operation::cross_holes_of(w, setup, &op.src).expect("cross"),
    );
    (Places::page(w, op), eager)
}

fn check(page: &Places, eager: &Recognised) {
    let actual = page.recognised();
    assert_eq!(actual.0, eager.0);
    assert_eq!(actual.1, eager.1);
    assert!(std::ptr::eq(actual, page.recognised()));
}

#[test]
fn the_setup_turn_changes_axial_to_cross_only_for_the_new_page() {
    let w = new_world();
    let mut history = History::default();
    history.execute(&w, CreateSetup::new(&w, None, None).expect("setup"));
    let (_, mut op) = drill(&w);
    op.setup = Some("Setup1".into());
    let (before, axial) = snapshot(&w, &op);
    assert_eq!((axial.0.len(), axial.1.len()), (1, 0));
    let rot = setup_align::rotation_from_angles([0.0, 90.0, 0.0]).expect("quarter turn");
    let at = Location { rot, ..Location::default() };
    history.execute(&w, AlignPartToSetup::new(&w, "Setup1", Some(at)).expect("align"));
    let (after, cross) = snapshot(&w, &op);
    assert_eq!((cross.0.len(), cross.1.len()), (0, 1));
    assert!(before.moved(&w, &op));
    assert!(history.undo(&w));
    check(&after, &cross);
    check(&before, &axial);
}

#[test]
fn a_new_model_location_does_not_move_the_open_pages_hole() {
    let w = new_world();
    let (part, op) = drill(&w);
    let (before, initial) = snapshot(&w, &op);
    model::set_location(&w, &part, Point3::new(30.0, 4.0, -2.0));
    let (after, moved) = snapshot(&w, &op);
    assert_ne!(initial.0, moved.0);
    check(&before, &initial);
    check(&after, &moved);
}

#[test]
fn replacing_the_same_number_of_facets_does_not_replace_the_old_wall() {
    let w = new_world();
    let (part, op) = drill(&w);
    let (before, initial) = snapshot(&w, &op);
    model::set_facets(&w, &part, wall(3.0).into());
    let (after, wider) = snapshot(&w, &op);
    assert!(!before.moved(&w, &op));
    assert_ne!(initial.0, wider.0);
    drop(w);
    check(&after, &wider);
    check(&before, &initial);
}

#[test]
fn the_page_keeps_its_own_cylinder_face_for_centre_refinement() {
    let w = new_world();
    let (part, op) = drill(&w);
    let n = model::facets_of(&w, &part).expect("wall").len();
    let surface = FaceSurface::Cylinder { origin: [0.003, 0.0, 0.0], axis: [0.0, 0.0, 1.0], radius: 2.0 };
    let table = Arc::new(BrepFaces {
        ranges: vec![FacetRange { start: 0, end: n, face: 0 }],
        faces: vec![BrepFace { surface, forward: false, edges: vec![], body: 0 }],
        bodies: vec![BodySpan { kind: BodyKind::Solid, facets: 0..n, faces: 0..1, edges: 0..0 }],
        edges: vec![],
        chord_mm: 0.005,
    });
    brep_faces::set(&w, &part, Some(&table));
    let (before, refined) = snapshot(&w, &op);
    brep_faces::set(&w, &part, None);
    let (after, fit) = snapshot(&w, &op);
    assert_ne!(refined.0, fit.0);
    check(&before, &refined);
    check(&after, &fit);
}

#[test]
fn an_unusable_source_grants_no_places_even_with_one_complete_wall() {
    let w = new_world();
    let (part, op) = drill(&w);
    let mut bad = wall(2.0);
    bad.push(Triangle::new(Point3::new(f64::NAN, 1.0, 0.0), Point3::ZERO, Point3::ZERO));
    model::set_facets(&w, &part, bad.into());
    assert!(operation::holes_of(&w, None, &op.src).is_err());
    check(&Places::page(&w, &op), &Recognised::default());
}

#[test]
fn unchanged_geometry_reuses_the_original_recognition() {
    let w = new_world();
    let (_, mut op) = drill(&w);
    let first = Places::page(&w, &op);
    op.tool = "another drill".into();
    let next = Places::page(&w, &op);
    assert!(std::ptr::eq(first.recognised(), next.recognised()));
}
