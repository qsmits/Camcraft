//! The Setup home's start hole pick (flow slice 51c, #3183): while the Stock
//! group of a wire setup picks, a click in the view states one start hole
//! of the setup. A click on a hole's round edge or its round wall gives the
//! hole's CENTRE (the hole that recognition finds in the clicked model, as
//! the Drill page's Pick holes reads it, `operation::holes_of` and
//! `on_hole_wall`; else the circle of the clicked round edge,
//! `pick::circle_centre`); a click on the wall or the edge of an opening
//! through the part, or in its empty space, gives the place of the hole in
//! that opening (flow slice 52h, `start_hole_room`): its middle, or the point
//! with the most room; a click on a flat face gives the clicked point.
//! Anything else is refused by name and stores nothing. Each landed pick, and
//! each typed X and Y ([`add_typed`]), is one undoable `SetStartHoles` (queued
//! as `CommandKind::SetupWire`), which refuses a hole that cuts a finished
//! wall; Esc or the button ends picking. The points are x, y in the frame the
//! view draws, the frame of a Wire Contour's own Start pick.
//!
//! A click in empty space hits no face, or the table or the stock behind the
//! opening: the cursor's ray is read where it goes through the plane of the
//! top of each part, against the loops of the part there.
//!
//! Provenance: our own viewport pick over this repo's pick rule and hole
//! recogniser; threading holes are general wire EDM practice. No vendor
//! material consulted.

use camcraft_app::operation::{self, FeatureSel, GeoSel, SrcRef};
use camcraft_app::pick::{self, EdgeUnit, FeaturePick, PickKinds, PickTarget};
use camcraft_app::setup_start_holes::{self as store, StartHole};
use camcraft_app::start_hole_room::{self as room, Opening, PartShape};
use camcraft_app::{model, setup, setup_align, units};

use crate::feature_click::{Ask, feature_at};
use crate::setup_wire_edit::SetupWireEdit;
use crate::start_exit_pick::Seg;
use crate::state::{CommandKind, State, UiTarget};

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
    *state.status = "Picking start holes: click in an opening of the part or on its wall, on a hole for its centre, or on a flat face for a point; Esc ends".into();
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

/// A view click while the pick collects; `false` leaves it to the others.
pub(crate) fn take_click(state: &mut State, p: [f32; 2]) -> bool {
    if !collecting(state) {
        return false;
    }
    let hit = feature_at(state, p, ASK);
    let found = match on_round_hole(state, hit.as_ref()) {
        Some(at) => at,
        None => match opening_under(state, p, hit.as_ref()) {
            Some((part, opening)) => in_opening(state, &part, &opening),
            None => on_face(state, p, hit),
        },
    };
    match found {
        Ok(spot) => store_hole(state, spot),
        Err(why) => *state.status = format!("no start hole: {why}"),
    }
    true
}

/// What a click may land on, for a refusal.
const WHERE: &str = "click in an opening through the part, on its wall or edge, or on a flat face";

/// A place for a start hole, and the words that say what it is.
struct Spot {
    at: [f64; 2],
    words: String,
}

fn part_named(state: &State, name: &str) -> bool {
    model::find_by_name(&state.world, name).is_some_and(|e| setup_align::is_part(&state.world, &e))
}

/// A pick on the wall or the rim of a hole that recognition finds; `None`
/// for each other pick.
fn on_round_hole(state: &State, hit: Option<&(FeaturePick, Option<FeatureSel>)>) -> Option<Result<Spot, String>> {
    let (found, _) = hit.filter(|(f, _)| part_named(state, &f.entity))?;
    round_hole(state, found).map(|r| r.map(|(at, d)| centre(state, at, d)))
}

fn centre(state: &State, at: [f64; 2], d: f64) -> Spot {
    Spot { at, words: format!(" \u{d8} {}", units::len(d, state.units(), 3)) }
}

/// Whether the picked face is flat and level.
fn is_level(state: &State, found: &FeaturePick, sel: Option<&FeatureSel>) -> bool {
    matches!(found.target, PickTarget::Face { .. })
        && sel.is_some_and(|s| pick::face_origin(&state.world, &found.entity, s.clone()).is_ok_and(|f| f.plane_z.is_some()))
}

/// The opening that a click means: the one whose wall or edge it hits, else
/// the one that the cursor's ray goes through at the top of a part. A thing
/// that stands before that top, or a level face of the part itself, is what
/// the user sees there: no opening.
fn opening_under(state: &State, p: [f32; 2], hit: Option<&(FeaturePick, Option<FeatureSel>)>) -> Option<(PartShape, Opening)> {
    let w = &state.world;
    let active = setup::active(w);
    let own = hit.filter(|(f, _)| part_named(state, &f.entity));
    let level = own.is_some_and(|(f, s)| is_level(state, f, s.as_ref()));
    if let Some((f, _)) = own.filter(|_| !level)
        && let Ok(part) = room::shape(w, active.as_deref(), &f.entity)
        && let Some(o) = part.at_wall([f.at[0], f.at[1]]).cloned()
    {
        return Some((part, o));
    }
    let (from, dir) = crate::interact::ray_at(state, p)?;
    let ahead = state.cam.projection == crate::viewport::ProjectionMode::Perspective;
    let before = hit.filter(|(f, _)| !model::find_by_name(w, &f.entity).is_some_and(|e| model::stock_def_of(w, &e).is_some())).map(|(f, _)| f.at[2]);
    let mut best: Option<(PartShape, Opening)> = None;
    for (name, _) in model::model_entities(w).into_iter().filter(|(n, e)| setup_align::is_part(w, e) && !state.hidden_in_view(n)) {
        if level && own.is_some_and(|(f, _)| f.entity == name) {
            continue;
        }
        let Ok(part) = room::shape(w, active.as_deref(), &name) else { continue };
        let t = (part.top - from[2]) / dir[2];
        if !t.is_finite() || (ahead && t <= 0.0) || before.is_some_and(|z| z > part.top + SAME_MM) {
            continue;
        }
        let xy = [from[0] + t * dir[0], from[1] + t * dir[1]];
        if best.as_ref().is_none_or(|(b, _)| part.top > b.top)
            && let Some(o) = part.under(xy).cloned()
        {
            best = Some((part, o));
        }
    }
    best
}

/// The place of the start hole in an opening.
fn in_opening(state: &State, part: &PartShape, opening: &Opening) -> Result<Spot, String> {
    let w = &state.world;
    let at = room::place(w, setup::active(w).as_deref(), part, opening, state.stock_ui.hole_d)?;
    Ok(match at.round {
        Some(d) => centre(state, at.at, d),
        None => Spot { at: at.at, words: format!(", {} from the wall of the opening", units::len(at.room, state.units(), 3)) },
    })
}

/// A flat face gives the clicked point, a round edge its centre. A click near
/// a straight edge of a flat face takes the face.
fn on_face(state: &State, p: [f32; 2], hit: Option<(FeaturePick, Option<FeatureSel>)>) -> Result<Spot, String> {
    let hit = match hit {
        Some((f, s)) if !matches!(f.target, PickTarget::Face { .. }) && point_of(state, &f, s.clone()).is_err() => feature_at(state, p, FACES).or(Some((f, s))),
        hit => hit,
    };
    let (found, sel) = hit.ok_or_else(|| format!("no part under the cursor - {WHERE}"))?;
    let (at, d) = point_of(state, &found, sel)?;
    Ok(match d {
        Some(d) => centre(state, at, d),
        None => Spot { at, words: String::new() },
    })
}

/// The centre and the diameter of the recognised hole whose wall or rim the
/// pick is on.
fn round_hole(state: &State, found: &FeaturePick) -> Option<Result<([f64; 2], f64), String>> {
    let w = &state.world;
    let holes = operation::holes_of(w, setup::active(w).as_deref(), &SrcRef::Entity(found.entity.clone())).unwrap_or_default();
    let on: Vec<_> = holes.iter().filter(|h| operation::on_hole_wall(h, found.at)).collect();
    match on.as_slice() {
        [] => None,
        [h] => Some(Ok(([h.xy.x, h.xy.y], 2.0 * h.radius))),
        _ => Some(Err("that click is on the walls of two holes at once - click on one wall only".into())),
    }
}

/// The screen marks of the start holes of the setup whose page is open: a
/// diamond at each, at the top of the part.
pub(crate) fn marks(state: &State, aspect: f64) -> Vec<Seg> {
    let mut out = Vec::new();
    let UiTarget::SetupNode(name, _) = state.pane_target() else { return out };
    if !(state.panels_open.properties && state.properties_shown) {
        return out;
    }
    let holes = store::of(&state.world, &name);
    let Some(part) = (!holes.is_empty()).then(|| setup_align::part_aabb_in(&state.world, Some(&name))).flatten() else { return out };
    let mvp = state.cam.mvp(aspect);
    for h in &holes {
        crate::vertex_pick::vertex_marker(&mvp, [h.at[0], h.at[1], part.max.z], aspect, &mut out);
    }
    out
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
    let Some(feature) = sel else {
        return Err(format!("the pick on '{}' names no face or edge - try beside it", found.entity));
    };
    let g = GeoSel { entity: found.entity.clone(), feature: feature.clone() };
    if let PickTarget::Face { .. } = found.target {
        return match pick::face_origin(w, &found.entity, feature) {
            Ok(f) if f.plane_z.is_some() => Ok(([x, y], None)),
            Ok(_) => Err(format!("that face is not flat and level, and it is no wall of an opening through the part - {WHERE}")),
            Err(why) => Err(why.to_owned()),
        };
    }
    // A round edge that recognition does not read as a hole (a rim of a
    // boss, a hole across): its own circle, when it stands upright.
    match pick::circle_centre(w, &g) {
        Ok(c) if c.closed && c.axis[2] > 0.999 => Ok(([c.centre[0], c.centre[1]], Some(c.diameter()))),
        Ok(_) => Err(format!("that edge is no whole upright circle, and it is no edge of an opening through the part - {WHERE}")),
        Err(why) => Err(format!("that edge gives no centre: {why}")),
    }
}

/// The X and Y typed in the row: a start hole there, one undo step.
pub fn add_typed(state: &mut State) {
    let at = state.stock_ui.hole_xy;
    store_hole(state, Spot { at, words: String::new() });
}

/// Queue a start hole at `spot` for the active setup, one undo step.
fn store_hole(state: &mut State, spot: Spot) {
    let Some(name) = setup::active(&state.world) else {
        *state.status = "start holes belong to a setup - add one first".into();
        return;
    };
    let Spot { at, words } = spot;
    let mut holes = store::of(&state.world, &name);
    if let Some(i) = holes.iter().position(|h| (h.at[0] - at[0]).hypot(h.at[1] - at[1]) <= SAME_MM) {
        *state.status = format!("start hole {} is already there", i + 1);
        return;
    }
    holes.push(StartHole { at, made_by: None });
    let u = state.units();
    let said = format!(
        "start hole {} at X {} Y {} {}{words} - {} in {name}",
        holes.len(),
        units::len(at[0], u, 3),
        units::len(at[1], u, 3),
        u.as_str(),
        holes.len()
    );
    let diameter = state.stock_ui.hole_d;
    state.pending.push_back(CommandKind::SetupWire(SetupWireEdit::StartHoles { setup: name, holes, diameter, said }));
}
