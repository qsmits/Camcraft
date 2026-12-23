//! Flow v2 slice 38 (#7636): the tool library opened for an operation. The
//! window's primary is "Use for <operation>": it adds the picked tool when the
//! document lacks it, and puts it on the operation. For an open operation page
//! the tool goes into the page's draft (flow v2 10.1); for an operation button
//! that found no tool that fits, the tool and the new operation are one undo
//! step. A refusal keeps the window open and leaves nothing behind.
//! Provenance: our own view state over our own commands; no HSMWorks material
//! involved.

use camcraft_app::operation::KindInfo;
use camcraft_app::commands::{DuplicateTool, EditOperationPage, PageEdit};
use camcraft_app::{model, operation};

use super::{CommandKind, ComponentAction, ErrorScope, State, ToolSource};

/// What the tool library was opened for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolUse {
    /// The operation of the open page, by name.
    Operation(String),
    /// A new operation of this kind (its place in `KindInfo::ALL`).
    New(usize),
}

impl State {
    /// Open the tool library on its Library page for `to`, with the check
    /// "Fits" on and the cursor in the search field.
    pub(crate) fn choose_tool_for(&mut self, to: ToolUse) {
        self.close_tool_library();
        self.open_tool_library();
        self.close_tool_in_library();
        self.tool_search.clear();
        if let Some(v) = self.tool_library.as_mut() {
            v.source = ToolSource::Catalog;
            v.shelf.fits = true;
            v.shelf.library.browse.focus = true;
            v.target = Some(to);
        }
    }

    /// The kind of the operation that the tool library is open for, and its
    /// name on the screen.
    pub(crate) fn tool_use(&self) -> Option<(&'static KindInfo, String)> {
        match self.tool_library.as_ref()?.target.as_ref()? {
            ToolUse::New(kind) => KindInfo::ALL.get(*kind).map(|k| (k, format!("a new {}", k.label))),
            ToolUse::Operation(name) => {
                let e = model::find_by_name(&self.world, name)?;
                let op = model::operation_of(&self.world, &e)?;
                Some((op.params.kind().info(), model::operation_label(&self.world, name, &e)))
            }
        }
    }

    /// How deep the operation that the library is open for cuts, mm. `None`
    /// when a height has no answer yet.
    pub(crate) fn tool_use_depth(&self) -> Option<f64> {
        let ToolUse::Operation(name) = self.tool_library.as_ref()?.target.as_ref()? else { return None };
        let op = model::find_by_name(&self.world, name).and_then(|e| model::operation_of(&self.world, &e))?;
        let op = self.drafted_operation(name, op);
        let h = operation::resolve_params(&self.world, op.setup.as_deref(), Some(&op.src), &op.params).ok()?;
        let depth = h.top.or(h.face_top)? - h.bottom?;
        (depth.is_finite() && depth > 0.0).then_some(depth)
    }

    /// The command handler of [`CommandKind::UseTool`].
    pub(crate) fn run_use_tool(&mut self, to: &ToolUse, tool: &str, add: Option<CommandKind>) {
        let done = match to {
            ToolUse::Operation(name) => self.use_tool_on_page(name, tool, add),
            ToolUse::New(kind) => self.use_tool_for_new(*kind, tool, add),
        };
        if done {
            self.close_tool_library();
        }
    }

    fn use_tool_on_page(&mut self, name: &str, tool: &str, add: Option<CommandKind>) -> bool {
        if self.op_ui.name != name {
            self.refuse(ErrorScope::Tool, format!("the page of {name} is not open: open the operation, then choose its tool"));
            return false;
        }
        if !self.land_tool(tool, add) {
            return false;
        }
        self.put_tool_in_draft(tool);
        true
    }

    /// The tool and the operation, as one undo step or not at all.
    fn use_tool_for_new(&mut self, kind: usize, tool: &str, add: Option<CommandKind>) -> bool {
        let label = KindInfo::ALL.get(kind).map_or("Operation", |k| k.label);
        let target = self.ui_target.clone();
        self.history.begin_group(format!("add {label} with {tool}"));
        let mut done = self.land_tool(tool, add);
        if done {
            let from = self.pending.len();
            crate::actions::add_operation_with(self, kind, tool);
            let queued: Vec<CommandKind> = self.pending.drain(from..).collect();
            done = !queued.is_empty();
            for command in queued {
                self.run_action(command);
                if self.feedback.is_some() {
                    done = false;
                    break;
                }
            }
        }
        if done {
            self.history.commit_group();
        } else {
            self.history.rollback_group(&self.world);
            self.doc_version += 1;
            self.ui_target = target;
            // The window is where the user is: the reason of the operation is
            // said there, not on the page that did not open.
            if let Some((_, why)) = self.feedback.take() {
                self.refuse(ErrorScope::Tool, why);
            }
        }
        done
    }

    /// The command handler of [`CommandKind::CopyToolFor`] (flow v2 slice 39,
    /// design 2.5): a copy of `tool` on a free name and number takes the edits
    /// of `steps`, and the operation `op` takes the copy with its own numbers
    /// as they are. The other operations keep the tool. One undo step or none.
    pub(crate) fn run_copy_tool_for(&mut self, tool: &str, op: &str, steps: Vec<CommandKind>) {
        let before = self.doc_version;
        self.history.begin_group(format!("a copy of {tool} for {op}"));
        match self.copy_tool_for(tool, op, steps) {
            Some(copy) => {
                self.history.commit_group();
                *self.status = format!("{op} uses {copy}, a copy of {tool}");
                // The user can be on the way out (`leave`): opening keeps that.
                let leave = self.tool_library.as_mut().and_then(|v| v.leave.take());
                self.open_tool_in_library(&copy);
                if let Some(v) = self.tool_library.as_mut() {
                    v.leave = leave;
                }
            }
            None => {
                self.history.rollback_group(&self.world);
                self.doc_version += 1;
                // The editor stays on the shared tool, with the edits.
                self.keep_library_drafts(tool, before);
            }
        }
    }

    fn copy_tool_for(&mut self, tool: &str, op: &str, steps: Vec<CommandKind>) -> Option<String> {
        let refuse = |s: &mut Self, err: String| {
            s.refuse(ErrorScope::Tool, format!("no copy for {op}: {err}"));
            None
        };
        let made = match DuplicateTool::new(&self.world, tool) {
            Ok(c) => c,
            Err(err) => return refuse(self, err.to_string()),
        };
        let mut copy = made.name().to_owned();
        self.execute_edit(made);
        for step in steps {
            let step = for_copy(step, &copy);
            let renamed = if let CommandKind::RenameTool { to, .. } = &step { Some(to.clone()) } else { None };
            self.run_action(step);
            if self.feedback.is_some() {
                return None;
            }
            copy = renamed.unwrap_or(copy);
        }
        let Some(now) = model::find_by_name(&self.world, op).and_then(|e| model::operation_of(&self.world, &e)) else {
            return refuse(self, "the operation is gone".to_owned());
        };
        let edit = PageEdit { tool: Some(copy.clone()), params: Some(now.params), spindle_rpm: Some(now.spindle_rpm), ..PageEdit::default() };
        match EditOperationPage::new(&self.world, op, &edit) {
            Ok(c) => self.execute_edit(c),
            Err(err) => return refuse(self, err.to_string()),
        }
        Some(copy)
    }

    /// Whether the document has `tool`, after `add` ran.
    fn land_tool(&mut self, tool: &str, add: Option<CommandKind>) -> bool {
        if let Some(add) = add {
            self.run_action(add);
        }
        self.feedback.is_none() && model::find_by_name(&self.world, tool).is_some_and(|e| model::is_tool(&self.world, &e))
    }
}

/// An edit of the shared tool, on its copy instead.
fn for_copy(step: CommandKind, copy: &str) -> CommandKind {
    let name = copy.to_owned();
    match step {
        CommandKind::ChangeTool { tool, .. } => CommandKind::ChangeTool { name, tool },
        CommandKind::ReshapeTool { tool, points, .. } => CommandKind::ReshapeTool { name, tool, points },
        CommandKind::SetToolNumber { number, .. } => CommandKind::SetToolNumber { name, number },
        CommandKind::SetToolNumbers { own, on, .. } => CommandKind::SetToolNumbers { name, own, on },
        CommandKind::SetToolHolder { entry, gauge, projection, .. } => CommandKind::SetToolHolder { name, entry, gauge, projection },
        CommandKind::SetToolProfile { points, .. } => CommandKind::SetToolProfile { name, points },
        CommandKind::SetToolBody { body, .. } => CommandKind::SetToolBody { name, body },
        CommandKind::SetLatheToolBody { body, .. } => CommandKind::SetLatheToolBody { name, body },
        CommandKind::Component(ComponentAction::SetStack { links, .. }) => CommandKind::Component(ComponentAction::SetStack { tool: name, links }),
        CommandKind::RenameTool { to, .. } => CommandKind::RenameTool { from: name, to },
        other => other,
    }
}
