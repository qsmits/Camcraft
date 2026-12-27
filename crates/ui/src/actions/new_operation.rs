//! The commands of a new operation: its name, the numbers of its kind and its
//! tool, its source, and its page. Apart from `actions` for the 400-line law.
//!
//! Provenance: our own module, as `actions`.

use crate::operations::quick_params;
use crate::state::{CommandKind, State, UiTarget};

/// The tool of a new operation of `kind` that the user names no tool for:
/// `""` is the one library drill of the holes that are left.
pub(crate) fn proposed_tool(state: &State, kind: usize, fitting: &[String]) -> Option<String> {
    let setup = camcraft_app::setup::active(&state.world);
    camcraft_app::operation::hole_proposal::proposed_tool(&state.world, setup.as_deref(), kind, fitting)
}

/// A new Drill with no tool in the document: the library has one drill for
/// the holes, so the operation needs no question. False: nothing was done.
pub(crate) fn take_new_drill(state: &mut State, kind: usize) -> bool {
    let machine = camcraft_app::part_in_spindle::active_work_kind(&state.world);
    let runs = camcraft_app::operation::KindInfo::ALL.get(kind).is_some_and(|k| k.admits(machine));
    let take = runs && proposed_tool(state, kind, &[]).as_deref() == Some("");
    if take {
        super::add_operation(state, kind);
    }
    take
}

/// A new operation of `kind` with the tool `tool`, which the user chose or the document
/// proposed (`""` for a kind that mounts none).
pub(crate) fn add_operation_with(state: &mut State, kind: usize, tool: &str) {
    let tool = tool.to_owned();
    let label = camcraft_app::operation::KindInfo::ALL
        .get(kind)
        .map_or("Operation", |k| k.label);
    let Some(name) = state.next_operation_name(label) else {
        *state.status = format!("cannot add an operation: no free name for {label}");
        return;
    };
    let mut params = quick_params(kind);
    // #6882: the one seed chain and the one wire condition seed, through
    // the app's doors - MCP `add_operation` applies the same two, so both
    // doors give the same operation for the same request. (#535 / #2011:
    // a quick-add wire contour picks the first condition compatible with
    // its mounted wire tool, falling back to the first stated condition so
    // the command refuses with a helpful message if none match; M11.3,
    // #3475, #1531 and #890: each seed acts only on the kinds it speaks
    // to.)
    if let Some(t) = camcraft_app::model::find_by_name(&state.world, &tool)
        .and_then(|e| camcraft_app::model::tool_of(&state.world, &e))
    {
        camcraft_app::operation::seed_for_tool(&state.world, &mut params, &t);
    }
    camcraft_app::operation::seed_condition(&state.world, &tool, &mut params);
    // #8332: a turning kind takes the one part as its source, as MCP's does.
    // A Drill, a Bore and a Thread take it too: their holes are in the part.
    let setup = camcraft_app::setup::active(&state.world);
    let src = camcraft_app::operation::hole_proposal::source_for_new(&state.world, setup.as_deref(), kind);
    state.pending.push_back(CommandKind::CreateOperation {
        name: name.clone(),
        tool,
        src,
        params,
    });
    state.pending.push_back(CommandKind::Select(Some(name.clone())));
    state.ui_target = UiTarget::Operation(name);
}
