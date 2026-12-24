//! The setup that a playback shows. The moves of an operation are in the frame
//! of its own setup, so the view draws the part, the stock, the fixtures, the
//! work zero and the paths as that setup holds them: a part that is turned over
//! for Setup2 lies as in Setup1 while an operation of Setup1 plays. The view
//! follows the playhead, also after a jump or a step back, and goes back to the
//! active setup when the simulation closes.
//!
//! The scene and the viewport read the active setup in many places, and in the
//! app layer too. So for the time of one draw the cursor of the active setup
//! stands on the playing one, and it is put back as it was stored before the
//! draw returns. No command, no undo step, no change of the document or of its
//! revision; the panels, the ribbon and the browser draw outside of it and keep
//! the user's active setup.
//! Provenance: our own view-state design; no vendor material.

use camcraft_app::stock_play::{PlaySeed, Precalc, TOO_LONG};
use camcraft_app::stock_sim::ProgramSim;
use camcraft_app::stock_view::DEFAULT_TEXELS;
use camcraft_app::{model, program_entry, setup};

use crate::state::State;

/// The operation under the playhead and its setup, while a simulation is open
/// in a document with more than one setup.
#[must_use]
pub(crate) fn playing(state: &State) -> Option<(String, String)> {
    let sim = state.sim.as_ref()?;
    let (version, sc) = state.sim_script_cache.as_ref()?;
    if *version != state.doc_version || sc.is_empty() || setup::names(&state.world).len() < 2 {
        return None;
    }
    let op = sc.ops.get(sc.at(sim.t).op?)?.clone();
    let of = setup_of(state, &op)?;
    Some((op, of))
}

fn setup_of(state: &State, op: &str) -> Option<String> {
    model::find_by_name(&state.world, op).and_then(|e| program_entry::effective_setup(&state.world, &e))
}

/// Whether the operation `op` belongs to another setup than the one that plays:
/// its planes and its region have no place in the view then.
#[must_use]
pub(crate) fn elsewhere(state: &State, op: &str) -> bool {
    playing(state).is_some_and(|(_, of)| setup_of(state, op) != Some(of))
}

/// The setup that plays in a program that runs through more than one: the stock
/// removal is calculated for one setup at a time.
#[must_use]
pub(crate) fn one_of_several(state: &State) -> Option<String> {
    let (_, of) = playing(state)?;
    let (_, sc) = state.sim_script_cache.as_ref()?;
    // An uncut supplier has no operation in the playback script.
    (takes_over(state, &of) || sc.ops.iter().any(|op| setup_of(state, op).as_deref() != Some(of.as_str()))).then_some(of)
}

/// What the view says of the stock when it draws no cuts in a program with more
/// setups (no 3D device, a refusal): what the playing setup starts from.
#[must_use]
pub(crate) fn uncut_note(state: &State) -> Option<String> {
    if state.active_stock_hidden() || verdict(state).is_some() {
        return None;
    }
    let of = one_of_several(state)?;
    if let Some(line) = calculating_line(state) {
        return Some(line);
    }
    if state.field_play.is_some() || matches!(state.field_view, Some(Ok(_))) {
        return None;
    }
    let from = camcraft_app::setup_stock::previous(&state.world, &of).filter(|_| takes_over(state, &of));
    let failed = crate::incoming_view::measured(state, &of).and_then(Result::err);
    Some(match from {
        Some(prev) if failed.is_some() => format!("The view cannot show what {prev} leaves for {of}: {}", failed.unwrap_or_default()),
        Some(prev) => {
            let why = why_uncut(state, &of, &prev).map(|why| format!(": {why}")).unwrap_or_default();
            format!("The view shows the stock as {prev} leaves it, without the cuts of {of}{why}. The checks do cover them.")
        }
        None => format!("The view shows the raw block of {of}, without its cuts. The checks do cover them."),
    })
}

/// The reason of the refusal in shop words, when it has one.
fn why_uncut(state: &State, of: &str, prev: &str) -> Option<String> {
    let Some(Err(why)) = &state.field_view else { return None };
    if why == TOO_LONG {
        return Some(format!("on this computer it takes more than 10 seconds to show what {prev} cuts"));
    }
    why.strip_prefix(&format!("the view does not cut the stock that {of} takes over: ")).map(str::to_owned)
}

/// "Setup2: calculating what Setup1 leaves", while the playhead waits for it.
pub(crate) fn calculating_line(state: &State) -> Option<String> {
    let starts = || state.field_play.as_ref().is_some_and(|p| matches!(p.precalc(), Precalc::Running { done: 0, .. }));
    let of = crate::incoming_view::calculating(state).or_else(|| one_of_several(state).filter(|of| takes_over(state, of) && starts()))?;
    let prev = camcraft_app::setup_stock::previous(&state.world, &of).unwrap_or_else(|| "the setup before".to_owned());
    Some(format!("{of}: calculating what {prev} leaves"))
}

/// Whether `of` starts from what the setups before it leave.
fn takes_over(state: &State, of: &str) -> bool {
    camcraft_app::setup_stock::effective(&state.world, of) == Some(camcraft_app::setup_stock::StockSource::FromPrevious)
}

/// The stock removal that the playback starts: the whole program, or with more
/// setups the operations of the playing one on its own block. The mode of the
/// view names that setup, so a border starts the next removal.
///
/// A setup that takes the stock over starts from the cuts of the setups before
/// it, turned into its frame.
///
/// # Errors
/// A program that the display field cannot carry (a part put on its side, a
/// rotary operation before the turn, cuts that take too long): the view shows
/// the body that the checks measured, without the cuts, and `uncut_note` says so.
pub(crate) fn seed(state: &State, judged: bool) -> Result<PlaySeed, String> {
    match one_of_several(state) {
        None => PlaySeed::gather(&state.world, judged, DEFAULT_TEXELS),
        // Tried in this document version, and given up: not a second wait.
        Some(of) if takes_over(state, &of) && state.incoming_view.slow == Some(state.doc_version) => Err(TOO_LONG.to_owned()),
        Some(of) if takes_over(state, &of) => PlaySeed::gather_carried(&state.world, DEFAULT_TEXELS, &of),
        Some(of) => PlaySeed::gather_setup(&state.world, judged, DEFAULT_TEXELS, &of),
    }
}

/// With Deviate on, the setup that takes the stock over plays as plain material:
/// said by name, so that a stock without colours never reads as one without fault.
#[must_use]
pub(crate) fn colours_note(state: &State) -> Option<String> {
    state.program_sim.as_ref()?;
    let of = one_of_several(state).filter(|_| removal_carries(state))?;
    Some(format!("The colours of Deviate are not shown while {of} plays: it takes the stock over. This is no verdict. Close the simulation to see them."))
}

/// Whether the removal shows the stock that the playing setup takes over, or is
/// about to: its own block has no place in the view then, and nobody asks for the
/// measured body.
#[must_use]
pub(crate) fn removal_carries(state: &State) -> bool {
    one_of_several(state).is_some_and(|of| takes_over(state, &of)) && (state.field_play.is_some() || matches!(state.field_view, Some(Ok(_))))
}

/// The program verdict, when its places stand in the shown frame: they are in
/// the frame of the setup that the program ends in. While another setup plays,
/// neither the sheet nor the rings and "Frame" buttons of the verdict have a
/// place in the view.
#[must_use]
pub(crate) fn verdict(state: &State) -> Option<&ProgramSim> {
    let ends = || {
        let (_, sc) = state.sim_script_cache.as_ref()?;
        setup_of(state, sc.ops.last()?)
    };
    state.program_sim.as_ref().filter(|_| playing(state).is_none_or(|(_, of)| ends() == Some(of)))
}

/// A click in the view. While the view shows another setup than the active one
/// it takes none: a work zero, a point or a face would be read in the frame of
/// the shown setup and land in the active one. Returns whether it was taken.
pub(crate) fn pick_at(state: &mut State, p: [f32; 2], mods: crate::interact::Mods) -> bool {
    if !state.play_elsewhere {
        return crate::interact::pick_at(state, p, mods);
    }
    if let Some((_, of)) = playing(state) {
        *state.status = format!("nothing picked: the simulation shows {of}, which is not the active setup - stop it, or make {of} active");
    }
    false
}

/// Draw with the playing setup as the active one.
pub(crate) fn seen<R>(state: &State, draw: impl FnOnce() -> R) -> R {
    let Some((_, of)) = playing(state) else { return draw() };
    let user = setup::stored_active(&state.world);
    setup::set_active(&state.world, Some(of));
    let out = draw();
    setup::set_active(&state.world, user);
    out
}

/// [`seen`] for a draw that changes the view state. The timeline is brought up
/// to the document first, so that the first frame shows the right setup. It
/// also says whether the shown setup is another one than the active one
/// (`State::play_elsewhere`): then the view changes nothing in the document,
/// so a drag of the part and a pick box that are under way are dropped.
pub(crate) fn seen_mut<R>(state: &mut State, draw: impl FnOnce(&mut State) -> R) -> R {
    if state.sim.is_some() {
        crate::egui_app::shell::cached_script(state);
    }
    let shown = playing(state).map(|(_, of)| of);
    state.play_elsewhere = shown.is_some() && shown != setup::active(&state.world);
    if state.play_elsewhere {
        crate::move_drag::cancel(state);
        crate::turn_drag::cancel(state);
        state.pick_box = None;
        state.hover = None;
    }
    let Some(of) = shown else { return draw(state) };
    let user = setup::stored_active(&state.world);
    setup::set_active(&state.world, Some(of));
    let out = draw(state);
    setup::set_active(&state.world, user);
    out
}

#[cfg(test)]
#[path = "play_setup_tests.rs"]
pub(crate) mod tests;
