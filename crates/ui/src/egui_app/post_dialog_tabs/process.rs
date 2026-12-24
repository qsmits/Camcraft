//! Flow slice 27b (flow v1 2.8: "It takes the place of the Post and the
//! Post process windows"): the post of a setup is a page of the Post window.
//! The page hosts the body of the old Post process window
//! (`setup_pages::post_body`: the own / document choice, the post picker,
//! the options of the post). Each pick there is the command that it was
//! before, applied at once. The window's draft then takes the new values of
//! the document for each field that the user did not change in the window,
//! so a typed value is never lost and a pick is never undone by Apply.
//! Provenance: our own design (flow v1/v2 design notes); no vendor material.

use egui::Ui;

use crate::egui_app::post_dialog::PostDialogState;
use crate::state::State;

/// The page's name on the window's page row.
pub(crate) const PAGE: &str = "Post process";

/// The setup whose post the page edits: the one that the Browser's Post
/// node named, else the window's own target, else the active setup (Post of
/// the ribbon). `None`: a document without setups.
fn setup_of(state: &State, dlg: &PostDialogState) -> Option<String> {
    let named = state.post_window.clone().or_else(|| dlg.setup_target.clone()).filter(|s| !s.is_empty());
    named.or_else(|| camcraft_app::setup::active(&state.world))
}

/// Draw the page. A pick queues its command; the draft follows the document
/// once that command ran ([`follow`]).
pub(crate) fn draw(ui: &mut Ui, state: &mut State, dlg: &mut PostDialogState) {
    follow(state, dlg);
    let setup = setup_of(state, dlg);
    let queued = state.pending.len();
    let scripts = camcraft_app::posting::job::MountedScripts::display(&state.world);
    scripts.with_snapshot(|| crate::egui_app::setup_pages::post_body(ui, state, setup.as_deref()));
    if state.post_pane.ask {
        state.post_pane.ask = false;
        to_library(state, dlg); // "Change..." of the post in use
    }
    // A pick is queued, not run: the document is still as before the pick,
    // the base of the draft's comparison (read only on a pick, not each frame).
    if state.pending.len() > queued && dlg.reload.is_none() {
        dlg.reload = Some(Box::new(PostDialogState::open(state)));
    }
}

/// The Library page of the same setup, in place of this window.
pub(crate) fn to_library(state: &mut State, dlg: &PostDialogState) {
    let setup = setup_of(state, dlg).unwrap_or_default();
    state.open_post_library(&setup);
}

/// The Library page queued a change of the post: the draft that waits behind
/// it follows the document once that command ran ([`follow`]).
pub(crate) fn expect_change(state: &mut State) {
    if state.post_dialog.as_ref().is_none_or(|d| d.reload.is_some()) {
        return;
    }
    let base = Box::new(PostDialogState::open(state));
    if let Some(d) = state.post_dialog.as_mut() {
        d.reload = Some(base);
    }
}

/// After a pick ran: each field of the draft that still equals the
/// document before the pick takes the document's new value. A field that
/// the user changed in the window keeps the user's value.
pub(crate) fn follow(state: &State, dlg: &mut PostDialogState) {
    if !state.pending.is_empty() {
        return;
    }
    let Some(base) = dlg.reload.take() else { return };
    merge(dlg, &base, PostDialogState::open(state));
}

/// The merge rule of [`follow`], for one draft, its base and the document now.
pub(crate) fn merge(dlg: &mut PostDialogState, base: &PostDialogState, fresh: PostDialogState) {
    // The post and its own options travel together: a new post has a new schema.
    if dlg.post == base.post && dlg.values == base.values && !dlg.reset_script {
        dlg.post = fresh.post;
        dlg.scripts = fresh.scripts;
        dlg.end_units_words = fresh.end_units_words;
        dlg.schema = fresh.schema;
        dlg.baseline = fresh.baseline;
        dlg.values = fresh.values;
    }
    if dlg.options == base.options {
        dlg.options = fresh.options;
    }
    // The program number and comment are on both pages (#7054 S5).
    if dlg.program_number == base.program_number {
        dlg.program_number = fresh.program_number;
    }
    if dlg.program_comment == base.program_comment {
        dlg.program_comment = fresh.program_comment;
    }
    if dlg.setup_target == base.setup_target {
        dlg.setup_target = fresh.setup_target;
    }
    dlg.wcs_bake_warnings = fresh.wcs_bake_warnings;
}
