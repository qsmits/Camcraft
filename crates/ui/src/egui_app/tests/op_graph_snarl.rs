//! #7534: the Operation graph pane is an egui-snarl node editor. The editor
//! has one node for each stage-trace node and one wire for each trace wire;
//! a node drag moves only the pane's layout (kept across frames); the
//! viewer cannot join, cut or drop a wire, and the document stays the same.
//! Provenance: our own tests over our own pane; no vendor material.

use camcraft_app::operation::stage_trace::{NoStages, POCKET_NODES, StageTrace, stage_trace};
use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use egui_snarl::ui::SnarlViewer;
use egui_snarl::{InPinId, OutPinId};

use super::*;
use crate::egui_app::dialog_tests::{opened, pocket};
use crate::egui_app::operation_graph::{self, Layout, StageView, snarl_of};

fn pocket_state() -> crate::state::State {
    let mut state = opened(pocket(camcraft_app::machining3d::Entry3D::Plunge));
    state.debug_op_graph = true;
    state
}

fn trace_of(state: &crate::state::State) -> StageTrace {
    stage_trace(&state.world, "Op", &NoStages).expect("pocket graph")
}

fn graph_harness(state: crate::state::State) -> Harness<'static, crate::state::State> {
    Harness::builder()
        .with_size(Vec2::new(1400.0, 600.0))
        .build_ui_state(|ui, st: &mut crate::state::State| operation_graph::body(ui, st, &NoStages), state)
}

#[test]
fn the_editor_has_one_node_for_each_trace_node_and_one_wire_for_each_trace_wire() {
    let trace = trace_of(&pocket_state());
    let pos = operation_graph::first_layout(&trace);
    let (snarl, ids) = snarl_of(&trace, &pos);
    assert_eq!(ids.len(), trace.nodes.len());
    assert_eq!(snarl.nodes().count(), POCKET_NODES.len());
    for (i, id) in ids.iter().enumerate() {
        let info = snarl.get_node_info(*id).expect("node");
        assert_eq!(info.value, trace.nodes[i], "node {i} carries its stage data unchanged");
        assert_eq!(info.pos, pos[i], "node {i} stands at its layout position");
    }
    let mut wires: Vec<(usize, usize)> = snarl
        .wires()
        .map(|(o, i)| {
            let from = ids.iter().position(|id| *id == o.node).expect("from");
            let to = ids.iter().position(|id| *id == i.node).expect("to");
            (from, to)
        })
        .collect();
    let mut want = trace.wires.clone();
    wires.sort_unstable();
    want.sort_unstable();
    assert_eq!(wires, want, "each trace wire is a snarl wire, and no other");
}

#[test]
fn a_bad_wire_is_left_out_not_drawn() {
    let mut trace = trace_of(&pocket_state());
    trace.wires.extend([(2, 0), (3, 99), (4, 4)]); // into an input node, outside, onto itself
    let (snarl, _) = snarl_of(&trace, &[]);
    assert_eq!(snarl.wires().count(), 8, "only the eight good wires");
}

#[test]
fn the_viewer_cannot_join_cut_or_drop_a_wire() {
    let trace = trace_of(&pocket_state());
    let (mut snarl, ids) = snarl_of(&trace, &operation_graph::first_layout(&trace));
    let before: Vec<_> = snarl.wires().collect();
    let out = snarl.out_pin(OutPinId { node: ids[0], output: 0 });
    let inp = snarl.in_pin(InPinId { node: ids[2], input: 0 });
    let new_in = snarl.in_pin(InPinId { node: ids[6], input: 0 });
    let mut view = StageView::default();
    view.disconnect(&out, &inp, &mut snarl);
    view.drop_outputs(&out, &mut snarl);
    view.drop_inputs(&inp, &mut snarl);
    view.connect(&out, &new_in, &mut snarl);
    assert_eq!(snarl.wires().collect::<Vec<_>>(), before, "the wires stay as the trace says");
}

#[test]
fn the_layout_is_kept_across_frames_and_reset_for_another_operation() {
    let mut h = graph_harness(pocket_state());
    h.run_steps(3);
    let trace = trace_of(h.state());
    assert_eq!(h.state().op_graph_layout.operation, "Op");
    assert_eq!(h.state().op_graph_layout.pos, operation_graph::first_layout(&trace), "first layout");
    // A moved node (as a drag leaves it) stays where it is.
    let moved = Pos2::new(-333.0, 777.0);
    h.state_mut().op_graph_layout.pos[3] = moved;
    h.run_steps(3);
    assert_eq!(h.state().op_graph_layout.pos[3], moved, "the position persists across frames");
    // Positions of another operation (or a broken list) start again.
    let mut other = Layout { operation: "Other".into(), pos: vec![moved; trace.nodes.len()], to_global: None };
    assert_eq!(other.for_trace(&trace), operation_graph::first_layout(&trace).as_slice());
    let mut broken = Layout { operation: "Op".into(), pos: vec![Pos2::new(f32::NAN, 0.0); trace.nodes.len()], to_global: None };
    assert_eq!(broken.for_trace(&trace), operation_graph::first_layout(&trace).as_slice());
}

#[test]
fn a_node_drag_moves_the_node_and_changes_only_the_layout() {
    let state = pocket_state();
    let project = camcraft_app::project::save_text(&state.world).expect("project text");
    let mut h = graph_harness(state);
    h.run_steps(4);
    let before = h.state().op_graph_layout.pos.clone();
    // The accessibility rects are in graph units; the editor's transform
    // maps them to the screen.
    let to_screen = h.state().op_graph_layout.to_global.expect("the editor reported its view");
    let grip = to_screen * h.get_by_label("Order").rect().center();
    let to = grip + Vec2::new(120.0, 60.0);
    h.event(Event::PointerMoved(grip));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: grip, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    for k in 1..=6 {
        h.event(Event::PointerMoved(grip + (to - grip) * (k as f32 / 6.0)));
        h.run_steps(1);
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
    let after = h.state().op_graph_layout.pos.clone();
    assert_ne!(after[3], before[3], "the Order node moved: {:?} -> {:?}", before[3], after[3]);
    assert!(after[3].x > before[3].x && after[3].y > before[3].y, "it moved with the pointer");
    for i in (0..after.len()).filter(|&i| i != 3) {
        assert_eq!(after[i], before[i], "node {i} stays");
    }
    h.run_steps(3);
    assert_eq!(h.state().op_graph_layout.pos[3], after[3], "the new place is kept");
    assert_eq!(camcraft_app::project::save_text(&h.state().world).expect("project text"), project, "read-only");
    assert!(h.state().pending.is_empty(), "the pane queues no command");
}

#[test]
fn each_node_shows_its_title_in_out_and_status_line() {
    let mut h = graph_harness(pocket_state());
    h.run_steps(3);
    for (name, _) in POCKET_NODES {
        assert!(h.query_by_label(name).is_some(), "node {name} has its title");
    }
    let stages = POCKET_NODES.iter().filter(|n| n.1 == camcraft_app::operation::stage_trace::StageRole::Stage).count();
    assert_eq!(h.query_all_by_label("In: -").count(), stages, "each stage has an In row");
    assert_eq!(h.query_all_by_label("Out: -").count(), POCKET_NODES.len(), "each node has an Out row");
    assert_eq!(h.query_all_by_label("not available").count(), POCKET_NODES.len(), "and a status line");
}
