//! The way out of a refusal that asks for the retract of the post (LinuxCNC):
//! the button "Set Retract" lands on its row in the Post window, marked.
//! Provenance: our own design over our own field search and field mark.

use egui::Context;

use crate::egui_app::layout::{field_find, field_mark};

/// The page of the Post window for the field search and the field mark.
const PAGE: &str = "camcraft.post-window";

/// The title that the LinuxCNC post gives the row.
pub(crate) const ROW: &str = "Retract before tool change and at the end";

/// Ask the Post window for the row.
pub(crate) fn ask(ctx: &Context, doc: u64) {
    field_find::request_on(ctx, ROW, PAGE);
    field_mark::set(ctx, PAGE, ROW, 0, doc);
}

/// The Settings tab of the Post window draws this frame, before its rows.
pub(crate) fn on_page(ctx: &Context, doc: u64) {
    field_find::on_own_page(ctx, PAGE);
    field_mark::on_own_page(ctx, PAGE, doc);
}
