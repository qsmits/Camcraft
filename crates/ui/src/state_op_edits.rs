//! Per-operation flag edits: the op menu's Suppress row (#110) and the
//! Feeds tab's spindle speed override (#5172), one undo unit each.
//! Provenance: our own UI adapter for CamCraft's EditOperationParams command.

use camcraft_app::commands::{ApplyCuttingData, EditOperationParams};
use camcraft_app::{model, open_feeds::OpenFeeds, operation::OpParams, units};

use super::{ErrorScope, State};

impl State {
    /// Suppress or unsuppress `name`: left out of the posted program,
    /// toolpath kept (#110).
    pub(super) fn suppress_operation(&mut self, name: String, suppressed: bool) {
        match EditOperationParams::with_suppressed(&self.world, &name, suppressed) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = if suppressed {
                    format!("{name} suppressed: left out of the posted program")
                } else {
                    format!("{name} back in the posted program")
                };
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("suppression not changed: {err}")),
        }
    }

    /// The suggestion for `name`: as the numbers of this operation alone, or in its tool too.
    pub(super) fn run_suggestion(&mut self, name: &str, in_tool: bool) {
        let command = if in_tool { ApplyCuttingData::new(&self.world, name) } else { ApplyCuttingData::own(&self.world, name) };
        match command {
            Ok(command) => {
                let s = command.suggestion();
                let pair = format!("S{:.0} F{}", s.rpm, units::feed(s.feed, self.units()));
                let op = model::find_by_name(&self.world, name).and_then(|e| model::operation_of(&self.world, &e));
                // An operation with a speed of its own writes nothing to the tool (#5172).
                let (tool, in_tool) = op.map_or_else(Default::default, |op| (op.tool, in_tool && op.spindle_rpm.is_none()));
                self.execute_edit(command);
                *self.status = if in_tool { format!("{pair} saved in {tool}") } else { format!("{name} runs the suggestion {pair}. {tool} keeps its values") };
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("suggestion not used: {err}")),
        }
    }

    /// The edit of one port of the operation graph: only the feeds `given` were given with it.
    pub(super) fn edit_operation_port(&mut self, name: &str, params: OpParams, given: OpenFeeds) {
        match EditOperationParams::new(&self.world, name, params) {
            Ok(command) => {
                self.execute_edit(command.giving(given));
                *self.status = format!("parameters updated for {name}");
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("parameters not updated: {err}")),
        }
    }

    /// Set or clear the spindle speed override of `name` (#5172); `None`
    /// posts the tool's speed again. `note` replaces the status line.
    pub(super) fn edit_operation_spindle_rpm(&mut self, name: String, spindle_rpm: Option<f64>, note: Option<String>) {
        match EditOperationParams::with_spindle_rpm(&self.world, &name, spindle_rpm) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = note.unwrap_or_else(|| match spindle_rpm {
                    Some(rpm) => format!("spindle speed for {name} set to {rpm:.0} rpm"),
                    None => format!("spindle speed override cleared for {name}"),
                });
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("spindle speed not changed: {err}")),
        }
    }
}
