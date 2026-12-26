//! The header of a fold group, on the operation page (#5502, its groups are
//! in `table`) and on the Setup home - a rule above, the kit's disclosure
//! chevron, the title, a warn glyph when the group has a problem, and the
//! one-line summary at the right, also while the group is open.
//! The header is chrome (custom paint); the rows inside a group go
//! through the form helpers.
//!
//! Provenance: our own code; no HSMWorks material involved.

use egui::{Align2, FontId, Sense, Ui, Vec2};

use super::super::theme::Tokens;

/// The size of the title and of the summary, in points.
const TITLE_PT: f32 = 13.0;
const SUMMARY_PT: f32 = 11.5;

/// What a group header shows besides its title and summary.
pub(super) struct Marks<'a> {
    /// The reason of the group's problem.
    pub warn: Option<&'a str>,
    /// The group holds the field that fixes an issue.
    pub field: bool,
}

/// One group header. `marks.warn` is the reason of the group's problem (a warn
/// glyph with that hover); `marks.field` puts the kit's attention dot after the
/// title (the group holds the field that fixes an issue). Returns the header's response (a click folds
/// or opens it).
pub(super) fn header(ui: &mut Ui, pal: &Tokens, warn_ink: egui::Color32, title: &str, summary: &str, marks: &Marks<'_>, open: bool) -> egui::Response {
    let h = pal.row_height.max(ui.spacing().interact_size.y);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    let painter = ui.painter_at(rect.expand2(Vec2::new(0.0, 1.0)));
    painter.hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0, pal.border));
    let ink = if resp.hovered() { pal.text } else { pal.text_dim };
    super::super::icons::ensure_kit_icons();
    let chevron = egui::pos2(rect.left() + 8.0, rect.center().y);
    solidcraft_ui_kit::disclosure(&painter, chevron, open, ink);
    let font = solidcraft_ui_kit::type_face::semibold(TITLE_PT);
    let title_rect = painter.text(egui::pos2(rect.left() + 18.0, rect.center().y), Align2::LEFT_CENTER, title, font.clone(), pal.text);
    let mut left = title_rect.right() + 6.0;
    if let Some(why) = marks.warn {
        let g = painter.text(egui::pos2(left, rect.center().y), Align2::LEFT_CENTER, "\u{26A0}", font.clone(), warn_ink);
        left = g.right() + 6.0;
        let hit = egui::Rect::from_min_max(egui::pos2(g.left(), rect.top()), egui::pos2(g.right(), rect.bottom()));
        let r = ui.interact(hit, ui.scope_id().with(("op_group_warn", title)), Sense::hover());
        r.on_hover_text(why);
    }
    if marks.field {
        // The kit puts the dot in the top right corner of its target.
        let inset = solidcraft_theme::Tokens::get().space_3;
        let dot = egui::pos2(left + 4.0, rect.center().y);
        let target = egui::Rect::from_min_max(egui::pos2(left, dot.y - inset), egui::pos2(dot.x + inset, dot.y + inset));
        solidcraft_ui_kit::attention_mark(&painter, target, None);
        left = dot.x + 10.0;
    }
    if !summary.is_empty() {
        let room = (rect.right() - 4.0 - left).max(0.0);
        let mut job = egui::text::LayoutJob::single_section(summary.to_owned(), egui::TextFormat::simple(FontId::proportional(SUMMARY_PT), pal.text_dim));
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let pos = egui::pos2(rect.right() - 4.0 - galley.size().x, rect.center().y - galley.size().y * 0.5);
        painter.galley(pos, galley, pal.text_dim);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let summary = summary.to_owned();
    ui.ctx().accesskit_node_builder(resp.id, |b| {
        b.set_expanded(open);
        b.set_description(summary);
    });
    resp.on_hover_text(if open { format!("fold {title}") } else { format!("open {title}") })
}
