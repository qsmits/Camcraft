//! Local one-checkbox adapter over SolidCraft's public checkbox. Since the
//! SolidCraft skin (#655, decision 655-solidcraft-full-look) the theme is
//! installed once for the whole shell (`theme::apply_to` publishes it to
//! the kit), so the control draws with the kit's own tokens as they are.

use egui::{Response, Ui};

use super::form::check_row_with;

pub(crate) fn solidcraft_check_row(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    check_row_with(ui, label, value, |ui, value| solidcraft_ui_kit::checkbox(ui, "", value))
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
