//! The ways off an operation page (`op_draft`): Close, and Copy, which takes
//! what the page shows; the line that says what was applied.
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
        let meta = model::operation_meta_of(&self.world, &entity);
        if meta.setup_work_offset_probe {
            *self.status = format!("copy refused: '{name}' is managed by Setup 'Probe work offset'");
            return;
        }
        // A file of before: what is the tool's is known here, not at the paste.
        let operation = camcraft_app::cutting_law::remembered(&self.world, &operation);
        let label = model::operation_label(&self.world, name, &entity);
        self.operation_clipboard = Some(OperationClipboard {
            places: camcraft_app::commands::turn_places::Places::copy(&self.world, &operation),
            label: label.clone(), operation,
            needs_review: meta.needs_review,
        });
        *self.status = format!("copied operation {label}");
    }

    /// At the end of a frame's commands: what was applied is said, also when a
    /// later command had a line of its own.
    pub(crate) fn say_applied_edits(&mut self) {
        if let Some(line) = self.op_page.dropped_places.take()
            && !self.status.contains(&line)
        {
            *self.status = format!("{line} - {}", self.status.as_str());
        }
        let Some(note) = self.op_page.note.take() else { return };
        if self.feedback.is_none() && !self.status.contains(&note) {
            *self.status = format!("{note} - {}", self.status.as_str());
        }
    }

    /// One edit of the document, from the page or the command queue: one
    /// undo step.
    pub(crate) fn execute_edit(&mut self, command: impl camcraft_app::commands::Command + 'static) {
        self.history.execute(&self.world, command);
        self.doc_version += 1;
    }
}
