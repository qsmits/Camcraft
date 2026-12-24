//! Undo and redo dispatch for `State` (split from `crates/ui/src/state.rs`).

use camcraft_app::model;

use crate::state::State;

impl State {
    pub(crate) fn apply_undo(&mut self) {
        if self.undo_discard() || self.undo_selection_click() {
            return;
        }
        self.undo_history_entry();
    }

    /// The toast checks the exact history revision first. It must not
    /// consume the transient selection or discarded-draft Undo.
    pub(crate) fn undo_history_entry(&mut self) {
        let id = self.history.top_id();
        if !self.can_restore_deleted_draft(id) { return; }
        let had_op = self.click_op_exists(); // #6929
        *self.status = match self.history.try_undo(&self.world) {
            Ok(true) => {
                self.doc_version += 1;
                self.drop_gone_picks();
                self.drop_click_of_removed_op(had_op);
                self.clear_pick_highlight();
                self.select_open_operation();
                if self.restore_deleted_draft(id) {
                    String::from("undo: operation and unapplied edits restored")
                } else {
                    String::from("undo")
                }
            }
            Ok(false) => String::from("nothing to undo"),
            Err(why) => why.into(),
        };
    }

    pub(crate) fn apply_redo(&mut self) {
        let pending = self.pending_delete_draft();
        *self.status = if self.history.redo(&self.world) {
            self.keep_deleted_draft(pending);
            self.doc_version += 1;
            self.drop_gone_picks();
            self.clear_pick_highlight();
            self.select_open_operation();
            String::from("redo")
        } else {
            String::from("nothing to redo")
        };
    }

    /// An undo that takes an operation away takes its selection too. When a
    /// redo brings it back while its page is still open, it is the selected
    /// one again: the view draws the path of the selected operation.
    fn select_open_operation(&mut self) {
        let crate::state::UiTarget::Operation(name) = &self.ui_target else { return };
        let name = name.clone();
        if !self.has_selection() && model::find_by_name(&self.world, &name).is_some() {
            self.select(Some(&name));
        }
    }
}
