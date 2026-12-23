//! The incoming stock in the viewport (#406): while a setup's settings
//! page is open and its stock source is "What <previous setup> leaves
//! behind", the body the setups before it leave stands in the viewport
//! as a teal translucent sheet, apart from the setup's own Stock node.
//!
//! Provenance: our own display design over #317's carry and #320's
//! stock source; no vendor material consulted.
//!
//! ## The laws here
//!
//! - **Measured once per document version, never per frame.** [`refresh`]
//!   runs at the end of every `State::drain_actions`; it measures only
//!   when the key (setup, active setup, `doc_version`) moves, through
//!   `camcraft_app::setup_stock_view::incoming_shape` - one program sim
//!   for the sheet and for the page's box and volume.
//! - **Shown only while wanted, dropped when not.** A closed page, another
//!   page, or a setup taking its own stock clears the cache at once - the
//!   mesh is never held for a page nobody looks at.
//! - **A refusal draws nothing and says so once.** The reason is logged
//!   when measured (not per frame) and the page prints it; the scene
//!   gets no part.
//! - **View state, never a command.** Opening a page is not undoable; the
//!   sheet follows the page, the history is untouched.

use std::sync::Arc;

use camcraft_app::geometry::Triangle;
use camcraft_app::setup_stock::{self, Incoming, StockSource};
use camcraft_app::setup_stock_view::{self, IncomingShape};

use crate::state::{SetupPage, State, UiTarget};

/// The scene's deviation-class channel value that `fs_stock` paints as
/// the incoming stock's teal (the verdicts own 0..3).
pub const INCOMING_CLASS: f32 = 4.0;

/// What one measurement answers for: the setup, the active setup (the
/// viewport's frame) and the document version.
pub(crate) type Key = (String, Option<String>, u64);

/// The cache, held in `State::incoming_view`.
#[derive(Default)]
pub struct IncomingView {
    key: Option<Key>,
    shape: Option<Result<IncomingShape, String>>,
    /// Measurements taken so far - the tests' proof that a frame without
    /// a document change measures nothing.
    pub(crate) measured: u64,
    /// The sheet as the viewport takes it, converted once for each measurement:
    /// a playback draws it on every frame.
    verts: Option<Arc<Vec<[f32; 3]>>>,
    /// Conversions so far (the frame-cost pin).
    pub(crate) converted: u64,
    /// The document version whose carried cuts took too long to show.
    pub(crate) slow: Option<u64>,
    /// The measurement of a playback, off the window's thread.
    pub(crate) job: crate::incoming_job::IncomingJob,
}

impl IncomingView {
    fn clear(&mut self) {
        self.key = None;
        self.shape = None;
        self.verts = None;
        self.job.stop(None);
    }
}

/// The setup whose incoming stock the viewport should show this frame:
/// its page or its Stock group open and its source "What <previous> leaves behind".
#[must_use]
pub fn wanted(state: &State) -> Option<String> {
    // A playback shows what the playing setup starts from.
    if crate::play_setup::playing(state).is_some() {
        return crate::stock_as_left::carried_setup(state).filter(|_| !crate::play_setup::removal_carries(state));
    }
    let name = match state.pane_target() {
        UiTarget::SetupNode(name, SetupPage::Settings) => name,
        // The Stock group of the active setup shows the source too.
        UiTarget::Stock => camcraft_app::setup::active(&state.world)?,
        // An operation of a carried setup selected or open: the view starts
        // from the stock the setups before it leave (`stock_as_left`).
        _ => return crate::stock_as_left::carried_setup(state),
    };
    (setup_stock::effective(&state.world, &name) == Some(StockSource::FromPrevious)).then_some(name)
}

fn key_of(state: &State, name: String) -> Key {
    (name, camcraft_app::setup::active(&state.world), state.doc_version)
}

/// Measure when the wanted key moved; clear when nothing is wanted.
pub fn refresh(state: &mut State) {
    crate::play_setup::seen_mut(state, measure);
}

/// The setup that plays and whose stock is not measured yet: the playhead waits
/// and no stock is drawn, neither the block of the setup nor the one before.
#[must_use]
pub(crate) fn calculating(state: &State) -> Option<String> {
    crate::play_setup::playing(state)?;
    crate::play_setup::seen(state, || {
        let name = wanted(state)?;
        (state.incoming_view.key.as_ref() != Some(&key_of(state, name.clone()))).then_some(name)
    })
}

fn measure(state: &mut State) {
    state.incoming_view.job.stop(Some(state.doc_version));
    if matches!(&state.field_view, Some(Err(why)) if why == camcraft_app::stock_play::TOO_LONG) {
        state.incoming_view.slow = Some(state.doc_version);
    }
    let Some(name) = wanted(state) else {
        // A playback that goes back to the first setup comes here again: the
        // measured body stays for the way forward. It is not drawn meanwhile.
        if crate::play_setup::playing(state).is_none() {
            state.incoming_view.clear();
        }
        return;
    };
    let key = key_of(state, name);
    if state.incoming_view.key.as_ref() == Some(&key) {
        return;
    }
    use crate::incoming_job::Answer;
    // Headless runs see the result at once, as with the post job.
    let on_worker = state.post_jobs.background && crate::play_setup::playing(state).is_some();
    let answer = if on_worker { state.incoming_view.job.ask(&state.world, &key) } else { Answer::InWindow };
    let got = match answer {
        Answer::Running => return,
        Answer::Done(got) => got,
        Answer::InWindow => setup_stock_view::incoming_shape(&state.world, &key.0),
    };
    if let Err(why) = &got {
        diag_warn!("incoming stock of {}: not drawn - {why}", key.0);
    }
    let view = &mut state.incoming_view;
    view.measured = view.measured.saturating_add(1);
    view.verts = got.as_ref().ok().map(|s| {
        view.converted = view.converted.saturating_add(1);
        Arc::new(s.mesh.iter().flat_map(|t| [t.a, t.b, t.c].map(|p| [p.x, p.y, p.z].map(crate::interact::ftoz))).collect())
    });
    view.shape = Some(got);
    view.key = Some(key);
}

/// The cached measurement for `name` at this document version, if one
/// stands (the page's box and volume read it rather than re-run the sim).
#[must_use]
pub fn measured(state: &State, name: &str) -> Option<Result<Incoming, String>> {
    let key = state.incoming_view.key.as_ref()?;
    if key.0 != name || key.2 != state.doc_version {
        return None;
    }
    match state.incoming_view.shape.as_ref()? {
        Ok(s) => Some(Ok(s.incoming.clone())),
        Err(why) => Some(Err(why.clone())),
    }
}

/// The sheet to draw this frame: only while still wanted and measured for
/// exactly this key - a stale cache is never drawn.
#[must_use]
pub fn mesh(state: &State) -> Option<&[Triangle]> {
    let name = wanted(state)?;
    if state.incoming_view.key.as_ref() != Some(&key_of(state, name)) {
        return None;
    }
    match state.incoming_view.shape.as_ref()? {
        Ok(s) => Some(&s.mesh),
        Err(_) => None,
    }
}

/// [`mesh`] as the viewport's vertices: the same allocation on each frame of
/// one measurement.
#[must_use]
pub(crate) fn verts(state: &State) -> Option<&Arc<Vec<[f32; 3]>>> {
    mesh(state)?;
    state.incoming_view.verts.as_ref()
}
