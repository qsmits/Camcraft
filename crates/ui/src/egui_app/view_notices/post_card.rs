//! #7054: the post's card at the bottom centre of the view while a post is
//! checked: the kit’s text and Cancel controls with the stage and time.
//! Provenance: CamCraft’s UI over the SolidCraft kit.

use egui::{Align, Layout, Rect, TextWrapMode, Ui, pos2};
use solidcraft_ui_kit::{Button, Text, button, text};

use super::progress_card::{card_frame, card_width};
use crate::egui_app::issues_card::jobs::clock;
use crate::post_job::PostProgress;
use crate::state::State;

/// The card's Cancel label.
pub(crate) const CANCEL_POST: &str = "Cancel post";
pub(crate) const CANCEL_SCOPE: &str = "Post job cancel";

pub(crate) fn focused_cancel_id() -> egui::Id {
    egui::Id::unique("focused-post-cancel")
}

/// "checking · 0:12": the stage and the time.
pub(crate) fn stage_text(p: &PostProgress) -> String {
    let stage = if p.waiting { "waiting" } else { "checking" };
    format!("{stage} \u{b7} {}", clock(p.secs))
}

/// The stage and Cancel keep their natural width. Give the filename the
/// remaining space until the worker has measured progress.
pub(crate) fn post_row(ui: &mut Ui, p: &PostProgress, cancel: &str) -> bool {
    let action = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        let cancel = solidcraft_ui_kit::named_control(ui, CANCEL_SCOPE, |ui| button(ui, cancel, Button::Normal));
        text(ui, &stage_text(p), Text::Inline);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
            text(ui, &p.name, Text::Inline);
        });
        cancel
    }).inner;
    if action.enabled() && action.has_focus() {
        ui.ctx().data_mut(|data| data.insert_temp(focused_cancel_id(), action.id));
    }
    // Cancel owns a primary press on the visible button. Waiting for
    // release would leave time to publish a result during the gesture.
    let origin = ui.input(|input| input.pointer.primary_pressed().then(|| input.pointer.press_origin()).flatten());
    action.clicked() || action.enabled() && origin.is_some_and(|pos| {
        action.interact_rect.contains(pos) && ui.ctx().layer_id_at(pos) == Some(action.layer_id)
    })
}

/// Paint the card at the bottom centre of `free`, inside the window, and
/// return its rect.
pub(super) fn paint(ui: &mut Ui, free: Rect, state: &mut State) -> Option<Rect> {
    let p = state.post_progress()?;
    let screen = ui.ctx().content_rect();
    if !free.is_finite() || !screen.is_finite() {
        return None;
    }
    let width = card_width(free, screen);
    let frame = card_frame(ui);
    let margin = frame.total_margin().sum();
    let inner = (width - margin.x).max(0.0);
    // The row's height is known, so the card stands in its place from its
    // first frame and a quick press on Cancel does not miss it.
    let height = solidcraft_theme::Tokens::get().control_height.max(ui.spacing().interact_size.y) + margin.y;
    let left = (free.center().x - width * 0.5).clamp(screen.left(), (screen.right() - width).max(screen.left()));
    let top = (free.bottom() - height).clamp(screen.top(), (screen.bottom() - height).max(screen.top()));
    let shown = egui::Area::new(egui::Id::unique("view-post-card"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(left, top))
        .show(ui.ctx(), |ui| {
            frame.show(ui, |ui| {
                ui.set_width(inner);
                post_row(ui, &p, CANCEL_POST)
            })
            .inner
        });
    if shown.inner {
        state.cancel_post();
    }
    Some(shown.response.rect)
}
