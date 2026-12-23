//! Playback of a supplied blank when only the receiving setup cuts it.
//! Gate map: covers ui::play_setup, app::stock_play, app::stock_play_carried.
//! Provenance: our own turned plate fixture and stock rules.

use super::{GenerateOperation, Location, Point3, SetStock, State, StockShape, play, turned_job};
use camcraft_app::commands::{ActivateSetup, DeleteOperation};
use camcraft_app::stock_play::{PlayInputs, PlaySeed};

fn only_face_two() -> State {
    let mut state = turned_job();
    let (w, h) = (&state.world, &mut state.history);
    h.execute(w, DeleteOperation::new(w, "Face1").expect("no cuts in Setup1"));
    ActivateSetup::new(w, Some("Setup1")).expect("Setup1").follow(w);
    let at = Location { pos: Point3::new(50.0, 30.0, -2.0), ..Location::default() };
    let stock = StockShape::Box { dx: 120.0, dy: 64.0, dz: 44.0 };
    h.execute(w, SetStock::new(w, stock, at).expect("widen the supplying blank"));
    ActivateSetup::new(w, Some("Setup2")).expect("Setup2").follow(w);
    h.execute(w, GenerateOperation::new(w, "Face2").expect("regenerate Face2"));
    let bounds = camcraft_app::setup_stock::effective_stock_aabb(w, Some("Setup2")).expect("incoming stock");
    assert!((bounds.max.x - bounds.min.x - 120.0).abs() < 1e-6);
    state.doc_version += 1;
    assert_eq!(play(&mut state, 0.0).ops, ["Face2"]);
    state
}

fn check_blank(seed: PlaySeed) {
    let inputs = PlayInputs::from(seed);
    let xs = inputs.stock_facets.iter().flat_map(|t| [t.a.x, t.b.x, t.c.x]);
    let width = xs.clone().fold(f64::NEG_INFINITY, f64::max) - xs.fold(f64::INFINITY, f64::min);
    assert!((width - 120.0).abs() < 1e-6, "playback starts on {width} mm, Setup1 supplies 120 mm");
}

#[test]
fn astra23_playback_uses_the_uncut_supplier() {
    let state = only_face_two();
    check_blank(crate::play_setup::seed(&state, false).expect("playback"));
}

#[test]
fn astra23_carried_seed_uses_the_uncut_supplier() {
    let state = only_face_two();
    check_blank(PlaySeed::gather_carried(&state.world, 1e6, "Setup2").expect("carry"));
}

#[test]
fn astra23_uncut_fallback_shows_the_supplying_blank() {
    let mut state = only_face_two();
    crate::incoming_view::refresh(&mut state);
    let mesh = crate::incoming_view::verts(&state).expect("incoming stock with no removal view");
    let xs = mesh.iter().map(|p| p[0]);
    let width = xs.clone().fold(f32::NEG_INFINITY, f32::max) - xs.fold(f32::INFINITY, f32::min);
    assert!((width - 120.0).abs() < 1.0, "the uncut sheet spans {width} mm, Setup1 supplies 120 mm");
}
