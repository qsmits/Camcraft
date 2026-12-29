//! The eye of a standard view: out of the body that it stands in, and nowhere else.
//! Provenance: our own tests over our own camera.

use super::*;

const LO: [f64; 3] = [-90.0, -330.0, -77.0];
const HI: [f64; 3] = [90.0, 90.0, 38.0];

fn inside(p: [f64; 3], (lo, hi): Aabb) -> bool {
    (0..3).all(|i| p[i] > lo[i] && p[i] < hi[i])
}

#[test]
fn an_eye_inside_the_box_is_moved_out_along_its_line_of_sight() {
    let cam = Camera { target: [0.0, -5.0, 7.5], dist: 177.0, ..Camera::default() }.toward([0.0, -1.0, 0.0]);
    assert!(inside(cam.eye(), (LO, HI)), "the setup: the eye starts inside the fixtures");
    let out = cleared(cam, &[(LO, HI)]);
    assert!(!inside(out.eye(), (LO, HI)), "the eye stands outside the box: {:?}", out.eye());
    assert!(out.dist > cam.dist);
    assert_eq!((out.target, out.yaw, out.pitch), (cam.target, cam.yaw, cam.pitch));
    let iso = cleared(Camera { target: [0.0, -5.0, 7.5], dist: 100.0, ..Camera::default() }.oriented(-0.9, 0.5), &[(LO, HI)]);
    assert!(!inside(iso.eye(), (LO, HI)), "the isometric too: {:?}", iso.eye());
}

#[test]
fn an_eye_already_outside_keeps_its_distance() {
    let cam = Camera { target: [0.0, 0.0, 0.0], dist: 900.0, ..Camera::default() }.toward([0.0, -1.0, 0.0]);
    assert_eq!(cleared(cam, &[(LO, HI)]).dist, 900.0);
    let ortho = Camera { projection: ProjectionMode::Orthographic, dist: 50.0, ..cam };
    assert_eq!(cleared(ortho, &[(LO, HI)]).dist, 50.0);
}

/// An eye between two bodies is outside every body: it stays, whatever stands further out (one box round
/// everything moved it to the far side of the far body).
#[test]
fn an_eye_between_two_bodies_stays_where_it_is() {
    let near = ([-10.0, -10.0, -10.0], [10.0, 10.0, 10.0]);
    let far = ([-10.0, -3010.0, -10.0], [10.0, -2990.0, 10.0]);
    let cam = Camera { target: [0.0, 0.0, 0.0], dist: 150.0, ..Camera::default() }.toward([0.0, -1.0, 0.0]);
    assert!(!inside(cam.eye(), near) && !inside(cam.eye(), far), "the setup: the eye is in the gap");
    assert_eq!(cleared(cam, &[near, far]).dist, 150.0);
    // The same eye in the near body leaves that body and stops in the gap.
    let in_near = Camera { dist: 4.0, ..cam };
    let out = cleared(in_near, &[near, far]);
    assert!((out.dist - 15.0).abs() < 1e-9 && !inside(out.eye(), near), "{}", out.dist);
}

/// A zoom on a detail: the eye is a few mm off a face of the stock, outside it. It does not move.
#[test]
fn a_zoom_on_a_detail_is_kept_while_the_eye_is_outside_every_body() {
    let stock = ([0.0, 0.0, 0.0], [60.0, 60.0, 30.0]);
    let cam = Camera { target: [30.0, 0.0, 15.0], dist: 10.0, ..Camera::default() }.toward([0.0, -1.0, 0.0]);
    assert!(!inside(cam.eye(), stock), "the setup");
    assert_eq!(cleared(cam, &[stock]).dist, 10.0);
}

/// The walk-4 document: a stock and an operation, the built-in vise
/// placed through its dialog; the camera framed on the stock alone.
#[test]
fn with_a_vise_placed_front_and_isometric_stand_outside_every_body() {
    use crate::actions;

    let mut state = crate::fixture_fade::tests::with_vise();
    assert!(model::find_by_name(&state.world, "Vise 150 mm").is_some(), "the vise is placed");
    let boxes = scene_boxes(&state);
    assert!(boxes.len() >= 2, "the stock and the vise are bodies of the scene");
    let st = &mut state;
    for view in [0, 1] {
        // Each view starts from its own camera, with the eye in the vise: the second must do its own work.
        let start = if view == 0 { 150.0 } else { 40.0 };
        st.cam = Camera { target: [0.0, -5.0, 7.5], dist: start, ..Camera::default() };
        if view == 0 {
            actions::standard_view(st, [0.0, -1.0, 0.0]);
        } else {
            actions::view_iso(st);
        }
        let e = st.cam.eye();
        assert!(st.cam.dist > start, "view {view}: the eye moved out");
        assert!(boxes.iter().all(|b| !inside(e, *b)), "view {view}: the eye {e:?} is inside a body");
    }
}

/// A body that is hidden does not move the eye; one that is shown does.
#[test]
fn a_hidden_body_does_not_move_the_standard_views() {
    let mut state = crate::fixture_fade::tests::with_vise();
    state.cam = Camera { target: [0.0, -5.0, 7.5], dist: 150.0, ..Camera::default() };
    crate::actions::standard_view(&mut state, [0.0, -1.0, 0.0]);
    let shown = state.cam.dist;
    assert!(shown > 150.0, "the setup: the vise moves the eye out");
    state.hidden_models.push("Vise 150 mm".to_owned());
    state.cam = Camera { target: [0.0, -5.0, 7.5], dist: 150.0, ..Camera::default() };
    crate::actions::standard_view(&mut state, [0.0, -1.0, 0.0]);
    assert!(state.cam.dist < shown, "hidden: {} against shown {shown}", state.cam.dist);
    assert!(scene_boxes(&state).iter().all(|(lo, hi)| hi[1] - lo[1] < 400.0), "no box of the hidden vise");
}

/// Look At and the other orient commands never move the eye: only the standard views do.
#[test]
fn look_at_orients_without_moving_the_eye() {
    let mut state = crate::fixture_fade::tests::with_vise();
    state.cam = Camera { target: [0.0, -5.0, 7.5], dist: 150.0, ..Camera::default() };
    crate::actions::orient_view(&mut state, [0.0, -1.0, 0.0]);
    assert_eq!(state.cam.dist, 150.0, "orient_view keeps the distance");
}

/// A place that sees no part of the scene is looking at nothing; a place that shows the part, also off the centre
/// of the screen and also when the line of sight misses the box, is a place that is used.
#[test]
fn a_view_is_kept_when_the_box_of_the_scene_touches_its_volume() {
    let b = ([0.0, 0.0, 0.0], [60.0, 60.0, 30.0]);
    let at = |t: [f64; 3]| Camera { target: t, dist: 150.0, ..Camera::default() };
    assert!(sees(&at([30.0, 30.0, 15.0]), b));
    assert!(!sees(&at([5000.0, 5000.0, 0.0]), b), "another part, 5 m away");
    // From above, 300 mm up: the half width of the volume at the target plane is about 173 mm.
    let top = |x: f64, dist: f64, projection| Camera { target: [x, 30.0, 0.0], dist, projection, ..Camera::default().toward([0.0, 0.0, 1.0]) };
    for (x, shown) in [(30.0, true), (100.0, true), (190.0, true), (400.0, false), (-400.0, false)] {
        assert_eq!(sees(&top(x, 300.0, ProjectionMode::Perspective), b), shown, "perspective, target at x {x}: the line of sight misses the box beyond 60");
        assert_eq!(sees(&top(x, 300.0, ProjectionMode::Orthographic), b), shown, "orthographic, target at x {x}");
    }
    // The same box 60 mm off the centre line, with all eight corners on the screen.
    assert!(sees(&top(120.0, 300.0, ProjectionMode::Perspective), b));
    // A scene that is behind the eye is not seen.
    let behind = Camera { target: [30.0, 30.0, 1000.0], dist: 300.0, ..Camera::default().toward([0.0, 0.0, -1.0]) };
    assert!(!sees(&behind, b), "the eye looks away from the box");
    // A camera that has no finite view sees nothing.
    assert!(!sees(&Camera { target: [f64::NAN, 0.0, 0.0], ..Camera::default() }, b));
}

/// Any distance from 0.1 to 1e6 mm against up to four bodies of up to 1e6 mm: no panic (a `clamp` with its least
/// over its greatest did panic past 50,000 mm), never nearer than before, never past the camera's one limit
/// unless it started there, and the eye is outside every body whenever the limit permits it.
#[test]
fn a_standard_view_never_panics_and_never_moves_the_eye_nearer() {
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1_u64 << 53) as f64
    };
    let mut moved = 0;
    for _ in 0..20_000 {
        let dist = 0.1 * 1e7_f64.powf(next());
        let count = 1 + (next() * 4.0) as usize;
        let boxes: Vec<Aabb> = (0..count)
            .map(|_| {
                let half: [f64; 3] = std::array::from_fn(|_| 1e6 * next().powi(3) + 0.5);
                let centre: [f64; 3] = std::array::from_fn(|_| (next() - 0.5) * 2e6 * next().powi(2));
                (std::array::from_fn(|i| centre[i] - half[i]), std::array::from_fn(|i| centre[i] + half[i]))
            })
            .collect();
        let (lo, hi) = boxes[0];
        let target: [f64; 3] = std::array::from_fn(|i| lo[i] + (hi[i] - lo[i]) * next());
        let cam = Camera { target, dist, ..Camera::default() }.oriented((next() - 0.5) * 6.0, (next() - 0.5) * 3.0);
        let out = cleared(cam, &boxes);
        assert!(out.dist.is_finite() && out.dist >= cam.dist, "never nearer: {} -> {}", cam.dist, out.dist);
        assert!(out.dist <= MAX_DIST.max(cam.dist), "never past the one limit: {} -> {}", cam.dist, out.dist);
        if out.dist > cam.dist {
            moved += 1;
            let e = out.eye();
            assert!(boxes.iter().all(|b| !inside(e, *b)) || out.dist >= MAX_DIST, "the eye is outside every body: {e:?}");
        } else if boxes.iter().all(|b| !inside(cam.eye(), *b)) {
            assert_eq!(out.dist, cam.dist, "an eye outside every body stays");
        }
    }
    assert!(moved > 100, "the sweep must move the eye often enough to mean something: {moved}");
    // The case of the finding: past the old limit, the box reaching further than the eye.
    let cam = Camera { target: [0.0; 3], dist: 60_000.0, ..Camera::default() }.toward([0.0, -1.0, 0.0]);
    assert_eq!(cleared(cam, &[([-1e5, -1e5, -1e5], [1e5, 1e5, 1e5])]).dist, 100_000.0, "held at the one limit");
}

/// The one limit of the camera is 100,000 mm: the framing holds to it, not to a smaller one.
#[test]
fn the_framing_of_a_large_scene_holds_to_the_one_limit() {
    assert!((Camera::frame([0.0; 3], 20_000.0).dist - 64_000.0).abs() < 1e-6, "past the old 50,000 mm");
    assert_eq!(Camera::frame([0.0; 3], 40_000.0).dist, MAX_DIST);
}
