use super::*;

use crate::machining2d::FaceHoles;
use crate::operation::Height;

fn face(holes: FaceHoles) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(4.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// M13.11: the hole law rides the file only away from its default,
/// so every earlier save stays byte-identical and reads as `lift`.
#[test]
fn the_file_carries_the_hole_law_only_away_from_its_default() {
    let s = serde_json::to_string(&ParamsDto::from_params(&face(FaceHoles::Lift))).expect("json");
    assert!(!s.contains("holes"), "{s}");
    let back: ParamsDto = serde_json::from_str(&s).expect("read");
    assert!(matches!(back.to_params(), OpParams::Face { holes: FaceHoles::Lift, .. }));
    let s = serde_json::to_string(&ParamsDto::from_params(&face(FaceHoles::CutAir))).expect("json");
    assert!(s.contains("\"holes\":\"cut_air\""), "{s}");
    let back: ParamsDto = serde_json::from_str(&s).expect("read");
    assert!(matches!(back.to_params(), OpParams::Face { holes: FaceHoles::CutAir, .. }));
}

/// #7910: the row direction rides the file only away from `along_x`, so an
/// earlier save stays byte-identical and keeps its rows; a new Face's
/// `auto` and a stated `along_y` read back as written.
#[test]
fn the_file_carries_the_row_direction_only_away_from_along_x() {
    use crate::machining2d::FaceRows;
    let s = serde_json::to_string(&ParamsDto::from_params(&face(FaceHoles::Lift))).expect("json");
    assert!(!s.contains("rows"), "{s}");
    let back: ParamsDto = serde_json::from_str(&s).expect("read");
    assert!(matches!(back.to_params(), OpParams::Face { ref picks, .. } if picks.face_rows == FaceRows::AlongX));
    for (rows, word) in [(FaceRows::Auto, "\"rows\":\"auto\""), (FaceRows::AlongY, "\"rows\":\"along_y\"")] {
        let mut p = face(FaceHoles::Lift);
        if let OpParams::Face { picks, .. } = &mut p {
            picks.face_rows = rows;
        }
        let s = serde_json::to_string(&ParamsDto::from_params(&p)).expect("json");
        assert!(s.contains(word), "{s}");
        let back: ParamsDto = serde_json::from_str(&s).expect("read");
        assert_eq!(back.to_params(), p);
    }
}

/// #7910 walk: `fitted` (even rows, the rapid entry) rides the file only
/// on a new Face; an earlier save has no key and reads back unfitted.
#[test]
fn the_file_carries_fitted_only_on_a_new_face() {
    let s = serde_json::to_string(&ParamsDto::from_params(&face(FaceHoles::Lift))).expect("json");
    assert!(!s.contains("fitted"), "{s}");
    let mut p = face(FaceHoles::Lift);
    if let OpParams::Face { picks, .. } = &mut p {
        picks.fitted = true;
    }
    let s = serde_json::to_string(&ParamsDto::from_params(&p)).expect("json");
    assert!(s.contains("\"fitted\":true"), "{s}");
    let back: ParamsDto = serde_json::from_str(&s).expect("read");
    assert_eq!(back.to_params(), p);
}
