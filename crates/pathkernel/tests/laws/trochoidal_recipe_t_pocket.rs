//! #4895 step b5, law `trochoidal_recipe` (control 3): the T pocket of control
//! 2 by edge walking (`docs/design/path-kernel-k0-rev3.md` 6.3,
//! `docs/decisions/4895-control3-setup.md`): S at X0 Y28 (a pick), the helix
//! D6 at 3 deg, the opening spiral with the cap 20, the corner round R2.
//!
//! The reading on this head: the distance stage (b1) refuses the clearing
//! region of the T by name, `FRONTS_NOT_REACHED`, and the recipe carries
//! that refusal with the stage named. Control 3 does not pass: the recipe
//! does not change a shared stage (`docs/decisions/4895-b5-trochoidal-recipe.md`,
//! open question 1). This law pins the refusal, so a stage that starts to
//! pass the T turns it red and the control 3 laws of the fronts are written then.

use super::boundary_field::p;
use super::finish_lap::t_pocket;
use super::trochoidal_recipe::{recipe, refused, setup};
use camcraft_pathkernel::Stage;
use camcraft_pathkernel::distance::FRONTS_NOT_REACHED;

#[test]
fn trochoidal_recipe_control_3_t_pocket_is_refused_by_the_distance_stage_by_name() {
    let s = setup(t_pocket(), vec![], p(0.0, 28.0));
    let e = refused(&recipe(&s, 2.0));
    assert_eq!((e.stage(), e.reason()), (Stage::Distance, FRONTS_NOT_REACHED), "{}", e.text());
    assert!(e.text().contains("entry point"), "the text of the stage with its fix: {}", e.text());
    // The refusal is the stage's own: the opening spiral and the helix of control 2 ran before it.
    assert!(e.refusal().fix_text().is_some());
}
