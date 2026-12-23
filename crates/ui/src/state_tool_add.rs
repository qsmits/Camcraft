//! Adding a tool to the document (#4567, #6537): the status line of an
//! `AddTool` - its number, and each note of the command - and the catalog's
//! add, which holds the tool's speed to the machine's spindle limit.
//! Provenance: our own command dispatch; no HSMWorks material involved.

use camcraft_app::commands::{AddTool, CommandError, HolderPick};
use camcraft_app::tools::Tool;

use super::{ErrorScope, State};

impl State {
    /// #6537: a catalog tool added from the tool library: like `AddTool`,
    /// then its speed above the machine's spindle limit is held to it.
    pub(super) fn add_catalog_tool(&mut self, name: &str, tool: Tool) {
        let command = AddTool::with_holder(&self.world, name, tool, HolderPick::MachineDefault).map(|mut c| {
            c.clamp_to_spindle(&self.world);
            c
        });
        self.land_added_tool(name, command);
    }

    pub(super) fn land_added_tool(
        &mut self,
        name: &str,
        command: Result<AddTool, CommandError>,
    ) -> bool {
        match command {
            Ok(command) => {
                let number = command.number();
                let notes: Vec<String> = command
                    .note()
                    .into_iter()
                    .chain(command.clamp_note())
                    .chain(command.warning())
                    .collect();
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = if notes.is_empty() {
                    format!("tool {name} added (T{number})")
                } else {
                    format!("tool {name} added (T{number}) - {}", notes.join(" - "))
                };
                true
            }
            Err(err) => {
                self.refuse(ErrorScope::Tool, format!("tool not added: {err}"));
                false
            }
        }
    }
}
