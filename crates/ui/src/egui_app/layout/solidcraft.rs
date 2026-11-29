//! The form seam's SolidCraft adapter (#655, decision
//! 655-solidcraft-full-look): the seam's checkbox, buttons, number fields
//! and dropdowns draw with SolidCraft's kit components. The theme is
//! installed once for the whole shell (`theme::apply_to` publishes it to the
//! kit), so the controls draw with the kit's own tokens as they are. Names
//! stay CamCraft's: a kit control outside a kit row reports an empty label,
//! which is cleared here so the row's `labelled_by` name holds.

use egui::{Response, Ui, Vec2, WidgetText};
use solidcraft_ui_kit::Button;

use super::form::check_row_with;

pub(crate) fn solidcraft_check_row(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    check_row_with(ui, label, value, |ui, value| solidcraft_ui_kit::checkbox(ui, "", value))
}

/// A checkbox with its own caption.
pub(crate) fn kit_checkbox(ui: &mut Ui, value: &mut bool, label: impl Into<WidgetText>) -> Response {
    let label: WidgetText = label.into();
    solidcraft_ui_kit::checkbox(ui, label.text(), value)
}

/// A button: normal or small, greyed out while `enabled` is false.
pub(crate) fn kit_button(ui: &mut Ui, enabled: bool, small: bool, label: impl Into<WidgetText>) -> Response {
    let kind = if small { Button::Small } else { Button::Normal };
    ui.add_enabled_ui(enabled, |ui| solidcraft_ui_kit::button(ui, label, kind)).inner
}

/// The kit's number field at `width`, keeping a value outside any range
/// (no clamp): the edit, drag and focus-loss behaviour are the kit's.
pub(crate) fn kit_number(ui: &mut Ui, value: &mut f64, speed: f64, suffix: &str, width: f32) -> Response {
    let h = ui.spacing().interact_size.y;
    let layout = egui::Layout::centered_and_justified(ui.layout().main_dir())
        .with_main_align(egui::Align::Min)
        .with_cross_align(egui::Align::Min);
    let r = ui
        .allocate_ui_with_layout(Vec2::new(width, h), layout, |ui| {
            solidcraft_ui_kit::number_field_preserving(ui, value, f64::MIN..=f64::MAX, speed, suffix)
        })
        .inner;
    clear_empty_name(&r);
    r
}

/// The kit's dropdown at `width` over `names`.
pub(crate) fn kit_dropdown(ui: &mut Ui, id: &str, selected: &mut usize, names: &[&str], width: f32) -> Response {
    let h = ui.spacing().interact_size.y;
    let r = ui
        .allocate_ui(Vec2::new(width, h), |ui| solidcraft_ui_kit::dropdown(ui, id, selected, names))
        .inner;
    clear_empty_name(&r);
    r
}

/// Paint the kit's input bevel on a native field (inch lens fields keep
/// egui's `DragValue` with their own formatter).
pub(crate) fn kit_bevel(ui: &Ui, r: &Response) {
    solidcraft_theme::Tokens::get().input_bevel(ui, r);
}

fn clear_empty_name(r: &Response) {
    r.ctx.accesskit_node_builder(r.id, |b| {
        if b.label().is_some_and(str::is_empty) {
            b.clear_label();
        }
    });
}

#[cfg(test)]
mod tests {
    use egui::{Key, Role};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::solidcraft_check_row;

    #[derive(Default)]
    struct Row {
        enabled: bool,
        value: bool,
        changes: usize,
    }

    #[test]
    fn solidcraft_checkbox_reports_changes_only_for_enabled_activations() {
        let mut h = Harness::builder().build_ui_state(
            |ui, row: &mut Row| {
                let response = ui
                    .add_enabled_ui(row.enabled, |ui| {
                        solidcraft_check_row(ui, "Climb milling", &mut row.value)
                    })
                    .inner;
                row.changes += usize::from(response.changed());
            },
            Row {
                enabled: true,
                ..Row::default()
            },
        );
        h.run();
        assert_eq!(h.state().changes, 0);

        h.get_by_role_and_label(Role::Label, "Climb milling")
            .click();
        h.run();
        assert!(h.state().value);
        assert_eq!(h.state().changes, 1);

        h.get_by_role_and_label(Role::CheckBox, "Climb milling")
            .click();
        h.run();
        assert!(!h.state().value);
        assert_eq!(h.state().changes, 2);

        h.get_by_role_and_label(Role::CheckBox, "Climb milling")
            .focus();
        h.run();
        h.key_press(Key::Space);
        h.run();
        assert!(h.state().value);
        assert_eq!(h.state().changes, 3);

        h.state_mut().enabled = false;
        h.run();
        let checkbox = h.get_by_role_and_label(Role::CheckBox, "Climb milling");
        assert!(checkbox.accesskit_node().is_disabled());
        checkbox.click();
        h.run();
        h.get_by_role_and_label(Role::Label, "Climb milling")
            .click();
        h.run();
        h.key_press(Key::Space);
        h.run();
        assert!(h.state().value);
        assert_eq!(h.state().changes, 3);
    }
}
