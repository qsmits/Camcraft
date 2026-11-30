//! Navigation for a CamCraft guide, using the existing form controls (#4566).

use egui::{Label, RichText, Sense, Ui};

pub(crate) enum Direction {
    Back,
    Next,
    Cancel,
    Finish,
}

/// Draw the modal title with the theme's readable text ink. The step
/// heading still owns focus.
pub(crate) fn modal_title(ui: &mut Ui, title: &str) {
    let ink = super::super::theme::current().text;
    super::list_row(ui, RichText::new(title).strong().color(ink));
}

/// Give each step a visible, focusable name without changing the guide's draft.
pub(crate) fn heading(ui: &mut Ui, index: usize, total: usize, name: &str, focus: bool) {
    let text = RichText::new(format!("Step {index} of {total}: {name}")).heading();
    let label = ui.add(Label::new(text).sense(Sense::focusable_noninteractive()));
    if focus {
        label.request_focus();
    }
}

pub(crate) fn navigation(
    ui: &mut Ui,
    first: bool,
    last: bool,
    blocked: Option<&str>,
) -> Option<Direction> {
    ui.separator();
    if let Some(why) = blocked {
        super::super::error_text::error_text(ui, ui.visuals().error_fg_color, why);
    }
    ui.horizontal(|ui| {
        let back = super::button_enabled(ui, !first, "Back")
            .on_disabled_hover_text("This is the first step.");
        let forward =
            super::button_enabled(ui, blocked.is_none(), if last { "Finish" } else { "Next" })
                .on_disabled_hover_text(blocked.unwrap_or_default());
        let cancel = super::button(ui, "Cancel");
        if back.clicked() {
            Some(Direction::Back)
        } else if forward.clicked() {
            Some(if last {
                Direction::Finish
            } else {
                Direction::Next
            })
        } else if cancel.clicked() {
            Some(Direction::Cancel)
        } else {
            None
        }
    })
    .inner
}
