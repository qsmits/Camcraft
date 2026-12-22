//! The status strip at the bottom of the shell, split from panes.rs
//! (#4393, the 400-line law); our own design notes.

use egui::{Rect, RichText, Sense, Ui};

use crate::state::State;

use crate::egui_app::icons::IconSet;
use crate::egui_app::theme::Tokens;

/// The status strip (bottom panel). Flow slice 22 (flow v1 2.1, 2.10, D8):
/// at the left the last command, one line, and while work runs its meter
/// with Cancel; at the right the chips and the doors. #5955: refusals and
/// warnings also stay as a kit toast over the view; a failure's whole text
/// is in the Issues card. "Regenerate all stale" is in the ribbon's
/// Toolpath group, not here.
pub fn status(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>) {
    let rect = Rect::from_min_size(ui.cursor().min, ui.available_size());
    // #5233: the strip sits on the panel ground (revD), with a hairline at
    // its top edge, not on the lighter header ground of the ribbon.
    ui.painter().rect_filled(rect, 0.0, pal.ink);
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, egui::Stroke::new(1.0, pal.border));
    let left = Rect::from_min_max(rect.min, egui::pos2(rect.left() + (rect.width() * LEFT_SHARE).min(LEFT_MAX), rect.bottom()));
    let busy = state.gen_progress().is_some() || state.import_progress().is_some();
    if busy {
        crate::egui_app::view_notices::progress_card::meter(ui, left.shrink2(egui::vec2(6.0, 0.0)), state);
    } else {
        last_command(ui, state, pal, left);
    }
    let right = Rect::from_min_max(egui::pos2(left.right(), rect.top()), rect.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        // #157: the Debug info door, rightmost - the glyph when the
        // icon set is up, its name when it is not (headless frames
        // and a failed decode degrade to text, never to nothing).
        if crate::egui_app::debug_info::button(ui, icons).clicked() {
            // #2262: a dock tab like the other panels; the shell lands it.
            state.layout_request = Some(crate::state::LayoutRequest::ToggleDebugInfo);
        }
        // #1696: the Report door, next to it - opens the window that
        // fills GitHub's new-issue form in (the forms' promised
        // in-app "Report an Issue").
        if crate::egui_app::report::button(ui, icons).clicked() {
            state.report_open = !state.report_open;
        }
        // #5233: units, work offset and post, left of the doors.
        super::status_chips::show(ui, state, pal);
        // #183: the live MCP server says it is listening.
        if let Some(note) = crate::mcp_host::badge(state) {
            ui.label(RichText::new(note).color(pal.text_dim).small());
        }
    });
    ui.allocate_rect(rect, Sense::hover());
}

/// The share of the strip the last command and the meter take, and their most.
const LEFT_SHARE: f32 = 0.5;
const LEFT_MAX: f32 = 640.0;
/// The words before the last command.
pub(crate) const LAST: &str = "Last:";

/// The last command, one line, cut at the end of `rect`, its whole text on
/// hover; a refusal in the error ink.
fn last_command(ui: &mut Ui, state: &State, pal: &Tokens, rect: Rect) {
    if state.status.is_empty() {
        return;
    }
    let ink = if crate::egui_app::status_alert::is_alert(state) { ui.visuals().error_fg_color } else { pal.text_dim };
    let text = format!("{LAST} {}", state.status.lines().next().unwrap_or_default());
    let font = egui::FontId::proportional(pal.font_caption);
    let mut job = egui::text::LayoutJob::single_section(text, egui::TextFormat::simple(font, ink));
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.width() - 16.0).max(0.0));
    let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let at = egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(at, galley, ink);
    let hover = ui.interact(rect, ui.scope_id().with("status-last-command"), Sense::hover());
    hover.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Last command"));
    hover.on_hover_text(state.status.to_string());
}
