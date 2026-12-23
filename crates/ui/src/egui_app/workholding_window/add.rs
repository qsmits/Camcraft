//! Workholding library slice 42b: the primary action of the Workholding
//! window, "Add to <setup>". It queues the command that the dialog of the
//! entry's kind queues with its first figures (a vise fitted to the stock
//! when the setup has one, a plate on the table, an accessory placed as its
//! dialog places it, a saved mesh at its datum), so the window adds nothing
//! that the dialogs would not. One undo step each.
//! Provenance: our own glue over this repo's fixture commands; no HSMWorks
//! material involved.

use camcraft_app::commands::vise_turn_place::FitTurn;
use camcraft_app::fixture_library::ItemKind;
use camcraft_app::{fixture, vise_fit};

use super::rows::{Entry, What};
use crate::state::{CommandKind, FixtureLibDialog, State};

/// The primary's words with no entry picked.
pub(crate) const PICK_FIRST: &str = "Select an item first";

/// What the primary says, and why it cannot run, if it cannot.
#[derive(Debug, Default)]
pub(crate) struct Gate {
    pub label: String,
    pub why: Option<String>,
}

impl Gate {
    /// The hover words of the primary.
    pub(crate) fn hint(&self) -> String {
        self.why.clone().unwrap_or_else(|| "Add it to the setup and close (Undo takes it back)".to_owned())
    }
}

/// The words "Add to Setup1" ("Add to the setup" for the implicit one).
#[must_use]
pub(crate) fn label(setup: &str) -> String {
    if setup.is_empty() { "Add to the setup".to_owned() } else { format!("Add to {setup}") }
}

/// The selected entry.
pub(crate) fn selected(state: &State) -> Option<&Entry> {
    let p = &state.workholding;
    p.selected.and_then(|i| p.list.as_ref()?.get(i))
}

/// The primary's words when the picked vise holds the stock only turned.
pub(crate) const TURN_AND_ADD: &str = "Turn the part 90° and add";

/// Slice 42d: whether the picked entry is a vise that holds the stock only
/// with the part turned 90 degrees.
fn turned_only(state: &State) -> bool {
    selected(state).is_some_and(|e| {
        matches!(e.what, What::Item(ItemKind::Vise(_))) && matches!(super::rows::fit_of(e, super::library::stock_of(state).as_ref()), Some((FitTurn::Turned, _)))
    })
}

/// The primary now.
pub(crate) fn gate(state: &State, setup: &str) -> Gate {
    let why = match selected(state) {
        None => Some(PICK_FIRST.to_owned()),
        Some(e) if super::system::of(e).is_some() => Some(super::system::NOT_PLACED.to_owned()),
        Some(_) => None,
    };
    let label = if turned_only(state) { TURN_AND_ADD.to_owned() } else { label(setup) };
    Gate { label, why }
}

/// The command that adds `e` to `setup`, as its dialog would with its
/// first figures. `None` when the kind's dialog refuses (it says why).
pub(crate) fn command(state: &mut State, setup: &str, e: &Entry) -> Option<CommandKind> {
    let declared = (!setup.is_empty()).then(|| setup.to_owned());
    match &e.what {
        What::Mesh { .. } => Some(CommandKind::InsertFixtureFromLibrary { entry: e.name.clone(), setup: declared, pos: [0.0; 3], rpy_deg: [0.0; 3] }),
        What::Item(ItemKind::Vise(params)) => {
            let fit_stock = vise_fit::has_stock(&state.world, declared.as_deref());
            Some(CommandKind::InsertBuiltinVise { setup: declared, params: params.clone(), fit_stock, pos: [0.0; 3], yaw_deg: 0.0 })
        }
        What::Item(ItemKind::Plate(params)) => {
            let on_table = fixture::table_box(&state.world, declared.as_deref()).is_some();
            Some(CommandKind::InsertFixturePlate { setup: declared, params: params.clone(), on_table, pos: [0.0; 3], yaw_deg: 0.0 })
        }
        // Slice 42e: a set-up is planned as one batch (`add`).
        What::Item(ItemKind::Setup(_)) => None,
        // Slice 42j: a system is not placed (`gate` says why).
        What::Item(ItemKind::System(_)) => None,
        What::Item(ItemKind::Accessory(params)) => {
            // The accessory dialog's own first draft: where it places the
            // kind (parallels in the setup's vise, a chuck on round stock).
            let open = state.fixture_lib.take();
            state.open_accessory_dialog_on(params.kind(), setup.to_owned());
            let draft = state.fixture_lib.take();
            state.fixture_lib = open;
            let FixtureLibDialog::Accessory(mut d) = draft? else { return None };
            d.params = params.clone();
            // The library entry states a real pair, including its thickness and length.
            if matches!(params, camcraft_app::accessory::Accessory::Parallels { .. }) {
                d.parallel_fit = crate::state::ParallelFit::Fixed;
            }
            match super::super::fixture_accessory_dialog::place_command(&d) {
                Ok(c) => Some(c),
                Err(why) => {
                    state.refuse(crate::state::ErrorScope::Setup, why);
                    None
                }
            }
        }
    }
}

/// The primary: queue the command for the selected entry. Returns whether
/// it was queued (the window then closes).
pub(crate) fn add(state: &mut State, setup: &str) -> bool {
    let Some(e) = selected(state).cloned() else { return false };
    if super::system::of(&e).is_some() {
        // A double click takes this way too.
        state.workholding.note = Some(super::system::NOT_PLACED.to_owned());
        return false;
    }
    if let What::Item(ItemKind::Setup(stack)) = &e.what {
        return add_stack(state, setup, &e.name, stack);
    }
    // Slice 42d: a vise that holds the part only turned: the part turns and
    // the vise is placed, one undo step (owner test 9, `vise_turn_place::plan`).
    let turned = match &e.what {
        What::Item(ItemKind::Vise(params)) if turned_only(state) => {
            Some(CommandKind::TurnPartPlaceVise { setup: setup.to_owned(), params: params.clone(), yaw_deg: 0.0 })
        }
        _ => None,
    };
    let Some(cmd) = turned.or_else(|| command(state, setup, &e)) else { return false };
    state.pending.push_back(cmd);
    true
}

/// Slice 42e: add saved set-up `stack` to `setup`: the vise fitted to the
/// stock and the parallels at the saved seat, one batch through the
/// history (one undo step). A refusal says why and keeps the window open.
fn add_stack(state: &mut State, setup: &str, name: &str, stack: &camcraft_app::fixture_library::SetupStack) -> bool {
    let declared = (!setup.is_empty()).then_some(setup);
    match camcraft_app::commands::setup_stack::plan(&state.world, declared, stack) {
        Ok(batch) => {
            state.execute_edit(batch);
            *state.status = format!("{name} added to {}", if setup.is_empty() { "the setup" } else { setup });
            true
        }
        Err(why) => {
            state.refuse(crate::state::ErrorScope::Setup, format!("{name} not added: {why}"));
            state.workholding.note = Some(format!("Not added: {why}"));
            false
        }
    }
}
