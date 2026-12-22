//! An operation that the machine of the active setup cannot run (flow v2
//! 4.2a, D30): the command search and the Operations menu list it with what
//! it needs, and a click asks where it goes - into a setup that can run it, or
//! into a new setup on another machine. Cancel changes nothing, and the whole
//! answer is one undo step. The command door keeps its own refusal: this
//! question is help, never the only guard.
//! Provenance: our own design notes (flow v2 4.1, 4.2a).

use camcraft_app::commands::CreateOperation;
use camcraft_app::commands::setup::next::{NextSetup, add_next};
use camcraft_app::machine::library::{MachineSource, read_for_assign};
use camcraft_app::machine::Kind;
use camcraft_app::operation::{Family, KindInfo};
use camcraft_app::part_in_spindle::{active_work_kind, work_kind};
use camcraft_app::{setup, setup_mount};

use crate::actions;
use crate::state::{CommandKind, ErrorScope, State};

/// The machine that an operation kind needs: "a wire EDM machine".
#[must_use]
pub(crate) fn machine_words(kind: &KindInfo) -> &'static str {
    match kind.family() {
        Family::Mill => "a mill",
        Family::Turn => "a lathe",
        Family::Plasma => "a plasma table",
        Family::WireEdm => "a wire EDM machine",
        Family::Sinker => "a sinker EDM machine",
        Family::Waterjet => "a waterjet",
        Family::Laser => "a laser cutter",
    }
}

/// What the row of kind `i` says when the machine of the active setup cannot
/// run it: "needs a wire EDM machine". `None` when it can.
#[must_use]
pub(crate) fn need(state: &State, i: usize) -> Option<String> {
    need_on(active_work_kind(&state.world), i)
}

/// [`need`] for a machine kind.
#[must_use]
pub(crate) fn need_on(machine: Kind, i: usize) -> Option<String> {
    let kind = KindInfo::ALL.get(i)?;
    (!kind.admits(machine)).then(|| format!("needs {}", machine_words(kind)))
}

/// The question of a click on such a row. View state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpElsewhere {
    /// The operation kind (index into `KindInfo::ALL`).
    pub kind: usize,
    /// The first setup of the document that can run it.
    pub fits: Option<String>,
}

impl OpElsewhere {
    pub(crate) fn title(&self) -> String {
        KindInfo::ALL.get(self.kind).map_or_else(String::new, |k| format!("{} needs {}", k.label, machine_words(k)))
    }
}

/// Ask where the operation `i` goes. Nothing changes until the answer.
pub(crate) fn ask(state: &mut State, i: usize) {
    let Some(kind) = KindInfo::ALL.get(i) else { return };
    let fits = setup::names(&state.world).into_iter().find(|n| kind.admits(work_kind(&state.world, Some(n))));
    state.machines_pane.elsewhere = Some(OpElsewhere { kind: i, fits });
}

/// "Add to Setup3": the setup becomes active and gets the operation.
pub(crate) fn add_to(state: &mut State, name: String, i: usize) {
    state.follow_setup(Some(name));
    add_now(state, i);
}

/// Create what the ribbon's button of kind `i` creates, now: `State::run` would
/// close the open undo group of the answer. A kind without a tool or a stock
/// goes to the place that gives it one, as its button does.
fn add_now(state: &mut State, i: usize) {
    if crate::egui_app::follow_create_gate(state, i) {
        return;
    }
    let waiting = std::mem::take(&mut state.pending);
    actions::add_operation(state, i);
    for action in std::mem::replace(&mut state.pending, waiting) {
        let CommandKind::CreateOperation { name, tool, src, params } = action else {
            state.pending.push_back(action);
            continue;
        };
        match CreateOperation::new(&state.world, &name, &tool, src, params) {
            Ok(command) => {
                state.execute_edit(command);
                *state.status = format!("operation {name} created");
            }
            Err(err) => state.refuse(ErrorScope::Operation, format!("operation not created: {err}")),
        }
    }
}

/// The machine of the setup that `CommandKind::AddSetup` makes, and the
/// operation that goes into it.
#[derive(Clone, Debug)]
pub enum NewSetup {
    /// The stock and the work zero of the active setup, copied.
    Copy,
    /// One more setup with nothing in it yet.
    Plain,
    /// The next clamping on this machine; the kind of its first operation.
    On(Box<MachineSource>, Option<usize>),
}

impl NewSetup {
    /// The answer of the Machines window, in the queue.
    pub(crate) fn queue(self, state: &mut State) {
        state.pending.push_back(CommandKind::AddSetup(self));
    }
}

impl State {
    /// The setup after the last one (flow v2 4.1) on `machine`, with the
    /// operation `first` in it. One undo step.
    pub(super) fn add_next_setup(&mut self, machine: &MachineSource, first: Option<usize>) {
        let mount = match read_for_assign(machine) {
            Ok(mount) => Some(mount),
            Err(why) => return self.refuse(ErrorScope::Setup, format!("setup not created: {why}")),
        };
        self.history.begin_group("New setup");
        match add_next(&self.world, &mut self.history, mount) {
            Ok(made) => {
                self.doc_version += 1;
                actions::target(self, crate::state::UiTarget::SetupNode(made.name.clone(), crate::state::SetupPage::Settings));
                let line = self.next_setup_line(&made);
                *self.status = line.clone();
                if let Some(i) = first {
                    add_now(self, i);
                    // The operation's own line stands only when it says why not.
                    let landed = setup::operation_order(&self.world).iter().any(|(_, e)| {
                        camcraft_app::model::operation_of(&self.world, e).is_some_and(|op| op.setup.as_deref() == Some(made.name.as_str()))
                    });
                    *self.status = if landed { line } else { format!("{line}. {}", self.status) };
                }
                self.history.commit_group();
            }
            Err(err) => {
                self.history.rollback_group(&self.world);
                self.refuse(ErrorScope::Setup, format!("setup not created: {err}"));
            }
        }
    }

    /// What the new setup starts with, and what it could not take over.
    fn next_setup_line(&self, made: &NextSetup) -> String {
        let w = &self.world;
        let NextSetup { name, from, own_stock, offset_refused } = made;
        let on = setup_mount::machine_label(&setup_mount::machine_of(w, Some(name)));
        let mut line = format!("{name} created on {on}");
        match own_stock {
            None => line.push_str(&format!(" \u{b7} stock as {from} leaves it")),
            // Why the carry is refused is told on the page and in Issues.
            Some(_) => line.push_str(&format!(" \u{b7} its stock is a copy of the raw block of {from}, without its cuts")),
        }
        line.push_str(&format!(" \u{b7} {}", crate::gizmo_label::offset_words(w, Some(name))));
        if let Some(why) = offset_refused {
            line.push_str(&format!(" (the next one was refused: {why})"));
        }
        line
    }
}
