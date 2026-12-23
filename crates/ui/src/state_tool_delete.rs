//! One guard for document tool removal, from CamCraft's operation and station ownership rules.

use camcraft_app::{commands::DeleteTool, model};

use crate::state::{ErrorScope, State};

impl State {
    /// Check at the question and again at execution, including a tool
    /// already chosen in the operation page's unapplied draft.
    pub(crate) fn tool_delete_refusal(&self, name: &str) -> Option<String> {
        let users = camcraft_app::operation_tool_usage::users(&self.world, name);
        let draft = self.op_ui.tool == name
            && !users.contains(&self.op_ui.name)
            && model::find_by_name(&self.world, &self.op_ui.name).is_some_and(|e| model::is_operation(&self.world, &e));
        if users.is_empty() && !draft {
            return None;
        }
        let mut used = users.to_vec();
        if draft {
            used.push(self.op_ui.name.clone());
        }
        Some(format!("Cannot remove {name}. Used by {}", used.join(", ")))
    }

    pub(crate) fn run_delete_component(&mut self, id: &str) {
        let name = camcraft_app::tool_assembly::component(&self.world, id)
            .map(|row| row.component.name().to_owned())
            .unwrap_or_else(|| id.to_owned());
        match camcraft_app::commands::DeleteDocumentComponent::new(&self.world, id) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("Deleted tool component {name}");
                self.note_deletion();
            }
            Err(err) => self.refuse(ErrorScope::Tool, err.to_string()),
        }
    }

    pub(crate) fn run_delete_tool(&mut self, name: &str) {
        if let Some(why) = self.tool_delete_refusal(name) {
            self.refuse(ErrorScope::Tool, why);
            return;
        }
        match DeleteTool::new(&self.world, name) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                self.drop_gone_picks();
                *self.status = format!("deleted tool {name}");
                self.note_deletion();
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("tool not deleted: {err}")),
        }
    }
}
