//! Wall height must track model replacement or diagnose a lost wall.
//! Gate map: covers app::commands::UpdateModel, app::operation::heights.

use super::*;
use camcraft_app::{commands::UpdateModel, geometry::cube, machining2d::Side};

#[test]
fn owner_contour_scoped_wall_height_survives_model_replacement() {
    let body = |top| cube(Point3::new(-15., -15., 2.), Point3::new(15., 15., top));
    let mut h = model_page(body(10.), Side::Outside);
    click_world(&mut h, [0., -15., 7.], Mods::default());
    assert!(!picks(&h, OP).is_empty(), "{}", h.state().state.status);
    let st = &mut h.state_mut().state;
    st.history.execute(
        &st.world,
        UpdateModel::new(&st.world, "block", body(15.)).expect("raise wall"),
    );
    for expected in [15., 10., 15.] {
        let op = model::operation_of(&st.world, &model::find_by_name(&st.world, OP).expect("op"))
            .expect("op");
        let OpParams::Contour { top_z, .. } = op.params else {
            panic!("contour")
        };
        let got = operation::resolve_height(&st.world, None, Some(&op.src), top_z);
        if expected == 15. && got.is_none() {
            let why = operation::missing_source(&st.world, None, Some(&op.src), top_z.reference);
            assert!(
                why.is_some_and(|s| s.contains("wall")),
                "missing diagnostic: {why:?}"
            );
        } else {
            assert_eq!(got, Some(expected), "silent stale wall height");
        }
        if expected == 10. {
            assert!(st.history.redo(&st.world));
        } else {
            assert!(st.history.undo(&st.world));
        }
    }
}
