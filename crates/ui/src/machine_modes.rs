//! The ribbon's workspace modes and the undoable switch that mounts a mode.
//! The mode table and the switch findings are app law (#6885,
//! `camcraft_app::machine_modes`); this module holds the held prompt and the
//! one undoable `LoadBuiltinMachine` that answers it.
//!
//! Provenance: our own ribbon plumbing over the shipped built-in library
//! (`camcraft_app::posting::MACHINES`); no vendor material consulted.

use camcraft_app::machine::Kind as MachineKind;
use camcraft_app::machine::library::{MachineSource, read_for_assign};
use camcraft_app::machine_modes::{ModeRow, SwitchFindings, mode_row, mount_findings};
use camcraft_app::operation::KindInfo;
use camcraft_app::tools::ToolKind;

/// The mode table is app law (#6885); the ribbon reads it from there and
/// keeps no copy.
pub(crate) use camcraft_app::machine_modes::{MACHINE_MODES, post_mismatch};

use crate::state::{CommandKind, State};

/// A new machine held for the user's answer (#5489; D31, flow v2 4.2a): the
/// target setup (or document) has operations, so the app asks before it mounts
/// another machine. It says which operations the new machine cannot run and
/// whether the post stops serving it - the facts are app law (#6885).
/// Ephemeral UI state - never on the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeSwitch {
    /// The machine as the question names it.
    pub name: String,
    /// The machine that the answer mounts.
    pub machine: MachineSource,
    /// What the switch leaves unfit, from `camcraft_app::machine_modes`.
    pub facts: SwitchFindings,
}

impl ModeSwitch {
    /// The question of the prompt.
    #[must_use]
    pub fn question(&self) -> String {
        let scope = self.facts.target.as_deref().unwrap_or("the document");
        format!("Change the machine of {scope} to {} ({})?", self.name, self.facts.kind.label())
    }

    /// What the switch leaves unfit, one line each; empty when all fits.
    #[must_use]
    pub fn findings(&self) -> Vec<String> {
        self.facts.lines()
    }
}

/// Switch the document's (or active setup's, `State::machine_target`)
/// workspace kind by mounting that kind's reference machine. Selecting the
/// active workspace leaves history unchanged. With operations whose machine
/// changes, the switch waits for the user's answer (`mode_prompt`, #5489);
/// without any, it switches at once. Either way the mount is one undoable
/// `LoadBuiltinMachine`.
pub(crate) fn set_machine_mode(state: &mut State, kind: MachineKind) {
    if camcraft_app::machine::kind_of(&state.world) == kind {
        return;
    }
    let Some((_, caption, name)) = mode_row(kind) else {
        // #6885: no mode switches to this kind - say so, never a silent
        // tab that does nothing.
        *state.status = format!("machine mode: no mode switches to a {} machine - no built-in machine ships for it", kind.label());
        return;
    };
    ask_or_mount(state, MachineSource::Builtin(name), true);
    if state.mode_prompt.is_none() {
        *state.status = format!("machine mode: {caption}");
    }
}

/// Mount the machine that the user chose in a list, a file dialog or a drop.
/// D31: a machine that leaves an operation or the post unfit asks first.
pub(crate) fn mount_chosen(state: &mut State, source: MachineSource) {
    ask_or_mount(state, source, false);
}

/// Hold `source` for the user's answer when it leaves something unfit (with
/// `always`: when the setup has any operation), else queue its mount.
fn ask_or_mount(state: &mut State, source: MachineSource, always: bool) {
    // A file that does not read is refused by name by the mount itself.
    if let Ok((_, machine)) = read_for_assign(&source) {
        let target = state.machine_target();
        let facts = mount_findings(&state.world, &machine, target.as_deref());
        if facts.affected > 0 && (always || !facts.fits()) {
            let name = machine_name(&source);
            *state.status = format!("{name}? - waiting for an answer");
            state.mode_prompt = Some(ModeSwitch { name, machine: source, facts });
            return;
        }
    }
    mount(state, source);
}

fn machine_name(source: &MachineSource) -> String {
    match source {
        MachineSource::Builtin(name) => (*name).to_owned(),
        MachineSource::File(path) => path.file_stem().map_or_else(|| path.display().to_string(), |s| s.to_string_lossy().into_owned()),
    }
}

/// Answer the held machine: `true` mounts it, `false` keeps the document as it
/// is.
pub(crate) fn resolve_machine_mode(state: &mut State, switch: bool) {
    let Some(held) = state.mode_prompt.take() else {
        return;
    };
    if switch {
        mount(state, held.machine);
    } else {
        *state.status = format!("cancelled - the machine stays; {} not mounted", held.name);
    }
}

fn mount(state: &mut State, source: MachineSource) {
    state.pending.push_back(CommandKind::UseCatalogueMachine(source));
}

/// Whether `kind` belongs to at least one operation kind whose machine kind is
/// selectable in `modes` or already mounted on the document (`mounted`).
pub(crate) fn tool_kind_offered_for(
    kind: ToolKind,
    modes: &[ModeRow],
    mounted: &[MachineKind],
) -> bool {
    KindInfo::ALL.iter().any(|info| {
        info.accepts(kind)
            && (modes.iter().any(|(m, _, _)| info.admits(*m)) || mounted.iter().any(|m| info.admits(*m)))
    })
}

/// Whether `kind` should be offered in the catalog and New Tool dropdowns for
/// the current workspace (`MACHINE_MODES` or any machine mounted on `world`).
pub(crate) fn tool_kind_offered(world: &flecs_ecs::prelude::World, kind: ToolKind) -> bool {
    let mut mounted = vec![camcraft_app::machine::kind_of(world)];
    if let (_, Some(m)) = camcraft_app::machine::document_of(world) {
        mounted.push(camcraft_app::machine::kind(Some(&m)));
    }
    for s in camcraft_app::setup::names(world) {
        if let (_, Some(m)) = camcraft_app::machine::of_setup(world, Some(&s)) {
            mounted.push(camcraft_app::machine::kind(Some(&m)));
        }
    }
    tool_kind_offered_for(kind, &MACHINE_MODES, &mounted)
}
