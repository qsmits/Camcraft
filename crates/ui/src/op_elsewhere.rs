//! An operation that the machine of the active setup cannot run (flow v2
//! 4.2a, D30): the command search and the Operations menu list it with what
//! it needs, and a click asks where it goes - into a setup that can run it, or
//! into a new setup on another machine. Cancel changes nothing, and the whole
//! answer is one undo step. The command door keeps its own refusal: this
//! question is help, never the only guard.
//! Provenance: our own design notes (flow v2 4.1, 4.2a).

use camcraft_app::commands::{CreateOperation, SetOperationSetup};
use camcraft_app::commands::setup::next::{NextSetup, add_next};
use camcraft_app::machine::library::{MachineSource, read_for_assign};
use camcraft_app::machine::Kind;
use camcraft_app::operation::{Family, KindInfo};
use camcraft_app::part_in_spindle::{active_work_kind, work_kind};
use camcraft_app::{model, setup, setup_mount};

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

/// A machine kind with its article: "a lathe", "a wire EDM machine".
#[must_use]
pub(crate) fn kind_words(kind: Kind) -> &'static str {
    match kind {
        Kind::Mill => "a mill",
        Kind::Lathe => "a lathe",
        Kind::MillTurn => "a mill-turn",
        Kind::Plasma => "a plasma table",
        Kind::Waterjet => "a waterjet",
        Kind::Laser => "a laser cutter",
        Kind::WireEdm => "a wire EDM machine",
        Kind::SinkerEdm => "a sinker EDM machine",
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

/// The operation that goes into a setup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cargo {
    /// A new one of this kind (index into `KindInfo::ALL`).
    New(usize),
    /// This operation of the document, of this kind.
    Move(String, usize),
}

impl Cargo {
    /// The operation kind (index into `KindInfo::ALL`).
    #[must_use]
    pub(crate) fn kind(&self) -> usize {
        match self {
            Self::New(i) | Self::Move(_, i) => *i,
        }
    }

    /// The name of the operation, or of the kind of a new one.
    #[must_use]
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::New(i) => KindInfo::ALL.get(*i).map_or("", |k| k.label),
            Self::Move(name, _) => name,
        }
    }
}

/// The question of a click on such a row, or of "Move to another setup…" of an
/// operation that its machine cannot run (D31). View state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpElsewhere {
    pub cargo: Cargo,
    /// The first setup of the document that can run it.
    pub fits: Option<String>,
}

impl OpElsewhere {
    pub(crate) fn title(&self) -> String {
        KindInfo::ALL.get(self.cargo.kind()).map_or_else(String::new, |k| format!("{} needs {}", self.cargo.label(), machine_words(k)))
    }

    /// The answer that names the setup that can run it.
    pub(crate) fn fits_answer(&self) -> Option<String> {
        let verb = if matches!(self.cargo, Cargo::New(_)) { "Add" } else { "Move" };
        self.fits.as_ref().map(|name| format!("{verb} to {name}"))
    }
}

/// Ask where a new operation of kind `i` goes. Nothing changes until the answer.
pub(crate) fn ask(state: &mut State, i: usize) {
    ask_for(state, Cargo::New(i));
}

/// Ask where the operation `name` goes, which its machine cannot run.
pub(crate) fn ask_move(state: &mut State, name: &str) {
    let kind = model::find_by_name(&state.world, name).and_then(|e| model::operation_of(&state.world, &e)).map(|op| op.params.kind().ordinal());
    if let Some(i) = kind {
        ask_for(state, Cargo::Move(name.to_owned(), i));
    }
}

fn ask_for(state: &mut State, cargo: Cargo) {
    let Some(kind) = KindInfo::ALL.get(cargo.kind()) else { return };
    let fits = setup::names(&state.world).into_iter().find(|n| kind.admits(work_kind(&state.world, Some(n))));
    state.machines_pane.elsewhere = Some(OpElsewhere { cargo, fits });
}

/// "Add to Setup3", "Move to Setup3": the setup becomes active and gets the
/// operation.
pub(crate) fn put_in(state: &mut State, name: String, cargo: &Cargo) {
    if let Cargo::Move(op, _) = cargo {
        if !state.flush_open_page("operation not moved") { return; }
        match SetOperationSetup::new(&state.world, op, Some(&name)) {
            Ok(command) => {
                state.execute_edit(command);
                *state.status = format!("moved {op} to '{name}'");
            }
            Err(err) => return state.refuse(ErrorScope::Operation, format!("setup not moved: {err}")),
        }
    }
    state.follow_setup(Some(name));
    if let Cargo::New(i) = cargo {
        add_now(state, *i);
    }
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
        match CreateOperation::proposing(&state.world, &name, &tool, src, params, None).map(|(cmd, _)| cmd) {
            Ok(command) => {
                state.execute_edit(command);
                *state.status = format!("operation {name} created");
            }
            Err(err) => state.refuse(ErrorScope::Operation, format!("operation not created: {err}")),
        }
    }
}

/// The setup that `CommandKind::AddSetup` makes.
#[derive(Clone, Debug)]
pub enum NewSetup {
    /// The stock and the work zero of the active setup, copied.
    Copy,
    /// The next clamping on the machine of the last setup.
    SameMachine,
    /// The next clamping on this machine, and its first operation.
    On(Box<MachineSource>, Option<Cargo>),
}

impl NewSetup {
    /// The answer of the Machines window, in the queue.
    pub(crate) fn queue(self, state: &mut State) {
        state.pending.push_back(CommandKind::AddSetup(self));
    }
}

impl State {
    /// The setup after the last one (flow v2 4.1), on its machine or on
    /// `machine`, with the operation `first` in it. One undo step.
    pub(super) fn add_next_setup(&mut self, machine: Option<&MachineSource>, first: Option<&Cargo>) {
        let mount = match machine.map(read_for_assign).transpose() {
            Ok(mount) => mount,
            Err(why) => return self.refuse(ErrorScope::Setup, format!("setup not created: {why}")),
        };
        self.history.begin_group("New setup");
        if let Some((path, _)) = &mount {
            self.carry_tool_numbers(path);
        }
        match add_next(&self.world, &mut self.history, mount) {
            Ok(made) => {
                self.forget_setup_folds(&made.name);
                self.doc_version += 1;
                self.drop_foreign_operation();
                actions::target(self, crate::state::UiTarget::SetupNode(made.name.clone(), crate::state::SetupPage::Settings));
                let line = self.next_setup_line(&made);
                *self.status = line.clone();
                if let Some(cargo) = first {
                    put_in(self, made.name.clone(), cargo);
                    // The operation's own line stands only when it says why not.
                    let landed = setup::operation_order(&self.world).iter().any(|(_, e)| {
                        model::operation_of(&self.world, e).is_some_and(|op| op.setup.as_deref() == Some(made.name.as_str()))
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
        let mut line = format!("{name} created on {on}. ");
        // Why the stock cannot be taken over is told in the Issues row.
        line.push_str(&match own_stock {
            None => format!("Its stock is as {from} leaves it."),
            Some(_) => format!("Its stock is the raw block: the cuts of {from} are not in it."),
        });
        line.push_str(&format!(" Work zero: {}", crate::gizmo_label::offset_words(w, Some(name))));
        if let Some(why) = offset_refused {
            line.push_str(&format!(" (the next one was refused: {why})"));
        }
        line
    }
}
