//! Flow v1 design 2.4 on the operation pages: the page never scrolls at the
//! default sizes - when two open groups do not fit the card, the group
//! opened first folds, unless it holds the focus. Never while the page holds
//! an unapplied edit (the fold would hide what Apply lands).
//! Provenance: our own page law; no vendor material.

use camcraft_app::operation::OpType;
use egui::Ui;

use crate::state::State;

/// After the groups are drawn: fold the first-opened group when the page
/// runs past the card's end, and bring the group that stays into view.
pub(super) fn fold_to_fit(ui: &mut Ui, state: &mut State, kind: OpType, spans: &[(usize, std::ops::Range<f32>)]) {
    if spans.len() < 2 || ui.min_rect().bottom() <= ui.clip_rect().bottom() + 0.5 || state.has_page_edits() {
        return;
    }
    let focus = ui.ctx().memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)).map(|r| r.rect.center().y);
    let keep = focus.and_then(|y| spans.iter().find(|(_, s)| s.contains(&y)).map(|(g, _)| *g));
    if let Some(stays) = state.op_groups.fold_first_opened(kind, keep) {
        state.op_groups.reveal = Some((kind, stays));
        ui.ctx().request_repaint();
    }
}
