//! #7534: the node editor of the Operation graph pane. One snarl node for
//! each stage-trace node (title, In, Out and a status line) and one snarl
//! wire for each trace wire. The editor moves, selects, pans and zooms; it
//! cannot add, remove, join or cut a node or a wire, so it has no path to
//! the stage data, a toolpath or a post.
//! Provenance: egui-snarl SnarlViewer, pattern as in the maintainer's
//! SheetMetalEditor_v1 (our own fresh code; no code or asset copied).

use egui::emath::TSTransform;
use egui::{Color32, Pos2, RichText, Ui, vec2};
use egui_snarl::ui::{BackgroundPattern, Grid, PinInfo, SnarlPin, SnarlStyle, SnarlViewer, SnarlWidget};
use egui_snarl::{InPin, InPinId, NodeId, OutPin, OutPinId, Snarl};

use camcraft_app::operation::stage_trace::{StageNode, StageResult, StageRole, StageTrace};

use super::Layout;

/// The id salt of the editor (its pan, zoom and selection live in egui
/// memory under it).
pub(crate) const EDITOR: &str = "op-graph-snarl";

/// The widest text in a node, in points at scale 1.
const TEXT_WIDTH: f32 = 200.0;

/// The read-only viewer of a stage trace. It keeps the view transform that
/// the editor reports (graph units to screen points) and nothing else.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct StageView {
    pub(crate) to_global: Option<TSTransform>,
}

/// The number of input pins of a node: a stage has one ("In"), an input
/// node (heights, boundaries) has none.
fn input_pins(node: &StageNode) -> usize {
    usize::from(node.role == StageRole::Stage)
}

/// The snarl graph of `trace` at `pos` (one position for each node; a
/// missing one is the origin). Node `i` of the trace is the `i`-th id of
/// the returned list. A wire to a node without an input pin, or to an index
/// outside the trace, is left out: a bad trace draws less, never more.
pub(crate) fn snarl_of(trace: &StageTrace, pos: &[Pos2]) -> (Snarl<StageNode>, Vec<NodeId>) {
    let mut snarl = Snarl::new();
    let ids: Vec<NodeId> = trace
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| snarl.insert_node(pos.get(i).copied().unwrap_or(Pos2::ZERO), node.clone()))
        .collect();
    for &(from, to) in &trace.wires {
        let (Some(&a), Some(&b), Some(target)) = (ids.get(from), ids.get(to), trace.nodes.get(to)) else {
            continue;
        };
        if input_pins(target) == 0 || from == to {
            continue;
        }
        snarl.connect(OutPinId { node: a, output: 0 }, InPinId { node: b, input: 0 });
    }
    (snarl, ids)
}

/// The editor style: grid background, fit on the first frame, no collapse
/// (the layout keeps positions only).
fn style() -> SnarlStyle {
    SnarlStyle {
        collapsible: Some(false),
        centering: Some(true),
        bg_pattern: Some(BackgroundPattern::Grid(Grid::new(vec2(40.0, 40.0), 0.0))),
        wire_width: Some(2.0),
        pin_size: Some(9.0),
        min_scale: Some(0.2),
        max_scale: Some(2.0),
        ..SnarlStyle::new()
    }
}

/// Draw `trace` in the editor at the positions of `layout`, and write the
/// positions back (a dragged node keeps its place in the next frame).
pub(crate) fn show(ui: &mut Ui, trace: &StageTrace, layout: &mut Layout) {
    let (mut snarl, ids) = snarl_of(trace, layout.for_trace(trace));
    let mut view = StageView::default();
    SnarlWidget::new().id_salt(EDITOR).style(style()).show(&mut snarl, &mut view, ui);
    layout.to_global = view.to_global;
    for (slot, id) in layout.pos.iter_mut().zip(&ids) {
        if let Some(info) = snarl.get_node_info(*id)
            && info.pos.x.is_finite()
            && info.pos.y.is_finite()
        {
            *slot = info.pos;
        }
    }
}

fn or_dash(s: &str) -> &str {
    if s.trim().is_empty() { "-" } else { s }
}

/// The colour of a node's status line: red for a refusal, dim for "not
/// available", the normal text colour for a stage that ran.
fn status_ink(ui: &Ui, result: &StageResult) -> Color32 {
    match result {
        StageResult::Refused(_) => ui.visuals().error_fg_color,
        StageResult::NotAvailable => crate::egui_app::theme::current().text_dim,
        StageResult::Ran => ui.visuals().text_color(),
    }
}

fn pin_info(ui: &Ui, result: &StageResult) -> PinInfo {
    PinInfo::circle().with_fill(status_ink(ui, result))
}

impl SnarlViewer<StageNode> for StageView {
    fn title(&mut self, node: &StageNode) -> String {
        node.name.to_owned()
    }

    fn show_header(&mut self, node: NodeId, _inputs: &[InPin], _outputs: &[OutPin], ui: &mut Ui, snarl: &mut Snarl<StageNode>) {
        let Some(n) = snarl.get_node(node) else { return };
        // Labels do not take the pointer: a drag on any text moves the node.
        ui.add(egui::Label::new(RichText::new(n.name).strong()).selectable(false));
        let tag = if n.role == StageRole::Input { "input" } else { "stage" };
        ui.add(egui::Label::new(RichText::new(tag).small().weak()).selectable(false));
    }

    fn inputs(&mut self, node: &StageNode) -> usize {
        input_pins(node)
    }

    fn outputs(&mut self, _node: &StageNode) -> usize {
        1
    }

    fn show_input(&mut self, pin: &InPin, ui: &mut Ui, snarl: &mut Snarl<StageNode>) -> impl SnarlPin + 'static {
        let Some(n) = snarl.get_node(pin.id.node) else { return PinInfo::circle() };
        ui.set_max_width(TEXT_WIDTH);
        ui.add(egui::Label::new(format!("In: {}", or_dash(&n.input))).truncate().selectable(false));
        pin_info(ui, &n.result)
    }

    fn show_output(&mut self, pin: &OutPin, ui: &mut Ui, snarl: &mut Snarl<StageNode>) -> impl SnarlPin + 'static {
        let Some(n) = snarl.get_node(pin.id.node) else { return PinInfo::circle() };
        ui.set_max_width(TEXT_WIDTH);
        ui.add(egui::Label::new(format!("Out: {}", or_dash(&n.output))).truncate().selectable(false));
        pin_info(ui, &n.result)
    }

    fn has_footer(&mut self, _node: &StageNode) -> bool {
        true
    }

    fn show_footer(&mut self, node: NodeId, _inputs: &[InPin], _outputs: &[OutPin], ui: &mut Ui, snarl: &mut Snarl<StageNode>) {
        let Some(n) = snarl.get_node(node) else { return };
        let line = n.result.line();
        let ink = status_ink(ui, &n.result);
        ui.set_max_width(TEXT_WIDTH);
        ui.add(egui::Label::new(RichText::new(line.clone()).color(ink)).truncate().selectable(false)).on_hover_text(line);
    }

    fn current_transform(&mut self, to_global: &mut TSTransform, _snarl: &mut Snarl<StageNode>) {
        self.to_global = Some(*to_global);
    }

    // Read-only: the editor never joins, cuts or drops a wire. The trace is
    // the record; a drag of a wire end changes nothing.
    fn connect(&mut self, _from: &OutPin, _to: &InPin, _snarl: &mut Snarl<StageNode>) {}

    fn disconnect(&mut self, _from: &OutPin, _to: &InPin, _snarl: &mut Snarl<StageNode>) {}

    fn drop_outputs(&mut self, _pin: &OutPin, _snarl: &mut Snarl<StageNode>) {}

    fn drop_inputs(&mut self, _pin: &InPin, _snarl: &mut Snarl<StageNode>) {}
}
