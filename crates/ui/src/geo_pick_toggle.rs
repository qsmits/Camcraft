//! Modifier-click toggle and Select-all for operation geometry picks (#6099):
//! Cmd (macOS) / Ctrl (other systems) adds an unpicked face or vertex, or
//! removes one already in the picked set, in one undo step. Removing the last
//! item falls back to `SrcRef::Stock` (same as `edge_pick::toggle` and the
//! Geometry chip's remove button). `select_all` selects every pickable face,
//! edge run or vertex of the visible part bodies in one undo step so a user
//! can select all and then remove one item.
//!
//! Provenance: our own pick-toggle law over `SetOperationGeometry` and
//! `EditOperationLinks`, conforming to SolidCraft's command-modifier toggle;
//! no vendor material consulted.

mod edges;
pub(crate) use edges::{EdgeJob, PickNote, face_click, outline_button, poll, select_outlines};

use camcraft_app::model;
use camcraft_app::operation::{GeoSel, SrcRef};
use camcraft_app::pick::{self, PickKinds};

use crate::state::{CommandKind, GeoPick, State};

pub(crate) const FIRST_CONTOUR: &str =
    "Nothing picked: the outside of the part. Or click a flat face, a wall or an edge.";

/// The line over a face that the operation took by itself for that outside.
pub(crate) const PROPOSED_CONTOUR: &str =
    "Taken by itself: the outside of the part, from the face below. Click a flat face, a wall or an edge to change it.";

/// A single-ring part can use its bottom face as the proposed outline.
/// The first click still replaces that proposal just like the whole part.
pub(crate) fn proposed_contour(state: &mut State, name: &str, params: &camcraft_app::operation::OpParams, src: &SrcRef) {
    use camcraft_app::operation::{FeatureSel, OpParams};
    if matches!(params, OpParams::Contour { tilt: None, .. })
        && let SrcRef::Selection(items) = src
        && matches!(items.as_slice(), [GeoSel { feature: FeatureSel::Face(_), .. }])
    {
        state.pick_note = Some(PickNote {
            name: name.into(),
            items: items.clone(),
            text: PROPOSED_CONTOUR.into(),
            walls: Vec::new(),
            proposed: true,
        });
    }
}

/// Toggle one face or vertex pick in or out of the open operation's geometry
/// selection (`mods.command` without double-click, #6099). Each change queues
/// one undoable command.
pub(crate) fn toggle_feature_pick(state: &mut State, pick: GeoSel) {
    state.last_pick_entry = None;
    let name = state.op_ui.name.clone();
    if name.is_empty() {
        *state.status = String::from("open an operation first - geometry picks fill the open one");
        return;
    }
    if let Some(target) = state.boundary_pick {
        let mods = crate::boundary_draft::PickMods { toggle: true, close: false };
        crate::boundary_draft::take_pick(state, target, pick, mods);
        return;
    }
    let mut items = model::find_by_name(&state.world, &name)
        .and_then(|e| model::operation_of(&state.world, &e))
        .map_or(Vec::new(), |op| match op.src {
            SrcRef::Selection(items) => items,
            _ => Vec::new(),
        });
    if let Some(idx) = items.iter().position(|g| g.entity == pick.entity && g.feature == pick.feature) {
        let what = pick::geo_label(&state.world, &pick);
        items.remove(idx);
        *state.status = format!("{what} removed from {name}");
        if items.is_empty() {
            let src = camcraft_app::operation::unpicked_source(state.op_ui.params.kind());
            state.pending.push_back(CommandKind::EditOperationLinks { name, tool: None, src: Some(src) });
        } else {
            state.pending.push_back(CommandKind::SetOperationGeometry { name, items });
        }
        return;
    }
    crate::interact::queue_feature_pick_as(state, pick, true, false);
}

/// Select every pickable item of the current pick mode (Faces, Edges, or
/// Vertices) across the visible part bodies as one undoable step (#6099).
pub(crate) fn select_all(state: &mut State) {
    state.last_pick_entry = None;
    let name = state.op_ui.name.clone();
    if name.is_empty() {
        *state.status = String::from("open an operation first - geometry picks fill the open one");
        return;
    }
    let (kinds, what) = match state.geo_pick {
        GeoPick::Face => (PickKinds::FACES, "face"),
        GeoPick::Edge => return edges::start(state, name, false),
        GeoPick::Vertex => (PickKinds::POINTS, "vertex"),
        GeoPick::Model => return,
    };
    let found = pick::all_pickable(&state.world, kinds, |entity| state.hidden_in_view(entity));
    apply(state, name, what, found);
}

fn apply(state: &mut State, name: String, what: &str, mut found: Vec<GeoSel>) {
    if found.is_empty() {
        *state.status = format!("no {what}s to select");
        return;
    }
    // If the operation refuses the full set (for example, vertical walls on a
    // 2D Face or Pocket op), narrow to the items this operation accepts. The
    // accept test resolves each entity once (#7693): one command build per
    // pick froze the window, because every build re-ran the dedupe, the
    // pick check, the sketch and height gates and the area gate.
    if camcraft_app::commands::SetOperationGeometry::new(&state.world, &name, found.clone()).is_err() {
        match camcraft_app::commands::SetOperationGeometry::pick_filter(&state.world, &name) {
            Some(filter) => found.retain(|g| filter.accepts(&state.world, g)),
            None => found.clear(),
        }
        if found.is_empty() {
            *state.status = format!("no {what}s can be selected for {name}");
            return;
        }
    }
    let current = model::find_by_name(&state.world, &name)
        .and_then(|e| model::operation_of(&state.world, &e))
        .map(|op| op.src);
    if current == Some(SrcRef::Selection(found.clone())) {
        *state.status = format!("every {what} is already selected in {name}");
        return;
    }
    let count = found.len();
    *state.status = format!("{count} {what}(s) selected in {name}");
    state.pending.push_back(CommandKind::SetOperationGeometry { name, items: found });
}
