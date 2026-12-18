//! #7556: the true isometric angle, the home view, the half turn and the easing of view
//! changes. The easing is asserted on `step` with a given clock, never on pixels.
//! Provenance: our own tests, specced from the issue's "How it should work".

use camcraft_app::view::ViewAnimSpeed;

use crate::state::{Sim, State};
use crate::view_anim::{begin, step};
use crate::view_frame::{ISO_PITCH, ISO_YAW};
use crate::viewport::Camera;

fn live() -> State {
    let mut s = State::new();
    s.view_anim.live = true;
    s.cam = Camera { target: [10.0, 0.0, 0.0], yaw: 1.0, pitch: 0.2, dist: 50.0, ..Camera::default() };
    s
}

fn at_once(s: &State, yaw: f64) -> bool {
    (s.cam.yaw - yaw).abs() < 1e-12
}

#[test]
fn the_isometric_angle_is_the_true_one() {
    assert!((ISO_YAW + std::f64::consts::FRAC_PI_4).abs() < 1e-15, "45 degrees toward +X and -Y");
    assert!((ISO_PITCH - (1.0f64 / 2.0f64.sqrt()).atan()).abs() < 1e-12, "atan(1/sqrt 2) = 35.26 degrees");
    let mut s = State::new();
    crate::actions::view_iso(&mut s);
    let e = s.cam.eye();
    let l = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
    for v in e {
        assert!((v.abs() / l - 1.0 / 3.0f64.sqrt()).abs() < 1e-9, "the three axes draw equally short: {e:?}");
    }
    assert!(e[0] > 0.0 && e[1] < 0.0 && e[2] > 0.0, "from the front-right-top corner");
}

#[test]
fn home_goes_to_the_isometric_view_and_fits() {
    let mut s = State::new();
    s.cam = Camera { yaw: 2.0, pitch: -0.4, dist: 999.0, ..Camera::default() };
    crate::actions::view_home(&mut s);
    s.drain_actions();
    assert_eq!((s.cam.yaw, s.cam.pitch), (ISO_YAW, ISO_PITCH));
    assert!(s.cam.dist < 999.0, "and the fit ran");
}

#[test]
fn the_turn_around_is_a_half_turn_about_up_and_twice_is_none() {
    use crate::egui_app::viewport_hud::apply;
    use solidcraft_ui_kit::view_compass::ViewAction;
    let mut s = State::new();
    let (y0, p0, d0) = (s.cam.yaw, s.cam.pitch, s.cam.dist);
    apply(&mut s, ViewAction::TurnAround);
    let e = s.cam.eye();
    let before = Camera::default().eye();
    assert!((e[0] + before[0]).abs() < 1e-9 && (e[1] + before[1]).abs() < 1e-9, "x and y flip: {e:?}");
    assert!((e[2] - before[2]).abs() < 1e-9, "the height stays");
    assert_eq!((s.cam.pitch, s.cam.dist), (p0, d0));
    apply(&mut s, ViewAction::TurnAround);
    assert!((s.cam.yaw - y0).abs() < 1e-9, "two half turns are none");
}

#[test]
fn tests_and_mcp_get_the_final_camera_at_once() {
    let mut s = State::new();
    s.cam.yaw = 1.0;
    crate::actions::view_iso(&mut s);
    assert!(at_once(&s, ISO_YAW), "no frame in between");
    assert!(!step(&mut s, 0.0) && !s.view_anim.running(), "nothing to ease when not live");
}

#[test]
fn a_view_change_eases_and_lands_exactly() {
    let mut s = live();
    let from = s.cam;
    begin(&mut s);
    crate::actions::view_iso(&mut s);
    assert!(step(&mut s, 5.0), "the run starts");
    assert!(at_once(&s, from.yaw), "the first frame is still the old view");
    let secs = ViewAnimSpeed::default().seconds();
    assert!(step(&mut s, 5.0 + secs * 0.5));
    let (lo, hi) = (ISO_YAW.min(from.yaw), ISO_YAW.max(from.yaw));
    assert!(s.cam.yaw > lo && s.cam.yaw < hi, "half way: {}", s.cam.yaw);
    assert!(!step(&mut s, 5.0 + secs * 2.0), "the run ends");
    assert_eq!((s.cam.yaw, s.cam.pitch), (ISO_YAW, ISO_PITCH));
    assert!(!s.view_anim.running());
}

#[test]
fn off_means_a_jump_and_a_slower_speed_takes_longer() {
    let mut s = live();
    s.view_anim.on = false;
    crate::actions::view_iso(&mut s);
    assert!(at_once(&s, ISO_YAW) && !step(&mut s, 0.0), "off: the camera jumps");
    let k = |speed: ViewAnimSpeed| {
        let mut s = live();
        s.view_anim.speed = speed;
        crate::actions::view_iso(&mut s);
        step(&mut s, 0.0);
        step(&mut s, 0.3);
        s.cam.yaw
    };
    // At 0.3 s the fast run is done, the slow one is still on its way.
    assert_eq!(k(ViewAnimSpeed::Fast), ISO_YAW);
    assert!(k(ViewAnimSpeed::Slow) != ISO_YAW);
}

#[test]
fn a_second_change_during_a_run_starts_from_where_the_camera_is() {
    let mut s = live();
    crate::actions::view_iso(&mut s);
    step(&mut s, 0.0);
    step(&mut s, 0.2);
    let mid = s.cam;
    crate::actions::orient_view(&mut s, [0.0, 0.0, 1.0]);
    assert!(step(&mut s, 0.25));
    assert!(at_once(&s, mid.yaw) && s.cam.pitch == mid.pitch, "the new run begins at the camera of that moment");
    step(&mut s, 10.0);
    assert!((s.cam.pitch - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "and lands on the new target: top view");
}

#[test]
fn an_orbit_or_pan_by_the_user_ends_the_run() {
    let mut s = live();
    crate::actions::view_iso(&mut s);
    step(&mut s, 0.0);
    step(&mut s, 0.1);
    s.cam.orbit(10.0, 0.0);
    let held = s.cam;
    assert!(!step(&mut s, 0.15), "the run is over");
    assert!(at_once(&s, held.yaw), "the camera stays where the user put it");
    assert!(!step(&mut s, 9.0) && at_once(&s, held.yaw), "and does not run on to the target");
    // A pan ends a run the same way.
    crate::actions::view_iso(&mut s);
    step(&mut s, 20.0);
    s.cam.pan(5.0, 5.0);
    assert!(!step(&mut s, 20.1));
}

#[test]
fn fit_eases_after_its_queued_command_ran() {
    let mut s = live();
    s.cam.dist = 999.0;
    let from = s.cam;
    crate::actions::frame_all(&mut s);
    assert!(step(&mut s, 0.0), "the change waits for the queue");
    assert_eq!(s.cam.dist, from.dist);
    s.drain_actions();
    assert!(step(&mut s, 1.0) && s.cam.dist == from.dist, "then the run starts at the old camera");
    step(&mut s, 9.0);
    assert!(s.cam.dist < 999.0);
}

#[test]
fn a_change_that_moves_nothing_starts_no_run_and_a_bad_clock_ends_it() {
    let mut s = live();
    crate::actions::view_iso(&mut s);
    step(&mut s, 0.0);
    step(&mut s, 100.0);
    begin(&mut s);
    crate::actions::view_iso(&mut s);
    assert!(!step(&mut s, 101.0), "the camera was there already");
    let mut s = live();
    crate::actions::view_iso(&mut s);
    step(&mut s, 0.0);
    assert!(!step(&mut s, f64::NAN), "a NaN clock ends the run at the target");
    assert_eq!(s.cam.yaw, ISO_YAW);
}

#[test]
fn the_yaw_goes_the_short_way_round() {
    let mut s = live();
    s.cam.yaw = 3.0;
    begin(&mut s);
    s.cam.yaw = -3.0; // 0.28 rad on through pi, not 6 rad back through zero
    step(&mut s, 0.0);
    step(&mut s, ViewAnimSpeed::default().seconds() * 0.5);
    assert!(s.cam.yaw > 3.0 && s.cam.yaw < 3.0 + 0.2832, "{}", s.cam.yaw);
}

#[test]
fn fit_during_a_simulation_leaves_the_playhead_alone() {
    let mut s = live();
    let sim = Sim { t: 4.0, playing: true, speed: 2.0 };
    s.sim = Some(sim);
    crate::actions::frame_all(&mut s);
    s.drain_actions();
    step(&mut s, 0.0);
    step(&mut s, 0.1);
    assert_eq!(s.sim, Some(sim), "the camera run does not touch the simulation");
}

#[test]
fn undo_has_nothing_to_undo_for_a_view_change() {
    let mut s = live();
    let before = s.history.undo_refusal(1);
    crate::actions::view_iso(&mut s);
    step(&mut s, 0.0);
    step(&mut s, 9.0);
    assert_eq!(s.history.undo_refusal(1), before, "the camera is view state: nothing new to undo");
}
