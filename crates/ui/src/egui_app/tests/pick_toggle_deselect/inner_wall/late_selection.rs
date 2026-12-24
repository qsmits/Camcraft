//! Regressions for a draft edited before Select all answers.
//! Gate map: covers ui::geo_pick_toggle.

use super::*;
use camcraft_app::{geometry::cube, machining2d::Side};

#[test]
fn owner_contour_scoped_late_answer_checks_each_draft_field() {
    let mut facets = Vec::new();
    for x in 0..50 {
        let x = f64::from(x) * 5.;
        facets.extend(
            cube(Point3::new(x, 0., 0.), Point3::new(x + 3., 3., 10.))
                .facets
                .iter()
                .copied(),
        );
    }
    let mut h = model_page(Mesh::from_facets(facets), Side::Auto);
    let st = &mut h.state_mut().state;
    for field in ["Bottom", "Side", "Source", "Operation", "Kind"] {
        let before = st.op_ui.params.clone();
        let name = st.op_ui.src_name.clone();
        let mode = st.geo_pick;
        crate::geo_pick_toggle::select_outlines(st, false);
        assert!(st.edge_job.is_some(), "large job queued");
        let OpParams::Contour { bottom_z, side, .. } = &mut st.op_ui.params else {
            panic!("contour")
        };
        match field {
            "Bottom" => *bottom_z = Height::fixed(3.),
            "Side" => *side = Side::Inside,
            "Source" => st.op_ui.src_name = "new model".into(),
            "Operation" => st.op_ui.params = operation::seed_params(OpType::Trace.ordinal()),
            _ => st.geo_pick = GeoPick::Edge,
        }
        crate::geo_pick_toggle::poll(st, false);
        assert!(
            st.edge_job.is_none() && st.pending.is_empty(),
            "{field} edit must dismiss the old job"
        );
        st.op_ui.params = before;
        st.op_ui.src_name = name;
        st.geo_pick = mode;
    }
}
