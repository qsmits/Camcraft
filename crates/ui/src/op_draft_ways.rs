//! The ways off an operation page (`op_draft`): Close, and Copy, which takes
//! what the page shows.
//! Provenance: our own page law; no vendor material.

use camcraft_app::model;

use crate::state::{CommandKind, OperationClipboard, State, UiTarget};

impl State {
    /// Dismiss the current properties page without changing the document.
    /// Clear selection so pane_target cannot reopen a selected operation.
    pub(crate) fn close_property_editor(&mut self) {
        self.ui_target = UiTarget::None;
        // The edits of an operation page are applied, not dropped. A selected
        // operation would still be the page here: the draft knows its own.
        if self.has_page_edits() {
            self.op_page.left.push(self.op_ui.clone());
        }
        self.new_tool_form = false;
        self.pending.push_back(CommandKind::Select(None));
        self.op_ui.name.clear();
        self.op_ui.base = None;
        self.op_synced = (String::new(), self.doc_version);
        self.boundary_pick = None;
        self.boundary_view.shown = false;
        crate::start_exit_pick::disarm(self);
        crate::hole_pick::disarm(self);
        self.op_ui.picks = Default::default();
        self.rename_draft = None;
        self.close_model_group_editors();
    }

    pub(crate) fn close_operation_editor(&mut self, name: &str) {
        self.close_property_editor();
        *self.status = format!("closed operation {name}");
    }

    pub(crate) fn copy_operation(&mut self, name: &str) {
        // The copy is what the page shows.
        if self.op_ui.name == name && !self.flush_open_page("not copied") {
            return;
        }
        let Some(entity) = model::find_by_name(&self.world, name) else {
            *self.status = format!("copy failed: operation '{name}' was not found");
            return;
        };
        let Some(operation) = model::operation_of(&self.world, &entity) else {
            *self.status = format!("copy failed: '{name}' is not an operation");
            return;
        };
        let label = model::operation_label(&self.world, name, &entity);
        self.operation_clipboard = Some(OperationClipboard {
            label: label.clone(), operation,
            needs_review: model::operation_meta_of(&self.world, &entity).needs_review,
        });
        *self.status = format!("copied operation {label}");
    }
}
