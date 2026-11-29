//! Local one-checkbox adapter over SolidCraft's public checkbox and scoped theme APIs.

use egui::{Response, Ui};
use solidcraft_theme::{Tokens, scoped_panel_tokens};

use super::form::check_row_with;
use crate::egui_app::{contrast, theme};

pub(crate) fn solidcraft_check_row(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    check_row_with(ui, label, value, |ui, value| {
        let cam = theme::current();
        let mut tokens = if contrast::light_ground(cam.ink) {
            Tokens::light()
        } else {
            Tokens::dark()
        };
        tokens.control_fill = cam.field_bg;
        tokens.control_border = ui.visuals().widgets.inactive.bg_stroke.color;
        tokens.borders.control = Some(ui.visuals().widgets.inactive.bg_stroke);
        tokens.borders.bevel = None;
        tokens.hover = cam.field_hover;
        tokens.form_primary = cam.accent_hover;
        tokens.form_primary_fill = cam.accent;
        tokens.on_accent = contrast::on_fill(cam.accent);
        tokens.form_ink = cam.text;
        tokens.font_label = cam.font_label;
        tokens.space_14 = ui.spacing().icon_width;
        tokens.radius_sm = cam.radius_widget.min((0.3 * tokens.space_14).round() as u8);

        let _palette = scoped_panel_tokens(tokens);
        solidcraft_ui_kit::checkbox(ui, "", value)
    })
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
