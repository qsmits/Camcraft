//! The Setup home's start hole pick (flow slice 51c, #3183): while the Stock
//! group of a wire setup picks, a click in the view states one start hole
//! of the setup. A click on a hole's round edge or its round wall gives the
//! hole's CENTRE (the hole that recognition finds in the clicked model, as
//! the Drill page's Pick holes reads it, `operation::holes_of` and
//! `on_hole_wall`; else the circle of the clicked round edge,
//! `pick::circle_centre`); a click on a flat face gives the clicked point.
//! Anything else is refused by name and stores nothing. Each landed pick is
//! one undoable `SetStartHoles` (queued as `CommandKind::SetupWire`); Esc or
//! the button ends picking. The points are x, y in the frame the view
//! draws, the frame of a Wire Contour's own Start pick.
//!
//! Provenance: our own viewport pick over this repo's pick rule and hole
//! recogniser; threading holes are general wire EDM practice. No vendor
//! material consulted.

use camcraft_app::operation::{self, FeatureSel, GeoSel, SrcRef};
use camcraft_app::pick::{self, EdgeUnit, FeaturePick, PickKinds, PickTarget};
use camcraft_app::setup_start_holes::{self as store, StartHole};
use camcraft_app::{model, setup, units};

use crate::feature_click::{Ask, feature_at};
use crate::setup_wire_edit::SetupWireEdit;
use crate::state::{CommandKind, State};

/// The button of the Start holes row, and its words while it picks.
pub const PICK: &str = "Pick\u{2026}";
pub const STOP: &str = "Stop picking";

/// What a start hole click takes: faces and round edges, one run a click.
const ASK: Ask = Ask { kinds: PickKinds { faces: true, edges: true, points: false, centres: false }, unit: EdgeUnit::Run };
/// The face under the click, when the edge beside it gives no hole.
const FACES: Ask = Ask { kinds: PickKinds { faces: true, edges: false, points: false, centres: false }, unit: EdgeUnit::Run };

/// Two start holes closer than this are one, mm.
pub const SAME_MM: f64 = 1e-3;

/// Arm the pick for the active setup; every other collector stands down.
pub fn arm(state: &mut State) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::StartHoles);
    state.stock_ui.hole_pick = true;
    *state.status = "Picking start holes: click a hole's edge or wall for its centre, or a flat face for a point; Esc ends".into();
}

/// End the pick.
pub fn disarm(state: &mut State) {
    if state.stock_ui.hole_pick {
        state.stock_ui.hole_pick = false;
        state.clear_pick_highlight();
    }
}

/// The row's button: arm, or end.
pub fn toggle(state: &mut State) {
    if state.stock_ui.hole_pick {
        disarm(state);
        *state.status = "Stopped picking start holes".into();
    } else {
        arm(state);
    }
}

/// Whether view clicks go to the start holes now: armed, with the
/// Properties pane showing the setup's Stock group.
#[must_use]
pub fn collecting(state: &State) -> bool {
    state.stock_ui.hole_pick
        && state.panels_open.properties
        && state.properties_shown
        && state.setup_groups.is_open(crate::setup_groups::HomeGroup::Stock)
}

/// A straight edge defers to the underlying level face, for both hover
/// and release. A preview never queues the edit or changes the status.
pub(crate) fn visit(state: &mut State, p: [f32; 2], click: bool) -> bool {
    let Some((found, sel)) = feature_at(state, p, ASK) else {
        if click { *state.status = "no part under the cursor - click a hole's edge or wall, or a flat face".into(); }
        return false;
    };
    // An edge can stay under the pointer while the visible face behind
    // it changes. Key the preview on the actual fallback hit as well.
    let face = if matches!(found.target, PickTarget::Face { .. }) { None } else { feature_at(state, p, FACES) };
    let key = |pick: &FeaturePick, feature: &Option<FeatureSel>| {
        let hit = crate::feature_click::hover_of(pick, feature.clone());
        (hit.entity, hit.feature, hit.facet, pick.at)
    };
    let input = crate::interact::Probe::StartHole(key(&found, &sel), face.as_ref().map(|(f, s)| key(f, s)));
    let resolve = |st: &State| {
        let (hit, feature) = if let Some(face) = face && point_of(st, &found, sel.clone()).is_err() {
            face
        } else {
            (found, sel)
        };
        let command = prepare(st, &hit, feature.clone())?;
        Ok::<_, String>((crate::feature_click::hover_of(&hit, feature), command))
    };
    if !click {
        crate::interact::cached(state, input, |st| resolve(st).ok().map(|(hit, _)| crate::interact::Light::Feature(hit)));
        return state.hover.is_some();
    }
    match resolve(state) {
        Ok((hit, command)) => {
            state.hover = Some(hit);
            state.pending.push_back(command);
            true
        }
        Err(why) => { *state.status = why; false }
    }
}

/// Where a pick puts a start hole: the x, y and, for a hole, its diameter.
fn point_of(state: &State, found: &FeaturePick, sel: Option<FeatureSel>) -> Result<([f64; 2], Option<f64>), String> {
    let w = &state.world;
    if model::find_by_name(w, &found.entity).is_some_and(|e| model::is_fixture(w, &e)) {
        return Err(format!("'{}' is a fixture - click on the part for a start hole", found.entity));
    }
    let [x, y, z] = found.at;
    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
        return Err(format!("that pick on '{}' has no finite position", found.entity));
    }
    let active = setup::active(w);
    // The hole that recognition finds under the click: its wall or a rim.
    let holes = operation::holes_of(w, active.as_deref(), &SrcRef::Entity(found.entity.clone())).unwrap_or_default();
    let on: Vec<_> = holes.iter().filter(|h| operation::on_hole_wall(h, found.at)).collect();
    match on.as_slice() {
        [h] => return Ok(([h.xy.x, h.xy.y], Some(2.0 * h.radius))),
        [_, _, ..] => return Err("that click is on the walls of two holes at once - click on one wall only".into()),
        [] => {}
    }
    let Some(feature) = sel else {
        return Err(format!("the pick on '{}' names no face or edge - try beside it", found.entity));
    };
    let g = GeoSel { entity: found.entity.clone(), feature: feature.clone() };
    if let PickTarget::Face { .. } = found.target {
        return match pick::face_origin(w, &found.entity, feature) {
            Ok(f) if f.plane_z.is_some() => Ok(([x, y], None)),
            Ok(_) => Err("that face is not flat and level - click a hole's edge or wall, or a flat face".into()),
            Err(why) => Err(why.to_owned()),
        };
    }
    // A round edge that recognition does not read as a hole (a rim of a
    // boss, a hole across): its own circle, when it stands upright.
    match pick::circle_centre(w, &g) {
        Ok(c) if c.closed && c.axis[2] > 0.999 => Ok(([c.centre[0], c.centre[1]], Some(c.diameter()))),
        Ok(_) => Err("that edge is no whole upright circle - click a hole's edge or wall, or a flat face".into()),
        Err(why) => Err(format!("that edge gives no centre: {why}")),
    }
}

/// One view hit: a start hole at its centre or point, one undo step.
pub fn take(state: &mut State, found: &FeaturePick, sel: Option<FeatureSel>) {
    match prepare(state, found, sel) {
        Ok(command) => state.pending.push_back(command),
        Err(why) => *state.status = why,
    }
}

fn prepare(state: &State, found: &FeaturePick, sel: Option<FeatureSel>) -> Result<CommandKind, String> {
    let name = setup::active(&state.world).ok_or("start holes belong to a setup - add one first")?;
    let (at, d) = point_of(state, found, sel).map_err(|why| format!("no start hole: {why}"))?;
    // B4: the click is in the setup's frame; a start hole is stored in the part's.
    let Some(part) = camcraft_app::start_hole_tie::in_part(&state.world, Some(&name), at) else {
        return Err(format!("no start hole: the part stands on its side in {name} - its top face's holes are no start there"));
    };
    let mut holes = store::of(&state.world, &name);
    if let Some(i) = holes.iter().position(|h| (h.at[0] - part[0]).hypot(h.at[1] - part[1]) <= SAME_MM) {
        return Err(format!("start hole {} is already there", i + 1));
    }
    holes.push(StartHole { at: part, made_by: None, legacy: false });
    let u = state.units();
    let size = d.map(|d| format!(" \u{d8} {}", units::len(d, u, 3))).unwrap_or_default();
    let said = format!(
        "start hole {} at X {} Y {} {}{size} - {} in {name}",
        holes.len(),
        units::len(at[0], u, 3),
        units::len(at[1], u, 3),
        u.as_str(),
        holes.len()
    );
    Ok(CommandKind::SetupWire(SetupWireEdit::StartHoles { setup: name, holes, said }))
}
