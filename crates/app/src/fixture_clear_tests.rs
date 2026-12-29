//! The parts of the clear verdict that a world does not show alone: the facets of a mesh are hashed once for as
//! long as it is the same mesh, the steel is split as the post splits it, a hit that no single fixture reproduces.
//! Provenance: our own tests.

use std::sync::Arc;

use super::{facets_hash, FACET_READS};
use crate::geometry::{Point3, Triangle};

fn mesh(n: usize, z: f64) -> Arc<[Triangle]> {
    (0..n).map(|i| Triangle::new(Point3::new(i as f64, 0.0, z), Point3::new(i as f64 + 1.0, 0.0, z), Point3::new(i as f64, 1.0, z))).collect()
}

fn reads() -> usize {
    FACET_READS.with(std::cell::Cell::get)
}

/// A mesh is read to hash it once, and then not again as long as it is the same mesh (the same allocation,
/// also through another handle); another mesh with equal facets is read once, and has the same hash.
#[test]
fn a_mesh_is_hashed_once_while_it_is_the_same_mesh() {
    let a = mesh(100, 0.0);
    let before = reads();
    let h = facets_hash(&a);
    for _ in 0..50 {
        assert_eq!(facets_hash(&Arc::clone(&a)), h);
    }
    assert_eq!(reads() - before, 1, "one read for 51 hashes of the same mesh");
    let same_facets = mesh(100, 0.0);
    assert_eq!(facets_hash(&same_facets), h, "equal facets, equal hash");
    assert_eq!(reads() - before, 2, "another allocation is read once");
    assert_ne!(facets_hash(&mesh(100, 0.5)), h, "a moved facet changes the hash");
}

use super::{all_explained, Steel};
use crate::commands::{History, SetFixtureFixed, TagFixture};
use crate::fixture;
use crate::model;
use crate::verify::Warning;

fn plant(world: &flecs_ecs::prelude::World, history: &mut History, name: &str, at: f64) {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let c = |i: usize| p(at + (i & 1) as f64 * 10.0, ((i >> 1) & 1) as f64 * 10.0, ((i >> 2) & 1) as f64 * 10.0);
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let tris: Vec<Triangle> = quads.iter().flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))]).collect();
    let e = model::spawn(world, name);
    model::set_facets(world, &e, tris.into());
    model::set_rev(world, &e, 1);
    history.execute(world, TagFixture::new(world, name, None).expect("tagged"));
}

/// The steel is split into the turning and the fixed boxes as the post splits it: the flag of a fixed fixture
/// reaches the replay.
#[test]
fn the_steel_is_split_by_the_fixed_flag_as_the_post_splits_it() {
    let world = crate::world::new_world();
    let mut history = History::default();
    plant(&world, &mut history, "Turns", 0.0);
    plant(&world, &mut history, "Stays", 100.0);
    history.execute(&world, SetFixtureFixed::new(&world, "Stays", true).expect("fixed"));
    let steel = Steel::of(&world, None);
    let fixed: Vec<&str> = steel.rows.iter().filter(|r| r.2).map(|r| r.0.as_str()).collect();
    assert_eq!(fixed, ["Stays"], "the fixed row");
    assert_eq!((steel.turning.len(), steel.fixed.len()), (1, 1));
    let (turning, fixed) = fixture::workholding_for(&world, None);
    assert_eq!((steel.turning, steel.fixed), (turning, fixed), "the lists of the post");
}

/// A hit that no single fixture reproduces names no fixture, so it is not explained.
#[test]
fn a_hit_that_no_single_fixture_reproduces_is_not_explained() {
    let (a, b) = (Warning::RapidNotJudged { at: 1 }, Warning::RapidNotJudged { at: 2 });
    assert!(all_explained(&[a], &[vec![a], vec![]]), "one fixture reproduces it");
    assert!(!all_explained(&[a, b], &[vec![a], vec![]]), "no fixture reproduces the second");
    assert!(!all_explained(&[a], &[vec![], vec![]]), "none reproduces it");
}
