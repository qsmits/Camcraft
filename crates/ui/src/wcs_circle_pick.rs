//! The WCS page's viewport picks: a click on an anchor marker (the box
//! points of the "Anchor on" grid; #1502: or a corner / round-edge centre of the part) and, #739, a click on a circular edge
//! for the "Circle centre" anchor. Both win over the pick mode while
//! armed. The edge resolves through the one pick rule
//! (`feature_click`, edges only, one run per click); the circle itself is
//! the app's shared `pick::circle_centre`, read by the command the click
//! queues - nothing here measures geometry.
//!
//! Provenance: our own routing over our own pick API and commands; no
//! vendor material consulted.

use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::pick::{EdgeUnit, PickKinds};

use crate::feature_click::{Ask, feature_at};
use crate::state::{CommandKind, State};

/// Start collecting an origin anchor and retire incompatible viewport drafts.
pub(crate) fn arm_anchor(state: &mut State) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::WcsAnchor);
    state.wcs_ui.pick_anchor = true;
}

/// Start collecting a circular edge and retire incompatible viewport drafts.
pub(crate) fn arm_circle(state: &mut State) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::WcsCircle);
    state.wcs_ui.pick_circle = true;
}

/// What a circle-centre click takes: feature edges, one run (an arc or a
/// whole round rim) per click.
pub(crate) const CIRCLE_ASK: Ask = Ask { kinds: PickKinds::EDGES, unit: EdgeUnit::Run };

/// What a click beside the anchor markers takes (#1502): the part's own
/// corners (feature points) and the centres of its round edges, one run
/// per click - the same point set the three-points pick offers (#692).
pub(crate) const ANCHOR_ASK: Ask = Ask { kinds: PickKinds { points: true, centres: true, ..PickKinds::POINTS }, unit: EdgeUnit::Run };

/// Anchor-marker hit radius, logical px.
const MARKER_PX: f32 = 12.0;

/// A marker owns the click before the part point underneath it. Beside
/// both, the normal pick mode still applies. A circle pick owns even a miss.
pub(crate) fn visit(state: &mut State, p: [f32; 2], click: bool) -> Option<bool> {
    let circle = state.wcs_ui.pick_circle;
    if !circle {
        if !state.wcs_ui.pick_anchor { return None; }
        if let Some((k, pos)) = crate::interact::anchor_hit(state, p, MARKER_PX) {
            state.pick_preview.mark = Some(crate::interact::Mark::Point(pos));
            if click { crate::wcs_anchor_z::place_cell(state, k, pos); }
            return Some(true);
        }
    }
    let ask = if circle { CIRCLE_ASK } else { ANCHOR_ASK };
    let Some((found, Some(feature))) = feature_at(state, p, ask) else {
        if !circle { return None; }
        if click { *state.status = "no edge under the cursor - pick a circular edge".into(); }
        return Some(false);
    };
    let pick = GeoSel { entity: found.entity.clone(), feature: feature.clone() };
    let valid = match feature {
        FeatureSel::Vertex(_) if !circle => camcraft_app::pick::align::vertex(&state.world, &pick).is_ok(),
        FeatureSel::Chain(_) => camcraft_app::pick::circle_centre(&state.world, &pick).is_ok(),
        _ if !circle => return None,
        _ => false,
    };
    if valid {
        state.hover = Some(crate::feature_click::hover_of(&found, Some(feature)));
    }
    if click {
        if matches!(pick.feature, FeatureSel::Vertex(_)) {
            queue_vertex(state, &pick);
        } else {
            queue_circle(state, pick);
        }
    }
    Some(valid)
}

/// The pane's angles with a new origin, as the one `SetWcs` command.
fn queue_origin(state: &mut State, pos: [f64; 3]) {
    state.pending.push_back(CommandKind::SetWcs {
        pos,
        roll_deg: state.wcs_ui.roll_deg,
        pitch_deg: state.wcs_ui.pitch_deg,
        yaw_deg: state.wcs_ui.yaw_deg,
    });
}

/// Queue the origin onto a picked corner at the pane's angles; a vertex
/// that no longer resolves is refused by name and queues nothing.
pub fn queue_vertex(state: &mut State, pick: &GeoSel) {
    match camcraft_app::pick::align::vertex(&state.world, pick) {
        Ok(pos) => queue_origin(state, pos),
        Err(why) => *state.status = format!("origin not placed: {why}"),
    }
}

/// Queue the origin onto a picked edge's circle centre at the pane's
/// angles; the command refuses a non-circular edge by name.
pub fn queue_circle(state: &mut State, pick: GeoSel) {
    state.pending.push_back(CommandKind::SetWcsCircle {
        pick,
        roll_deg: state.wcs_ui.roll_deg,
        pitch_deg: state.wcs_ui.pitch_deg,
        yaw_deg: state.wcs_ui.yaw_deg,
    });
}
