//! Flow v2 slice 36 (design 2.4, V13): what happens to the draft when the
//! user leaves the tool editor - by Close editor, another row, another page
//! or the window's close. The edits that Apply lands are applied first, then
//! the editor closes; a refused edit keeps the editor open with its reason,
//! and nothing of it lands (#8275: a picked holder was lost here, because it
//! had an Apply of its own). "Revert" drops every draft. A new
//! tool is added only by "Add tool": leaving its typed draft another way is
//! stopped, and Cancel drops it.
//! Provenance: our own view state over our own commands; no HSMWorks material
//! involved.

use crate::state::{CommandKind, ComponentAction, ErrorScope, LibraryPage, State, ToolLeave};
use camcraft_app::tools::ToolKind;

/// #8275: external doors use the same leave check as a click in the list.
/// Opening the same tool reveals the existing draft without resetting it.
pub(crate) fn open_tool(state: &mut State, name: &str) {
    state.show_library_page(LibraryPage::Tools);
    if state.tool_library.as_ref().and_then(|v| v.open_tool()) != Some(name) {
        ask(state, ToolLeave::Tool(name.to_owned()));
    }
}

/// Leave the open editor for `to`, or stay and say why.
pub(super) fn ask(state: &mut State, to: ToolLeave) {
    if state.tool_library.as_ref().and_then(|v| v.open_tool()).is_none() {
        go(state, to);
        return;
    }
    if let Some(e) = state.tool_library.as_ref().and_then(|v| v.editor.as_ref())
        && let Some(start) = &e.fresh
    {
        if *start == format!("{:?}", e.draft) {
            go(state, to);
        } else {
            state.refuse(ErrorScope::Tool, "the new tool is not in the document yet: Add tool or Cancel first".to_owned());
        }
        return;
    }
    // A stick-out that only follows a new tool length is a proposal, not an
    // edit: Apply lands it, leaving does not.
    let proposal = holder_proposed(state) && state.unapplied_drafts() == ["the holder"];
    if state.unapplied_drafts().is_empty() || proposal {
        go(state, to);
        return;
    }
    if let Some(why) = tool_refusal(state) {
        state.refuse(ErrorScope::Tool, why);
        return;
    }
    clear_refusal(state);
    let at = state.doc_version;
    if let Some(v) = state.tool_library.as_mut() {
        v.leave = Some((to, at));
    }
    apply(state);
}

/// The commands of an [`ask`] ran: leave when they landed, stay when one was
/// refused. Called once a frame, before the window draws.
pub(super) fn settle(state: &mut State) {
    let Some(at) = state.tool_library.as_ref().and_then(|v| v.leave.as_ref()).map(|(_, at)| *at) else { return };
    let refused = state.error_for(ErrorScope::Tool).is_some();
    if !refused && state.doc_version == at {
        return;
    }
    let to = state.tool_library.as_mut().and_then(|v| v.leave.take());
    if !refused && let Some((to, _)) = to {
        go(state, to);
    }
}

fn go(state: &mut State, to: ToolLeave) {
    match to {
        ToolLeave::Editor => state.close_tool_in_library(),
        ToolLeave::Tool(name) => state.open_tool_in_library(&name),
        ToolLeave::Page(page) => {
            state.close_tool_in_library();
            state.show_library_page(page);
        }
        ToolLeave::Source(source) => {
            state.close_tool_in_library();
            state.show_library_page(LibraryPage::Tools);
            if let Some(v) = state.tool_library.as_mut() {
                v.convert = None;
                v.source = source;
            }
        }
        ToolLeave::Window => state.close_tool_library(),
    }
}

/// Drop each draft of the open tool; the editor stays on it.
pub(super) fn revert(state: &mut State) {
    clear_refusal(state);
    let Some(name) = state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned) else { return };
    if let Some(v) = state.tool_library.as_mut() {
        v.stack = None;
    }
    state.open_tool_in_library(&name);
}

fn clear_refusal(state: &mut State) {
    if state.error_for(ErrorScope::Tool).is_some() {
        state.feedback = None;
    }
}

/// The holder draft differs only because the tool got another length: its
/// stick-out follows, and the user has not changed it.
fn holder_proposed(state: &State) -> bool {
    state.holder_pick_changed() && state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).is_some_and(|e| e.holder.reseeded)
}

/// Queue every draft of the editor as one command, which is one undo step
/// (#8275): the numbers (`ChangeTool`, or `ReshapeTool` when a drawn cutter
/// rides them) and the tool number, then the holder, the body or the component
/// stack, then a typed name. Each is the command of its own; the holder is
/// judged against the new numbers. With "A copy for one" they edit the copy.
pub(super) fn apply(state: &mut State) {
    apply_with(state, Vec::new());
}

/// [`apply`] with edits of the open tool that a button queued: they land after
/// the numbers, and a draft of the same record is theirs.
pub(crate) fn apply_with(state: &mut State, extra: Vec<CommandKind>) {
    if let Some(why) = tool_refusal(state) {
        return state.refuse(ErrorScope::Tool, why);
    }
    let copy = state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).and_then(|e| e.copy_for.clone());
    let rename = state.library_rename();
    let (holder, pick) = (state.holder_draft_changed(), state.holder_pick_changed());
    let bodies = extra.iter().any(|c| matches!(c, CommandKind::SetToolBody { .. } | CommandKind::SetLatheToolBody { .. }));
    let stacks = extra.iter().any(|c| matches!(c, CommandKind::Component(ComponentAction::SetStack { .. })));
    let body = !bodies && state.body_draft_changed();
    let stack = (!stacks && state.stack_draft_changed()).then(|| state.tool_library.as_ref().and_then(|v| v.stack.clone())).flatten();
    let fields = state.library_fields_changed() || !(holder || body || stack.is_some() || rename.is_some() || !extra.is_empty());
    let from = state.pending.len();
    let name = state.with_library_draft(|state, _| {
        let name = state.tool_ui.name.clone();
        if fields {
            // Validate new numbers against the replacement, not the outgoing
            // jaws. The group rolls back the clear too if the new pick fails.
            if pick && camcraft_app::tool_body::drill_chuck::on_tool(&state.world, &name) {
                state.pending.push_back(CommandKind::SetToolBody { name: name.clone(), body: None });
            }
            let numbers = state.apply_tool_numbers(&name);
            state.pending.push_back(numbers);
            let number = super::super::tool_settings::number_if_changed(state, &name);
            state.pending.extend(number);
        }
        state.pending.extend(extra);
        if pick {
            state.queue_apply_tool_holder();
        } else if holder {
            state.queue_apply_tool_profile();
        }
        if body {
            state.queue_apply_tool_body();
        }
        name
    });
    let Some(name) = name else { return };
    if let Some(d) = stack {
        // A stack without a part is no stack: the tool keeps its record.
        let links = Some(d.links).filter(|l| !l.is_empty());
        state.queue_component(ComponentAction::SetStack { tool: name.clone(), links });
    }
    if let Some((from, to)) = rename {
        state.pending.push_back(CommandKind::RenameTool { from, to });
    }
    let steps: Vec<CommandKind> = state.pending.drain(from..).collect();
    state.pending.push_back(match copy {
        Some(op) => CommandKind::CopyToolFor { tool: name, op, steps },
        None => CommandKind::ApplyLibraryTool { name, steps },
    });
}

/// Why the draft of a new tool cannot be added.
pub(super) fn new_refusal(state: &State) -> Option<String> {
    let d = &state.tool_library.as_ref()?.editor.as_ref()?.draft;
    super::super::tool_settings::new_name_refusal(state, &d.name).map(str::to_owned).or_else(|| tool_refusal(state))
}

/// Add the drafted tool to the document, with its number when the user typed
/// one; then the editor shows the tool of the document, where it takes a holder.
pub(super) fn add(state: &mut State) {
    if new_refusal(state).is_some() {
        return;
    }
    clear_refusal(state);
    let at = state.doc_version;
    let name = state.with_library_draft(|state, _| {
        let name = state.tool_ui.name.trim().to_owned();
        let mut steps = vec![CommandKind::AddTool { name: name.clone(), tool: state.tool_ui.to_tool() }];
        steps.extend(super::super::tool_settings::number_if_changed(state, &name));
        state.pending.push_back(CommandKind::ApplyLibraryTool { name: name.clone(), steps });
        name
    });
    if let Some(v) = state.tool_library.as_mut()
        && let Some(name) = name
    {
        v.leave = Some((ToolLeave::Tool(name), at));
    }
}

/// Why the tool editor's draft cannot be applied: a torch that states a
/// spindle speed, or two drafts that each give the tool its holder.
pub(in crate::egui_app) fn tool_refusal(state: &State) -> Option<String> {
    let d = &state.tool_library.as_ref()?.editor.as_ref()?.draft;
    if let Some(why) = (d.tool_kind() == ToolKind::Waterjet).then(|| d.to_tool().torch_refusal()).flatten() {
        return Some(why);
    }
    // Detach writes no holder body (#8275).
    let detaching = state.tool_library.as_ref()?.stack.as_ref().is_some_and(|s| s.links.is_empty());
    let holders: Vec<&str> = state.unapplied_drafts().into_iter()
        .filter(|w| *w != "the tool form" && !(detaching && *w == "the component stack")).collect();
    (holders.len() > 1).then(|| format!("A tool has one holder: {} are changed. Revert, then change one", holders.join(" and ")))
}
