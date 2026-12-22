//! The standard views (Front, Isometric...) keep the eye outside every body
//! of the scene: the stock, the part and the fixtures (flow walk 4: with a
//! vise placed the eye of the Front view stood inside the vise body and the
//! viewport showed a grey wall). View only: the camera is never a command.
//! Provenance: our own design notes; a ray-slab test against a box.

use camcraft_app::model;

use crate::state::State;
use crate::viewport::{Camera, ProjectionMode};

/// Eye margin past the far side of the scene box, in mm.
const MARGIN: f64 = 5.0;
/// The camera's dolly limit (`Camera::frame` clamps at the same value).
const MAX_DIST: f64 = 50_000.0;

/// The box of every named body of the world (stock, models, fixtures).
fn scene_box(state: &State) -> Option<([f64; 3], [f64; 3])> {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    let mut any = false;
    for (_, entity) in model::named_entities(&state.world) {
        let Some(b) = model::entity_world_aabb(&state.world, &entity) else { continue };
        let (a, z) = ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]);
        if a.iter().chain(z.iter()).any(|v| !v.is_finite()) {
            continue;
        }
        for i in 0..3 {
            lo[i] = lo[i].min(a[i]);
            hi[i] = hi[i].max(z[i]);
        }
        any = true;
    }
    any.then_some((lo, hi))
}

/// `cam` with its distance grown until the eye stands outside the box
/// `lo..hi`, along the same line of sight. Orthographic cameras keep their
/// far eye; a camera already outside, or a degenerate one, is unchanged.
#[must_use]
pub(crate) fn cleared(cam: Camera, lo: [f64; 3], hi: [f64; 3]) -> Camera {
    if cam.projection == ProjectionMode::Orthographic || !cam.dist.is_finite() || cam.dist <= 0.0 {
        return cam;
    }
    let eye = cam.eye();
    let u: [f64; 3] = std::array::from_fn(|i| (eye[i] - cam.target[i]) / cam.dist);
    let (mut near, mut far) = (f64::MIN, f64::MAX);
    for i in 0..3 {
        if u[i].abs() < 1e-12 {
            if cam.target[i] < lo[i] || cam.target[i] > hi[i] {
                return cam;
            }
            continue;
        }
        let (a, b) = ((lo[i] - cam.target[i]) / u[i], (hi[i] - cam.target[i]) / u[i]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    if !(near.is_finite() && far.is_finite()) || far < near || cam.dist < near || cam.dist > far {
        return cam;
    }
    Camera { dist: (far + MARGIN).clamp(cam.dist, MAX_DIST), ..cam }
}

fn clear(state: &State, cam: Camera) -> Camera {
    match scene_box(state) {
        Some((lo, hi)) => cleared(cam, lo, hi),
        None => cam,
    }
}

/// `state.cam` looking along the world direction `d`, eye clear of the scene.
#[must_use]
pub(crate) fn toward(state: &State, d: [f64; 3]) -> Camera {
    clear(state, state.cam.toward(d))
}

/// `state.cam` at (yaw, pitch), eye clear of the scene.
#[must_use]
pub(crate) fn oriented(state: &State, yaw: f64, pitch: f64) -> Camera {
    clear(state, state.cam.oriented(yaw, pitch))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LO: [f64; 3] = [-90.0, -330.0, -77.0];
    const HI: [f64; 3] = [90.0, 90.0, 38.0];

    fn inside(p: [f64; 3]) -> bool {
        (0..3).all(|i| p[i] > LO[i] && p[i] < HI[i])
    }

    #[test]
    fn an_eye_inside_the_box_is_moved_out_along_its_line_of_sight() {
        let cam = Camera { target: [0.0, -5.0, 7.5], dist: 177.0, ..Camera::default() }.toward([0.0, -1.0, 0.0]);
        assert!(inside(cam.eye()), "the setup: the eye starts inside the fixtures");
        let out = cleared(cam, LO, HI);
        assert!(!inside(out.eye()), "the eye stands outside the box: {:?}", out.eye());
        assert!(out.dist > cam.dist);
        assert_eq!((out.target, out.yaw, out.pitch), (cam.target, cam.yaw, cam.pitch));
        let iso = cleared(Camera { target: [0.0, -5.0, 7.5], dist: 100.0, ..Camera::default() }.oriented(-0.9, 0.5), LO, HI);
        assert!(!inside(iso.eye()), "the isometric too: {:?}", iso.eye());
    }

    #[test]
    fn an_eye_already_outside_keeps_its_distance() {
        let cam = Camera { target: [0.0, 0.0, 0.0], dist: 900.0, ..Camera::default() }.toward([0.0, -1.0, 0.0]);
        assert_eq!(cleared(cam, LO, HI).dist, 900.0);
        let ortho = Camera { projection: ProjectionMode::Orthographic, dist: 50.0, ..cam };
        assert_eq!(cleared(ortho, LO, HI).dist, 50.0);
    }

    /// The walk-4 document: a stock and an operation, the built-in vise
    /// placed through its dialog; the camera framed on the stock alone.
    #[test]
    fn with_a_vise_placed_front_and_isometric_stand_outside_every_body() {
        use crate::actions;

        let mut state = crate::fixture_fade::tests::with_vise();
        assert!(model::find_by_name(&state.world, "Vise 150 mm").is_some(), "the vise is placed");
        let (lo, hi) = scene_box(&state).expect("a scene box");
        let st = &mut state;
        st.cam = Camera { target: [0.0, -5.0, 7.5], dist: 150.0, ..Camera::default() };
        for view in [0, 1] {
            if view == 0 {
                actions::orient_view(st, [0.0, -1.0, 0.0]);
            } else {
                actions::view_iso(st);
            }
            let e = st.cam.eye();
            assert!((0..3).any(|i| e[i] <= lo[i] || e[i] >= hi[i]), "view {view}: the eye {e:?} is inside the scene box {lo:?}..{hi:?}");
        }
    }
}
