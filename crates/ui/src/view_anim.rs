//! #7556: a view change (a standard view, a compass click, Fit, Home) eases to its
//! new camera instead of jumping. The change itself is made at once, as before; only
//! the real window asks for the easing (`live`), so tests, MCP and the headless render
//! see the final camera with no frame in between. An action calls [`begin`] before it
//! moves the camera; the viewport calls [`step`] each frame, after the queued commands
//! ran, and `step` replays the move from the camera of that moment. A new change
//! during a run starts from where the camera is; an orbit, a pan or a zoom by the user
//! (any camera write that is not ours) ends the run where it stands.
//! Provenance: our own code; the ease is the common cubic in-out curve.

use std::f64::consts::{PI, TAU};

use camcraft_app::view::ViewAnimSpeed;

use crate::state::State;
use crate::viewport::Camera;

/// The frames that a recorded change waits for the queued commands (Fit is one).
const MAX_WAIT: u8 = 8;

#[derive(Clone, Copy, Debug)]
struct Run {
    from: Camera,
    to: Camera,
    /// Set by the first frame of the run.
    start: Option<f64>,
    /// What we wrote last: a camera that differs was moved by someone else.
    last: Camera,
}

/// #7556: the view-change easing - its setting, the live flag and the run in flight.
#[derive(Debug)]
pub struct ViewAnim {
    /// The Settings switch (view.json); default on.
    pub on: bool,
    pub speed: ViewAnimSpeed,
    /// True in the real window only.
    pub live: bool,
    from: Option<Camera>,
    waited: u8,
    run: Option<Run>,
}

impl Default for ViewAnim {
    fn default() -> Self {
        Self { on: true, speed: ViewAnimSpeed::default(), live: false, from: None, waited: 0, run: None }
    }
}

impl ViewAnim {
    /// Is a run in flight (the viewport keeps drawing frames)?
    #[must_use]
    pub fn running(&self) -> bool {
        self.run.is_some() || self.from.is_some()
    }
}

/// Call before an action moves the camera for a view change. A second call in the
/// same frame keeps the first camera.
pub(crate) fn begin(state: &mut State) {
    let a = &mut state.view_anim;
    if a.live && a.on && a.from.is_none() {
        a.from = Some(state.cam);
        a.waited = 0;
    }
}

fn same(a: &Camera, b: &Camera) -> bool {
    a.target == b.target
        && a.yaw == b.yaw
        && a.pitch == b.pitch
        && a.dist == b.dist
        && a.projection == b.projection
        && a.frame == b.frame
}

fn ease(k: f64) -> f64 {
    if k < 0.5 { 4.0 * k * k * k } else { 1.0 - (-2.0 * k + 2.0).powi(3) / 2.0 }
}

/// The camera at `k` (0 to 1, eased) between `a` and `b`: the target and the angles
/// go straight, the yaw the short way round, the distance by its logarithm so a zoom
/// feels even. Projection and frame are `b`'s.
fn lerp(a: &Camera, b: &Camera, k: f64) -> Camera {
    if k <= 0.0 {
        return *a;
    }
    let mix = |x: f64, y: f64| x + (y - x) * k;
    let mut dy = (b.yaw - a.yaw).rem_euclid(TAU);
    if dy > PI {
        dy -= TAU;
    }
    let log = |d: f64| d.max(f64::MIN_POSITIVE).ln();
    let cam = Camera {
        target: std::array::from_fn(|i| mix(a.target[i], b.target[i])),
        yaw: a.yaw + dy * k,
        pitch: mix(a.pitch, b.pitch),
        dist: mix(log(a.dist), log(b.dist)).exp(),
        projection: b.projection,
        frame: b.frame,
    };
    let finite = cam.target.iter().chain([&cam.yaw, &cam.pitch, &cam.dist]).all(|v| v.is_finite());
    if finite { cam } else { *b }
}

/// The viewport's call each frame: steps the run and asks for the next frame while it lasts.
pub(crate) fn frame(state: &mut State, ctx: &egui::Context) {
    if step(state, ctx.input(|i| i.time)) {
        ctx.request_repaint();
    }
}

/// One frame at time `now` (seconds). Returns true while the viewport has to draw
/// another frame.
pub(crate) fn step(state: &mut State, now: f64) -> bool {
    let waiting = !state.pending.is_empty();
    let a = &mut state.view_anim;
    if let Some(from) = a.from {
        if waiting && a.waited < MAX_WAIT {
            a.waited += 1;
            return true;
        }
        a.from = None;
        a.waited = 0;
        let to = state.cam;
        a.run = (!same(&from, &to)).then_some(Run { from, to, start: None, last: from });
        if a.run.is_some() {
            state.cam = from;
        }
    }
    let Some(run) = &mut a.run else { return false };
    if !same(&state.cam, &run.last) {
        a.run = None;
        return false;
    }
    let t0 = *run.start.get_or_insert(now);
    let k = ((now - t0) / a.speed.seconds().max(f64::EPSILON)).clamp(0.0, 1.0);
    let k = if k.is_finite() { k } else { 1.0 };
    let cam = if k >= 1.0 { run.to } else { lerp(&run.from, &run.to, ease(k)) };
    state.cam = cam;
    run.last = cam;
    if k >= 1.0 {
        a.run = None;
    }
    a.run.is_some()
}
