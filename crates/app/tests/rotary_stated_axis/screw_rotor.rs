//! #7175: the reporter's screw rotor on a stated A - Rotary Parallel
//! plans the proved wrap passes, Rotary Contour stays locked.

use camcraft_app::model;

use super::{MICROARC, contour, generate, parallel, screw, world_on};

#[test]
fn the_screw_rotor_on_a_stated_line_plans_proved_passes_and_names_its_rest() {
    // The reporter's part: clamped ON the stated A line, its lobes
    // helical. #7175: Rotary Parallel no longer runs the laid raster
    // there - it plans the radial-drop wrap passes, every move proved
    // by the swept-ball guard. Passes along the axis cannot reach into
    // the helical flutes everywhere: the verify names the rest they
    // leave and blocks the post (never silent), and it finds no gouge.
    let world = world_on(screw(2.0), parallel(None), Some(MICROARC));
    generate(&world).expect("Rotary Parallel plans the proved wrap passes");
    let e = model::find_by_name(&world, "OP").expect("op");
    let cached = model::toolpath_of(&world, &e).expect("a cached path");
    assert!(cached.path.notes.iter().any(|n| n.contains("not a shape of revolution")), "{:?}", cached.path.notes);
    let rest_only = |w: &camcraft_app::verify::Warning| {
        matches!(w, camcraft_app::verify::Warning::Envelope { gouge_mm, .. } if *gouge_mm == 0.0)
    };
    let blocking: Vec<_> = cached.warnings.iter().filter(|w| w.blocks_post()).collect();
    // The rotor still cannot be posted: the verify names the rest the
    // axial passes leave in the flutes (2.2 mm read at #7328) and blocks
    // the post - an empty list would pass `all` and prove nothing.
    assert!(
        blocking.iter().any(|w| matches!(
            w,
            camcraft_app::verify::Warning::Envelope { gouge_mm, rest_mm, .. } if *gouge_mm == 0.0 && *rest_mm > 1.0
        )),
        "the verify must name the flutes' rest and block the post: {:?}",
        cached.warnings
    );
    assert!(blocking.iter().all(|w| rest_only(w)), "only rest blocks the post, never a gouge: {:?}", cached.warnings);
    // The ring kind still plans contact for a turned surface: locked,
    // refused by name, no path cached.
    let world = world_on(screw(2.0), contour(None), Some(MICROARC));
    let err = generate(&world).expect_err("Rotary Contour stays locked on helical lobes");
    assert!(err.contains("disagree with the stated rotary line (A)"), "{err}");
    assert!(err.contains("share no rotation axis"), "{err}");
    assert!(err.contains("not supported yet (#2772)"), "{err}");
    let e = model::find_by_name(&world, "OP").expect("op");
    assert!(model::toolpath_of(&world, &e).is_none(), "no path is cached for a refused op");
}
