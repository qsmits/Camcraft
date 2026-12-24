//! Destructive document question. Provenance: CamCraft's kit window and
//! toast conventions. The kit Confirm accents its destructive action, so
//! use its modal, a Window with a primary Cancel, and a danger left action.

use egui::{Context, Id};
use solidcraft_ui_kit::{self as kit, Action, Button, Container, Surface, frame::Side};

use crate::state::{CommandKind, State};
use super::Prompt;

/// The operations that the question names; the others are a number.
const NAMED: usize = 3;
/// What goes with the last part.
pub(crate) const NO_PART_LEFT: &str = "Without it nothing checks the cuts against the part.";

pub(crate) fn window(ctx: &Context, state: &mut State) {
    let Some(q) = &state.deletion.ask else { return };
    if !super::takes_keys(state, Prompt::DocumentDelete) || kit::input_blocked() {
        return;
    }
    let id = Id::unique("document-delete");
    let title = match q.names.as_slice() {
        [one] => format!("Delete {one}?"),
        names => format!("Delete {} items?", names.len()),
    };
    let what = if q.names.len() == 1 { "it" } else { "this selection" };
    let who = match q.users.as_slice() {
        [] => String::new(),
        few if few.len() <= NAMED => format!(": {}", few.join(", ")),
        many => format!(": {} and {} more", many[..NAMED].join(", "), many.len() - NAMED),
    };
    let uses = match q.uses {
        0 => String::new(),
        1 => format!("1 operation uses {what}{who}."),
        n => format!("{n} operations use {what}{who}."),
    };
    let stock = match q.stocks.as_slice() {
        [] => String::new(),
        [one] if one.is_empty() => format!("The stock is made from {what}."),
        some => format!("The stock of {} is made from {what}.", some.join(", ")),
    };
    let t = solidcraft_theme::Tokens::get();
    let frame = Container::new(ctx, Surface::Window).frame(ctx, t.dialog_body, Side::Right).inner_margin(0.0);
    let mut delete = false;
    let (closed, action) = Container::new(ctx, Surface::Window)
        .modal(id)
        .backdrop_color(t.tab_on_fill_dark.gamma_multiply(0.35))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width((1.5 * t.form_card_width).min(ctx.content_rect().width()));
            let response = solidcraft_ui_kit::Window::new(id, "delete", &title).actions("Cancel", "", None).fields().content(
                ui,
                true,
                |ui| {
                    if !uses.is_empty() {
                        super::message(ui, uses);
                    }
                    if !stock.is_empty() {
                        super::message(ui, stock);
                    }
                    if q.last_part {
                        super::message(ui, NO_PART_LEFT.to_owned());
                    }
                    if q.names.len() > 1 {
                        super::message(ui, q.names.join(", "));
                    }
                    if !q.cascade.is_empty() {
                        super::message(ui, format!("Also deletes {}.", q.cascade.join(", ")));
                    }
                    for (setup, ops) in &q.takers {
                        super::message(ui, match ops {
                            0 => format!("{setup} takes its stock from here."),
                            1 => format!("{setup} takes its stock from here: 1 operation must be generated again."),
                            n => format!("{setup} takes its stock from here: {n} operations must be generated again."),
                        });
                    }
                },
                |ui| {
                    delete = kit::button(ui, "Delete", Button::DangerOutlined).clicked();
                },
            );
            Container::finish_content(ui, frame);
            response
        }).inner;
    if closed || action != Action::None || delete {
        state.pending.push_back(CommandKind::AnswerDelete {
            revision: q.revision,
            delete: delete && !closed && action == Action::None,
        });
    }
}
