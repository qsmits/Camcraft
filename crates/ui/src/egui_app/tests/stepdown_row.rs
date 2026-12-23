//! #1531: the 3D Finish page's Stepdown row. It shows for the Waterline
//! pattern only (the one pattern that reads the field): Auto for a
//! ball-nose (the scallop law spaces its levels), a stated value for a
//! flat end mill or bull-nose, which the page seeds on Waterline.
//! With `CAMCRAFT_1531_EVIDENCE_DIR` set, the pages are also rendered to
//! PNG for the PR's screenshots (never snapshot goldens).
//! Provenance: our own regression pin over the mill3d page's draft
//! params; the seeded demo document; no vendor material consulted.

use super::*;
use camcraft_app::finishing3d::FinishPattern;

#[path = "spacing_row.rs"]
mod spacing_row; // #6371: the Parallel spacing note's tests ride this module (tests.rs stays its size).

/// A real page render for PR evidence, only when asked for.
fn evidence(h: &mut Harness<'static, ShellUi>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_1531_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        let path = std::path::PathBuf::from(dir).join(format!("{name}.png"));
        h.render().expect("render 3D Finish page").save(path).expect("save 3D Finish evidence");
    }
}

/// The seeded demo with `tool` on the rack and a new 3D Finish open on
/// its Passes tab.
fn finish_page(tool: &str) -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &[tool]);
    crate::actions::add_operation(&mut h.state_mut().state, camcraft_app::operation::OpType::Finish3D as usize);
    h.state_mut().state.op_tab = 2; // Passes - the row's own tab
    h.run_steps(2);
    h
}

fn set_pattern(h: &mut Harness<'static, ShellUi>, pat: FinishPattern) {
    if let OpParams::Finish3D { pattern, .. } = &mut h.state_mut().state.op_ui.params {
        *pattern = pat;
    }
    h.run();
}

#[test]
fn the_stepdown_row_shows_for_waterline_only() {
    let mut h = finish_page("BN-0600");
    assert_eq!(h.state().state.op_ui.tool, "BN-0600", "quick-add mounts the ball");
    set_pattern(&mut h, FinishPattern::Waterline);
    evidence(&mut h, "1531-ball-waterline");
    assert!(h.query_by_label("Stepdown").is_some(), "Waterline reads the stepdown");
    // Card grammar G8 (coordinator, 22 Dec): the pass-start reason is the
    // hover of its own row (the row's description), never a line that could
    // read as if it were about the Stepdown row under it.
    let note = crate::egui_app::pass_start_row::finish3d_no_ring_order("Waterline");
    let holder = h.query_all_by(|n| n.description().is_some_and(|d| d.contains(&note))).next().expect("the pass-start reason").rect().max.y;
    assert!(h.get_by_label("Stepdown").rect().min.y >= holder, "the Stepdown row sits under the Pass starts at row");
    for pat in [FinishPattern::Parallel, FinishPattern::Scallop, FinishPattern::Contour, FinishPattern::Pencil] {
        set_pattern(&mut h, pat);
        assert!(h.query_by_label("Stepdown").is_none(), "{pat:?} does not read the stepdown");
    }
}

#[test]
fn a_flat_end_mill_finish_starts_on_waterline_with_its_stepdown_row() {
    let mut h = finish_page("EM-0600-4FL");
    let tool = h.state().state.op_ui.tool.clone();
    let kind = camcraft_app::model::find_by_name(&h.state().state.world, &tool)
        .and_then(|e| camcraft_app::model::tool_of(&h.state().state.world, &e))
        .map(|t| t.kind);
    assert_eq!(kind, Some(camcraft_app::tools::ToolKind::EndMill), "{tool}: a flat end mill is mounted");
    let OpParams::Finish3D { pattern, .. } = &h.state().state.op_ui.params else {
        panic!("a 3D Finish draft");
    };
    assert_eq!(*pattern, FinishPattern::Waterline, "the page seeds Waterline for a flat end mill");
    if let OpParams::Finish3D { stepdown, .. } = &mut h.state_mut().state.op_ui.params {
        *stepdown = Some(1.0);
    }
    h.run_steps(2);
    evidence(&mut h, "1531-flat-waterline-stepdown");
    assert!(h.query_by_label("Stepdown").is_some(), "the row is on the page");
}
