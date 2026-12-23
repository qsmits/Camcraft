//! Mouths of holes covered by other operations in this setup.
//! Provenance: CamCraft operation regions and its unselected-path ink.

use std::sync::{Arc, Mutex};

use camcraft_app::drilling::Hole;
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::operation::{
    self, SrcRef,
    hole_proposal::{self, Remaining},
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
    ink: [f32; 3],
}

#[derive(Default)]
pub(crate) struct Marks {
    pub(crate) lines: Arc<Vec<[f32; 6]>>,
    pub(crate) all_made: bool,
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
    let key = Key {
        revision: operation::display_revision(&state.world),
        history: state.history.revision().get(),
        document: state.doc_version,
        name: draft.name.clone(),
        source: draft.src(),
        bore: matches!(draft.params, operation::OpParams::Bore { .. }),
        ink: overlay(Overlay::Region).map(|v| v * crate::path_overlay::OTHERS_DIM),
    };
    let mut entry = state.frame_cache.hole_marks.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((at, marks)) = entry.as_ref()
        && *at == key
    {
        return Arc::clone(marks);
    }
    let Some(op) = model::find_by_name(&state.world, &key.name).and_then(|e| model::operation_of(&state.world, &e)) else {
        return Arc::default();
    };
    let remaining = Remaining::read(&state.world, op.setup.as_deref(), &key.source, Some(&key.name), &draft.params);
    let mut lines = Vec::new();
    for h in &remaining.covered {
        if lines.len() >= MAX_OVERLAY_VERTICES {
            break;
        }
        ring(&mut lines, h, key.ink);
    }
    let marks = Arc::new(Marks { lines: Arc::new(lines), all_made: remaining.all_made() });
    *entry = Some((key, Arc::clone(&marks)));
    marks
}

pub(crate) fn draw(state: &State, out: &mut crate::overlay_parts::Overlay) {
    if state.properties_shown
        && state.panels_open.properties
        && hole_proposal::list(&state.op_ui.params).is_some()
        && state.pane_target() == UiTarget::Operation(state.op_ui.name.clone())
        && !crate::play_setup::elsewhere(state, &state.op_ui.name)
    {
        let _span = crate::frame_cost::span("scene/overlay.holes");
        out.share(&read(state).lines, usize::MAX);
    }
}
