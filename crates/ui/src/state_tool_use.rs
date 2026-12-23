//! Flow v2 slice 38 (#7636): the tool library opened for an operation. The
//! window's primary is "Use for <operation>": it adds the picked tool when the
//! document lacks it, and puts it on the operation. For an open operation page
//! the tool goes into the page's draft (flow v2 10.1); for an operation button
//! that found no tool that fits, the tool and the new operation are one undo
//! step. A refusal keeps the window open and leaves nothing behind.
//! Provenance: our own view state over our own commands; no HSMWorks material
//! involved.

use camcraft_app::operation::KindInfo;
use camcraft_app::commands::{DuplicateTool, EditOperationLinks};
use camcraft_app::{model, operation};

use super::{CommandKind, ComponentAction, ErrorScope, State, ToolSource, UiTarget};

/// "A copy for one": the edits of `tool` go to a copy that `op` takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCopy {
    pub tool: String,
    pub op: String,
}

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

    /// A separate copy carries the exact personal library entry, including
    /// any fitted holder, drawn cutter and component stack.
    pub(super) fn add_library_copy(&mut self, copy: camcraft_app::tool_library::LibraryTool) {
        use camcraft_app::commands::{ImportMode, ImportTools};
        if !model::name_is_free(&self.world, &copy.name) {
            self.refuse(ErrorScope::Tool, format!("{} is already in the document. Choose the tool again.", copy.name));
            return;
        }
        match ImportTools::with_number_options(&self.world, vec![copy], ImportMode::Add, true, false, true) {
            Ok(command) => {
                let summary = command.report().summary();
                self.execute_edit(command);
                *self.status = summary;
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("Tool not added: {err}")),
        }
    }

    /// The command handler of [`CommandKind::UseTool`].
    pub(crate) fn run_use_tool(&mut self, at: u64, to: &ToolUse, tool: &str, add: Option<CommandKind>) {
        if at != self.doc_version {
            self.refuse(ErrorScope::Tool, "The document changed. Choose the tool again.".to_owned());
            return;
        }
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
    /// of `steps`, and the operation `op` takes the copy by the law of a tool
    /// change (`camcraft_app::tool_change`). The other operations keep the tool. One undo step or none.
    pub(crate) fn run_copy_tool_for(&mut self, tool: &str, op: &str, steps: Vec<CommandKind>) {
        let before = self.doc_version;
        let shape = self.tool_shape_editor.as_deref() == Some(tool);
        self.history.begin_group(format!("a copy of {tool} for {op}"));
        match self.copy_tool_for(tool, op, steps) {
            Some(copy) => {
                self.history.commit_group();
                let kept = self.op_page.material_words.first().map_or_else(String::new, |m| format!(" - {}", m.words()));
                *self.status = format!("{op} uses {copy}, a copy of {tool}{kept}");
                self.tool_copy = None;
                // The user can be on the way out (`leave`): opening keeps that.
                // A window that is closed stays closed.
                if let Some(v) = self.tool_library.as_mut() {
                    let leave = v.leave.take();
                    self.open_tool_in_library(&copy);
                    if let Some(v) = self.tool_library.as_mut() {
                        v.leave = leave;
                    }
                }
                // The shape window goes on with the copy, not the shared tool.
                if shape {
                    if matches!(&self.ui_target, UiTarget::Tool(n) if n == tool) {
                        crate::actions::target(self, UiTarget::Tool(copy.clone()));
                    }
                    let (column, cutter) = (self.tool_profile_ui.column, self.tool_cutter_ui.shown);
                    crate::actions::open_tool_shape_editor(self, &copy);
                    (self.tool_profile_ui.column, self.tool_cutter_ui.shown) = (column, cutter);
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
            let Some(step) = for_copy(step, &copy) else {
                return refuse(self, "this edit cannot go to a copy: choose all operations, or apply the copy first".to_owned());
            };
            let Some(step) = self.without_no_change(step, &copy) else { continue };
            let renamed = if let CommandKind::RenameTool { to, .. } = &step { Some(to.clone()) } else { None };
            self.run_action(step);
            if self.feedback.is_some() {
                return None;
            }
            copy = renamed.unwrap_or(copy);
        }
        // The link alone: the law of a tool change calculates the numbers.
        match EditOperationLinks::new(&self.world, op, Some(&copy), None) {
            Ok(c) => {
                let kept = c.kept().map(|words| (op.to_owned(), words.to_owned()));
                self.execute_edit(c);
                self.keep_words(kept.into_iter().collect());
            }
            Err(err) => return refuse(self, err.to_string()),
        }
        Some(copy)
    }

    /// `step` without the numbers that the copy has already: a copy starts on
    /// a free number and with none on a machine, so a number that was cleared
    /// for it, or that it got anyway, is done. `None`: nothing is left.
    fn without_no_change(&self, step: CommandKind, copy: &str) -> Option<CommandKind> {
        let e = model::find_by_name(&self.world, copy)?;
        let has = model::tool_number_of(&self.world, &e);
        match step {
            CommandKind::SetToolNumber { number, .. } if number == has => None,
            CommandKind::SetToolNumbers { name, own, mut on } => {
                let stated = camcraft_app::tool_numbers_on::stated(&self.world, &e);
                on.retain(|(path, n)| stated.iter().find(|(p, _)| p == path).map(|(_, n)| *n) != *n);
                let own = own.filter(|n| Some(*n) != has);
                (own.is_some() || !on.is_empty()).then_some(CommandKind::SetToolNumbers { name, own, on })
            }
            step => Some(step),
        }
    }

    /// The editor of `tool` states its choice. The shape window can still be
    /// open on another tool: the choice for that one stays with it.
    pub(crate) fn set_copy_choice(&mut self, tool: &str, op: Option<&str>) {
        let others = self.tool_copy.as_ref().is_some_and(|c| c.tool != tool && self.tool_shape_editor.as_ref() == Some(&c.tool));
        if op.is_some() || !others {
            self.tool_copy = op.map(|op| ToolCopy { tool: tool.to_owned(), op: op.to_owned() });
        }
    }

    /// The shape window opens on `tool`: a choice comes along only from the
    /// editor of that tool, never from a window of before.
    pub(crate) fn keep_copy_choice_of(&mut self, tool: &str) {
        if self.tool_library.as_ref().and_then(|v| v.open_tool()) != Some(tool) {
            self.tool_copy = None;
        }
    }

    /// The operation whose copy takes the edits of `tool` now, as the user
    /// chose it in the editor ("A copy for one"). A choice that no longer fits
    /// the document is none.
    pub(crate) fn copy_target(&self, tool: &str) -> Option<String> {
        let c = self.tool_copy.as_ref().filter(|c| c.tool == tool)?;
        let users = crate::egui_app::tool_library_dialog::tool_card::users(self, tool);
        (users.len() > 1 && users.contains(&c.op)).then(|| c.op.clone())
    }

    /// Send the edits of `tool` that a page queued since `from` to the copy,
    /// when one is chosen: as one command, with the drafts that wait in the
    /// editor of the library. This is the one gate of the editor and of the
    /// shape window, so a button that queues a command needs no rule of its own.
    pub(crate) fn redirect_to_copy(&mut self, tool: &str, from: usize) {
        let Some(op) = self.copy_target(tool) else { return };
        let queued: Vec<CommandKind> = self.pending.drain(from.min(self.pending.len())..).collect();
        let (steps, rest): (Vec<_>, Vec<_>) = queued.into_iter().partition(|c| edits_tool(c, tool));
        self.pending.extend(rest);
        if steps.is_empty() {
            return;
        }
        if self.tool_library.as_ref().and_then(|v| v.open_tool()) == Some(tool) {
            crate::egui_app::tool_library_dialog::leave::apply_with(self, steps);
        } else {
            self.pending.push_back(CommandKind::CopyToolFor { tool: tool.to_owned(), op, steps });
        }
    }

    /// What an edit of the shared `tool` itself does, in words; `None` when at
    /// most one operation uses it.
    pub(crate) fn changes_operations(&self, tool: &str) -> Option<String> {
        let n = crate::egui_app::tool_library_dialog::tool_card::users(self, tool).len();
        (n > 1).then(|| format!("changes {n} operations"))
    }

    /// Where an edit in the shape window goes, in words: to every operation of
    /// a shared tool, or to the copy that is chosen.
    pub(crate) fn edit_goes_to(&self, tool: &str) -> Option<String> {
        self.copy_target(tool).map(|op| format!("goes to a copy for {op}")).or_else(|| self.changes_operations(tool))
    }

    /// Whether the document has `tool`, after `add` ran.
    fn land_tool(&mut self, tool: &str, add: Option<CommandKind>) -> bool {
        if let Some(add) = add {
            self.run_action(add);
        }
        self.feedback.is_none() && model::find_by_name(&self.world, tool).is_some_and(|e| model::is_tool(&self.world, &e))
    }
}

/// Whether `step` is an edit of the tool `name`: what "This edit goes to" is
/// about.
#[must_use]
pub(crate) fn edits_tool(step: &CommandKind, tool: &str) -> bool {
    match step {
        CommandKind::ChangeTool { name, .. }
        | CommandKind::ReshapeTool { name, .. }
        | CommandKind::SetToolNumber { name, .. }
        | CommandKind::SetToolNumbers { name, .. }
        | CommandKind::SetToolHolder { name, .. }
        | CommandKind::SetToolProfile { name, .. }
        | CommandKind::SetToolCutter { name, .. }
        | CommandKind::SetToolBody { name, .. }
        | CommandKind::SetLatheToolBody { name, .. }
        | CommandKind::AttachToolBodyPiece { name, .. }
        | CommandKind::RemoveToolBodyPiece { name, .. }
        | CommandKind::RenameTool { from: name, .. }
        | CommandKind::Component(ComponentAction::SetStack { tool: name, .. }) => name == tool,
        _ => false,
    }
}

/// An edit of the shared tool, on its copy instead. `None`: it is no edit of a
/// tool, so it would write past the copy.
fn for_copy(step: CommandKind, copy: &str) -> Option<CommandKind> {
    let name = copy.to_owned();
    Some(match step {
        CommandKind::ChangeTool { tool, .. } => CommandKind::ChangeTool { name, tool },
        CommandKind::ReshapeTool { tool, points, .. } => CommandKind::ReshapeTool { name, tool, points },
        CommandKind::SetToolNumber { number, .. } => CommandKind::SetToolNumber { name, number },
        CommandKind::SetToolNumbers { own, on, .. } => CommandKind::SetToolNumbers { name, own, on },
        CommandKind::SetToolHolder { entry, gauge, projection, .. } => CommandKind::SetToolHolder { name, entry, gauge, projection },
        CommandKind::SetToolProfile { points, .. } => CommandKind::SetToolProfile { name, points },
        CommandKind::SetToolBody { body, .. } => CommandKind::SetToolBody { name, body },
        CommandKind::SetLatheToolBody { body, .. } => CommandKind::SetLatheToolBody { name, body },
        CommandKind::Component(ComponentAction::SetStack { links, .. }) => CommandKind::Component(ComponentAction::SetStack { tool: name, links }),
        CommandKind::SetToolCutter { points, .. } => CommandKind::SetToolCutter { name, points },
        CommandKind::AttachToolBodyPiece { path, place, .. } => CommandKind::AttachToolBodyPiece { name, path, place },
        CommandKind::RemoveToolBodyPiece { index, .. } => CommandKind::RemoveToolBodyPiece { name, index },
        CommandKind::RenameTool { to, .. } => CommandKind::RenameTool { from: name, to },
        _ => return None,
    })
}
