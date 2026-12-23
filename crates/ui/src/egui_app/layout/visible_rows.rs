//! Visible horizontal rows inside an existing page scroll. Provenance:
//! the page layout and egui's public show_rows / auto-id conventions.

use egui::Ui;

/// One horizontal per line. Keep the neighbours for keyboard focus at
/// the two edges. Reserve skipped space in the parent scroll, so the
/// footer and every following auto-id stay in place as the list moves.
pub(crate) fn draw(ui: &mut Ui, count: usize, lines: usize, mut row: impl FnMut(&mut Ui, usize)) {
    let gap = ui.spacing().item_spacing.y;
    let stride = ui.spacing().interact_size.y + gap;
    let start = ui.cursor().top();
    let clip = ui.clip_rect();
    let at = |y: f32| ((y - start) / (stride * lines as f32).max(1.0)).clamp(0.0, count as f32) as usize;
    let range = if count <= 4 {
        0..count
    } else {
        at(clip.top()).saturating_sub(1)..at(clip.bottom()).saturating_add(2).min(count)
    };
    let skip = |ui: &mut Ui, rows: usize| {
        let n = rows.saturating_mul(lines);
        if n > 0 {
            ui.allocate_space(egui::vec2(0.0, (n as f32 * stride - gap).max(0.0)));
            ui.skip_ahead_auto_ids(n - 1);
        }
    };
    skip(ui, range.start);
    let tail = count.saturating_sub(range.end);
    for i in range {
        row(ui, i);
    }
    skip(ui, tail);
}

#[cfg(test)]
#[path = "visible_rows_tests.rs"]
mod tests;
