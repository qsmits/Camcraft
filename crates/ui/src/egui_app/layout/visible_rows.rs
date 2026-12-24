//! Visible horizontal rows inside an existing page scroll. Provenance:
//! the page layout and egui's public show_rows / auto-id conventions.

use egui::Ui;

/// Tab finds the next widget in draw order. Shift-Tab hands focus to
/// the previous widget on the following pass, so register all the rows
/// on both passes. A screen reader needs the whole list at all times.
fn full_list(ui: &Ui) -> bool {
    if ui.memory(|m| m.options.screen_reader) {
        return true;
    }
    let id = ui.auto_id_with("list tab");
    let tab = ui.input(|input| input.key_pressed(egui::Key::Tab));
    ui.data_mut(|d| {
        if tab {
            d.insert_temp(id, true);
            true
        } else {
            d.remove_temp::<bool>(id).is_some()
        }
    })
}

/// Bring the newly focused action into the clipped range before the
/// next key press, even when scrolling normally uses an animation.
pub(crate) fn reveal(button: egui::Response) -> egui::Response {
    if button.gained_focus() {
        button.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
    }
    button
}

/// For a wrapped second line, measure the first row with each depth
/// label at the current width. Only identical labels can reuse the
/// measured height. Measurements live for this layout pass alone.
pub(crate) fn wrapped<K: Eq + std::hash::Hash>(
    ui: &mut Ui,
    labels: impl Iterator<Item = K>,
    mut row: impl FnMut(&mut Ui, usize),
) {
    let full = full_list(ui);
    let clip = ui.clip_rect();
    let gap = ui.spacing().item_spacing.y;
    let mut heights = std::collections::HashMap::<_, f32>::new();
    for (i, label) in labels.enumerate() {
        let start = ui.cursor().top();
        let key = (ui.available_width().to_bits(), label);
        if !full && let Some(&height) = heights.get(&key)
            && (start + 2.0 * height < clip.top() || start > clip.bottom() + height)
        {
            ui.allocate_space(egui::vec2(0.0, height));
            ui.skip_ahead_auto_ids(1); // the second horizontal
        } else {
            row(ui, i);
            heights.insert(key, (ui.cursor().top() - start - gap).max(0.0));
        }
    }
}

/// One horizontal per line. Keep the neighbours for keyboard focus at
/// the two edges. Reserve skipped space in the parent scroll, so the
/// footer and every following auto-id stay in place as the list moves.
pub(crate) fn draw(ui: &mut Ui, count: usize, lines: usize, mut row: impl FnMut(&mut Ui, usize)) {
    let gap = ui.spacing().item_spacing.y;
    let stride = ui.spacing().interact_size.y + gap;
    let start = ui.cursor().top();
    let clip = ui.clip_rect();
    let at = |y: f32| ((y - start) / (stride * lines as f32).max(1.0)).clamp(0.0, count as f32) as usize;
    let range = if count <= 4 || full_list(ui) {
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
