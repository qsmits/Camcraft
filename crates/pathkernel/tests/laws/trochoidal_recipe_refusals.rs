//! #4895 step b5, law `trochoidal_recipe` (refusals): each input is checked
//! before a stage runs, and a refusal of a stage refuses the recipe by name
//! with that stage (`docs/design/path-kernel-k0-rev3.md` 8.1,
//! `docs/decisions/4895-b5-trochoidal-recipe.md`). The pocket is a slot
//! 100 x 40 with S at its centre (a convex pocket: the fronts run fast).

use super::boundary_field::{p, poly};
use super::trochoidal_recipe::{Setup, recipe, refused, run_of, setup};
use camcraft_pathkernel::boundary::BAD_FIELD_INPUT;
use camcraft_pathkernel::distance::BAD_DIST_INPUT;
use camcraft_pathkernel::entry::SEED_OUTSIDE;
use camcraft_pathkernel::guide::STEP_ABOVE_DIAMETER;
use camcraft_pathkernel::guide::spiral::BAD_SPIRAL_INPUT;
use camcraft_pathkernel::recipe_trochoidal::{NOT_PLANNED, RECIPE_BAD_CAP, RECIPE_PLANNER_OLD, TrochoidalRecipe};
use camcraft_pathkernel::{PlannerEngine, Stage, engine_from_switch};

fn slot(half: f64, at: (f64, f64)) -> Setup {
    setup(poly(&[(-50.0, -half), (50.0, -half), (50.0, half), (-50.0, half)]), vec![], p(at.0, at.1))
}

fn named(s: &Setup, f: impl Fn(&mut TrochoidalRecipe<'_>), want: (Stage, &'static str)) {
    let mut rc = recipe(s, 0.0);
    f(&mut rc);
    let e = refused(&rc);
    assert_eq!((e.stage(), e.reason()), want, "{}", e.text());
}

#[test]
fn trochoidal_recipe_runs_only_on_the_new_planner() {
    let s = slot(20.0, (0.0, 0.0));
    named(&s, |r| r.engine = PlannerEngine::Old, (Stage::Recipe, RECIPE_PLANNER_OLD));
    // The default of the switch is the old planner: the recipe is off unless CAMCRAFT_PLANNER=new.
    assert_eq!(engine_from_switch(None).0, PlannerEngine::Old);
    assert_eq!(engine_from_switch(Some("new")).0, PlannerEngine::New);
}

#[test]
fn trochoidal_recipe_refuses_a_bad_input_before_any_stage_runs() {
    let s = slot(20.0, (0.0, 0.0));
    named(&s, |r| r.step = 8.5, (Stage::Recipe, STEP_ABOVE_DIAMETER));
    for cap in [-1.0, 0.0, f64::NAN, f64::INFINITY] {
        named(&s, |r| r.cap = Some(cap), (Stage::Recipe, RECIPE_BAD_CAP));
    }
    for (step, start, tol) in [(0.0, 0.0, 0.001), (1.6, f64::NAN, 0.001), (1.6, 0.0, 0.0), (f64::NAN, 0.0, 0.001)] {
        let e = refused(&{
            let mut rc = recipe(&s, 0.0);
            (rc.step, rc.start, rc.tol) = (step, start, tol);
            rc
        });
        assert!(e.reason() == BAD_SPIRAL_INPUT || e.reason() == STEP_ABOVE_DIAMETER, "{}: {step} {start} {tol}", e.text());
    }
    // A corner round below 0 and a tolerance not below the step are refused by the field and the distance stage.
    let mut rc = recipe(&s, -1.0);
    assert_eq!((refused(&rc).stage(), refused(&rc).reason()), (Stage::Boundary, BAD_FIELD_INPUT));
    rc = recipe(&s, 0.0);
    rc.tol = 2.0;
    assert_eq!((refused(&rc).stage(), refused(&rc).reason()), (Stage::Distance, BAD_DIST_INPUT));
}

#[test]
fn trochoidal_recipe_carries_the_refusal_of_the_seed_and_the_entry_by_name() {
    let outside = slot(20.0, (0.0, 40.0));
    named(&outside, |_| {}, (Stage::Entry, SEED_OUTSIDE));
    // S 6 from the wall of a clearing region of half width 15.8: the helix disc of radius 3 plus the flat circle does not fit.
    let near = slot(20.0, (0.0, 14.0));
    let e = refused(&recipe(&near, 0.0));
    assert!(e.stage() == Stage::Entry || e.stage() == Stage::Boundary, "{}", e.text());
}

#[test]
fn trochoidal_recipe_a_convex_pocket_runs_and_is_never_silent_about_what_it_leaves() {
    // The slot has no island: the opening leaves its far ends to the fronts.
    let run = run_of(&recipe(&slot(20.0, (0.0, 0.0)), 0.0));
    assert!(run.gaps > 0 && run.notes.iter().any(|n| n.text() == NOT_PLANNED));
    assert_eq!(run.plan.distance.fronts().len(), run.plan.order.fronts().len(), "one order for each front");
    assert!(run.plan.strokes.strokes().len() >= run.plan.distance.fronts().len());
}
