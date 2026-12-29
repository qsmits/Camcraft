//! The standard views (Front, Isometric...) keep the eye outside every body
//! of the scene that is shown: the stock, the part and the fixtures (flow
//! walk 4: with a vise placed the eye of the Front view stood inside the vise
//! body and the viewport showed a grey wall). Each body has its own box: an
//! eye that is outside every body stays where it is, also between two bodies
//! and also when it is zoomed in on a detail. A body that is hidden, or a
//! fixture of a setup that is not shown, counts for nothing. View only: the
//! camera is never a command.
//! Provenance: our own design notes; a ray-slab test against a box.

use camcraft_app::model;

use crate::state::State;
use crate::viewport::{Camera, MAX_DIST, ProjectionMode};

/// Eye margin past the far side of a body's box, in mm.
const MARGIN: f64 = 5.0;

/// One body's box: the least and the greatest corner.
pub(crate) type Aabb = ([f64; 3], [f64; 3]);

/// The box of every body that is shown (stock, models, fixtures), one each.
pub(crate) fn scene_boxes(state: &State) -> Vec<Aabb> {
    let mut out = Vec::new();
    for (name, entity) in model::named_entities(&state.world) {
        if state.hidden_in_view(&name) {
            continue;
        }
        let Some(b) = model::entity_world_aabb(&state.world, &entity) else { continue };
        let (a, z) = ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]);
        if a.iter().chain(z.iter()).any(|v| !v.is_finite()) {
            continue;
        }
        out.push((a, z));
    }
    out
}

/// The one box round every body that is shown.
pub(crate) fn scene_box(state: &State) -> Option<Aabb> {
    let boxes = scene_boxes(state);
    let first = *boxes.first()?;
    Some(boxes.iter().fold(first, |(lo, hi), (a, z)| (std::array::from_fn(|i| lo[i].min(a[i])), std::array::from_fn(|i| hi[i].max(z[i])))))
}

/// Half of the view of a perspective camera, as the height at distance 1 (60 degrees, as the viewport draws it).
const HALF_VIEW: f64 = 0.577_350_269_189_625_8;

/// The window is not known when a place is read: a window that is as wide as it is high is taken, so that a
/// part that shows only in a wider window is not counted as shown.
const ASPECT: f64 = 1.0;

/// Whether the box `b` touches the view volume of `cam`: the pyramid of the eye (a prism for an orthographic
/// camera) of 60 degrees, in a square window. A box is out when all its eight corners stand outside one side of
/// the volume (behind the eye, or past the left, right, upper or lower side), so a part at the edge of the
/// screen, or one that shows large but off the centre line, counts as shown. A camera that shows no part of the
/// scene looks at nothing: a kept view of another file.
pub(crate) fn sees(cam: &Camera, b: Aabb) -> bool {
    let eye = cam.eye();
    let ((rx, ry, rz), (ux, uy, uz), (fx, fy, fz)) = cam.view_basis();
    let ortho = cam.projection == ProjectionMode::Orthographic;
    let mut outside = [true; 5];
    for corner in 0..8_usize {
        let p: [f64; 3] = std::array::from_fn(|i| if corner >> i & 1 == 0 { b.0[i] } else { b.1[i] });
        let v: [f64; 3] = std::array::from_fn(|i| p[i] - eye[i]);
        let (x, y, z) = (v[0] * rx + v[1] * ry + v[2] * rz, v[0] * ux + v[1] * uy + v[2] * uz, v[0] * fx + v[1] * fy + v[2] * fz);
        if ![x, y, z].iter().all(|n| n.is_finite()) {
            return false;
        }
        // Half height and half width of the volume at this depth.
        let h = if ortho { cam.dist * HALF_VIEW } else { z * HALF_VIEW };
        let w = h * ASPECT;
        let ahead = ortho || z > 0.0;
        outside[0] &= !ahead;
        outside[1] &= ahead && x > w;
        outside[2] &= ahead && -x > w;
        outside[3] &= ahead && y > h;
        outside[4] &= ahead && -y > h;
    }
    !outside.iter().any(|o| *o)
}

/// `cam` with its distance grown until the eye stands outside every box,
/// along the same line of sight. Only an eye that stands inside a body moves,
/// and it moves past that body's far side. Orthographic cameras keep their far
/// eye; a camera already outside every body, or a degenerate one, is
/// unchanged, and the distance never gets less or goes past the camera's one
/// limit (a distance that is past it already is left as it is).
#[must_use]
pub(crate) fn cleared(cam: Camera, boxes: &[Aabb]) -> Camera {
    if cam.projection == ProjectionMode::Orthographic || !cam.dist.is_finite() || cam.dist <= 0.0 {
        return cam;
    }
    let eye = cam.eye();
    let u: [f64; 3] = std::array::from_fn(|i| (eye[i] - cam.target[i]) / cam.dist);
    let at = |t: f64| -> [f64; 3] { std::array::from_fn(|i| cam.target[i] + u[i] * t) };
    let mut dist = cam.dist;
    // Each box is left once along the ray, so there are never more rounds than boxes.
    for _ in 0..=boxes.len() {
        let p = at(dist);
        let mut next = dist;
        for (lo, hi) in boxes {
            if !(0..3).all(|i| p[i] > lo[i] && p[i] < hi[i]) {
                continue;
            }
            // The eye is inside this box: where the ray leaves it.
            let mut far = f64::MAX;
            for i in 0..3 {
                if u[i].abs() >= 1e-12 {
                    let (a, b) = ((lo[i] - cam.target[i]) / u[i], (hi[i] - cam.target[i]) / u[i]);
                    far = far.min(a.max(b));
                }
            }
            if far.is_finite() {
                next = next.max(far + MARGIN);
            }
        }
        if next <= dist || dist >= MAX_DIST {
            break;
        }
        dist = next.min(MAX_DIST);
    }
    Camera { dist: cam.dist.max(dist), ..cam }
}

fn clear(state: &State, cam: Camera) -> Camera {
    cleared(cam, &scene_boxes(state))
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
#[path = "view_clear_tests.rs"]
mod tests;
