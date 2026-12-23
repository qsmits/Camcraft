//! #7910 walk: a new Face's law - rows spaced evenly at the ladder's own
//! row count (the stepover only goes down) - and main's entry over the
//! stated stock top. `FaceLaw::default()`
//! is `face_picked` to the byte.
//!
//! Gate map (#7910): covers camcraft_motion::machining2d (face, face_rows).

use camcraft_motion::cl::{text::to_text, MoveKind};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{face_lawful, face_picked, FaceHoles, FaceLaw, FaceParams};
use camcraft_motion::path_picks::PathPicks;

/// The walk's stock top: 64 x 53.72 centred on the origin.
fn walk_stock() -> Region {
    let (hx, hy) = (32.0, 26.86);
    let l = Loop::new(vec![
        Point2::new(-hx, -hy),
        Point2::new(hx, -hy),
        Point2::new(hx, hy),
        Point2::new(-hx, hy),
    ])
    .unwrap();
    Region::new(vec![l]).unwrap()
}

/// The walk's cutter: 25.4 mm, stepover 19.05 (75 %), cut at Z20, clearance Z47.
fn walk_face() -> FaceParams {
    FaceParams {
        tool_diameter: 25.4,
        edge_over: [0.0; 2],
        stepover: 19.05,
        clearance_z: 47.0,
        cut_z: 20.0,
        top_z: None,
        stepdown: None,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        holes: FaceHoles::CutAir,
        stock_top: None,
    }
}

fn row_ys(path: &camcraft_motion::cl::Toolpath) -> Vec<f64> {
    let mut ys: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.y).collect();
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    ys
}

#[test]
fn default_law_is_face_picked_to_the_byte() {
    let none = PathPicks::default();
    let a = face_picked(&walk_stock(), &walk_face(), 0.0, None, None, &none).unwrap();
    let b = face_lawful(&walk_stock(), &walk_face(), 0.0, None, None, &none, FaceLaw::default()).unwrap();
    assert_eq!(to_text(&a), to_text(&b));
}

#[test]
fn the_walks_three_rows_are_even_and_never_wider_than_set() {
    let none = PathPicks::default();
    let old = face_picked(&walk_stock(), &walk_face(), 0.0, None, None, &none).unwrap();
    let law = FaceLaw { even_rows: true };
    let new = face_lawful(&walk_stock(), &walk_face(), 0.0, None, None, &none, law).unwrap();
    let (old_ys, ys) = (row_ys(&old), row_ys(&new));
    // The walk saw -19.30, -0.25, +9.02: a thin last row.
    assert_eq!(old_ys.len(), 3, "{old_ys:?}");
    assert_eq!(ys.len(), 3, "the row count stays the ladder's: {ys:?}");
    assert!((ys[0] - old_ys[0]).abs() < 1e-9 && (ys[2] - old_ys[2]).abs() < 1e-9, "both edge rows stay: {ys:?}");
    let (g0, g1) = (ys[1] - ys[0], ys[2] - ys[1]);
    assert!((g0 - g1).abs() < 1e-9, "even: {ys:?}");
    assert!(g0 <= 19.05 + 1e-9, "never above the set stepover: {g0}");
    assert!((g0 - 14.16).abs() < 0.01, "about 14.16 each: {g0}");
}

/// Main's entry (#7910): with the stock top stated the rapid stops the
/// plunge height over it and the plunge feeds the rest; with none it comes
/// down from the clearance plane. The even-rows law does not change it.
#[test]
fn the_entry_drops_to_just_over_the_stated_stock_and_feeds_the_rest() {
    let none = PathPicks::default();
    let stop = 22.0 + camcraft_motion::approach::DEFAULT_PLUNGE_HEIGHT;
    for even_rows in [false, true] {
        let face = FaceParams { stock_top: Some(22.0), ..walk_face() };
        let path = face_lawful(&walk_stock(), &face, 0.0, None, None, &none, FaceLaw { even_rows }).unwrap();
        let plunge = path.moves.iter().position(|m| m.kind == MoveKind::Plunge).expect("a plunge");
        let before = &path.moves[plunge - 1];
        assert_eq!(before.kind, MoveKind::Rapid);
        assert!((before.to.z - stop).abs() < 1e-12, "the rapid stops {stop} over the stated stock: {}", before.to.z);
        assert!((path.moves[plunge].to.z - 20.0).abs() < 1e-12, "the plunge feeds down to the cut");
        assert!(path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).all(|m| m.to.z >= stop - 1e-12), "never a rapid into the stock");
    }
    let path = face_lawful(&walk_stock(), &walk_face(), 0.0, None, None, &none, FaceLaw { even_rows: true }).unwrap();
    let plunge = path.moves.iter().position(|m| m.kind == MoveKind::Plunge).expect("a plunge");
    assert!((path.moves[plunge].from.z - 47.0).abs() < 1e-12, "no stock stated: the plunge starts at clearance");
}
