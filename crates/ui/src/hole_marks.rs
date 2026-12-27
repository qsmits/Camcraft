//! The open list in operation ink, other assignments in subdued ink.
//! Provenance: CamCraft operation regions and its unselected-path ink.

use std::sync::{Arc, Mutex};

use camcraft_app::drilling::Hole;
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::operation::{
    self, SrcRef,
    hole_proposal::{self, Remaining, Sizes},
};

use crate::egui_app::ground_ink::{Overlay, overlay};
use crate::interact::{MAX_OVERLAY_VERTICES, push_line};
use crate::state::{State, UiTarget};

#[derive(PartialEq)]
struct Key {
    revision: u64,
    history: u64,
    document: u64,
    name: String,
    source: SrcRef,
    bore: bool,
    thread: Option<(Option<f64>, bool)>,
    ink: [f32; 3],
}

#[derive(Default)]
pub(crate) struct Marks {
    pub(crate) sizes: Sizes,
    pub(crate) pending: bool,
    selected: Vec<Hole>,
    pub(crate) lines: Arc<Vec<[f32; 6]>>,
    pub(crate) all_made: bool,
    /// What a Drill says when only holes with a drawn thread are left.
    pub(crate) threads: Option<String>,
}

#[derive(Default)]
pub(crate) struct Cache(Mutex<Option<(Key, Arc<Marks>)>>);

fn ring(out: &mut Vec<[f32; 6]>, h: &Hole, ink: [f32; 3]) {
    const SEGMENTS: usize = 32;
    let point = |i: usize| {
        let (sin, cos) = (std::f64::consts::TAU * i as f64 / SEGMENTS as f64).sin_cos();
        Point3::new(h.xy.x + cos * h.radius, h.xy.y + sin * h.radius, h.entry_z)
    };
    for i in 0..SEGMENTS {
        push_line(out, point(i), point(i + 1), ink);
    }
}

/// The page and the scene share one recognition pass. The display revision
/// watches the operation lists, suppression, tool definitions and model pose.
pub(crate) fn read(state: &State) -> Arc<Marks> {
    let draft = &state.op_ui;
    let selected = hole_proposal::list(&draft.params).unwrap_or_default();
    let key = Key {
        revision: operation::display_revision(&state.world),
        history: state.history.revision().get(),
        document: state.doc_version,
        name: draft.name.clone(),
        source: draft.src(),
        bore: matches!(draft.params, operation::OpParams::Bore { .. }),
        thread: match &draft.params {
            operation::OpParams::Thread { pitch, hand, .. } => Some((*pitch, *hand == camcraft_app::cl::ThreadHand::Right)),
            _ => None,
        },
        ink: overlay(Overlay::Region),
    };
    let mut entry = state
        .frame_cache
        .hole_marks
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((at, marks)) = entry.as_ref()
        && *at == key
        && marks.selected == selected
    {
        return Arc::clone(marks);
    }
    let Some(op) = model::find_by_name(&state.world, &key.name).and_then(|e| model::operation_of(&state.world, &e)) else {
        return Arc::default();
    };
    if operation::hole_scan_pending(&state.world, op.setup.as_deref(), &key.source) {
        return Arc::new(Marks {
            pending: true,
            ..Default::default()
        });
    }
    let remaining = Remaining::read(&state.world, op.setup.as_deref(), &key.source, Some(&key.name), &draft.params);
    let remaining = remaining.openable(&state.world, &key.name, op.setup.as_deref(), &key.source, &draft.params, None, false);
    let mut lines = Vec::new();
    let quiet = key.ink.map(|v| v * crate::path_overlay::OTHERS_DIM);
    for (holes, ink, live) in [(selected, key.ink, true), (remaining.covered.as_slice(), quiet, false)] {
        for h in holes {
            if lines.len() >= MAX_OVERLAY_VERTICES {
                break;
            }
            if h.is_usable() && (live || !selected.iter().any(|k| hole_proposal::same(h, k))) {
                ring(&mut lines, h, ink);
            }
        }
    }
    let marks = Arc::new(Marks {
        lines: Arc::new(lines),
        all_made: remaining.all_made(),
        threads: remaining.threads_line(),
        sizes: remaining.sizes,
        selected: selected.to_vec(),
        pending: false,
    });
    *entry = Some((key, Arc::clone(&marks)));
    marks
}

/// The generation region includes the entire silhouette for gouge checks.
/// While the page of `name` is open, draw the draft's actual mouths in its place.
pub(crate) fn editing(state: &State, name: &str) -> bool {
    state.op_ui.name == name
        && state.properties_shown
        && state.panels_open.properties
        && hole_proposal::list(&state.op_ui.params).is_some()
        && state.pane_target() == UiTarget::Operation(state.op_ui.name.clone())
        && !crate::play_setup::elsewhere(state, &state.op_ui.name)
}

pub(crate) fn draw(state: &State, out: &mut crate::overlay_parts::Overlay) {
    if editing(state, &state.op_ui.name) && !state.hidden_paths.contains(&state.op_ui.name) {
        let _span = crate::frame_cost::span("scene/overlay.holes");
        out.share(&read(state).lines, usize::MAX);
    }
}

/// What a creation or a Detect says about the holes of one operation. It goes
/// with the document, its next change, the operation or the tool.
pub(crate) struct HoleMessage {
    document: u64,
    revision: u64,
    name: String,
    tool: String,
    words: String,
}

impl State {
    pub(crate) fn note_holes(&mut self, name: &str, tool: &str, words: String) {
        self.frame_cache.hole_message = Some(HoleMessage {
            document: self.history.identity(),
            revision: self.doc_version,
            name: name.to_owned(),
            tool: tool.to_owned(),
            words,
        });
    }

    pub(crate) fn hole_message(&self) -> Option<&str> {
        let m = self.frame_cache.hole_message.as_ref()?;
        let holds = m.document == self.history.identity() && m.revision == self.doc_version && m.name == self.op_ui.name && m.tool == self.op_ui.tool;
        holds.then_some(m.words.as_str())
    }
}
