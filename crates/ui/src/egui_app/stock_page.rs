//! The Stock group of the Setup home (the active setup's stock), split out of `pages.rs` and
//! laid out like the WCS page (#1440, after #739): the size first (shape,
//! size, material), the rest in named groups under it. Flow slice 6: the
//! size is the room around the model ("Around the model": Add sides, Add
//! top, Add bottom, with the resulting block under them) or a typed block
//! ("Fixed size"). There is no Apply button: a committed field is one
//! undoable `SetStockPose` (`setup_commit`). A stock that the window proposed
//! says so until the user takes it or sets it (`stock_proposal`).
//! #2015: a row states the stock's workpiece material.
//!
//! Provenance: behaviour specced from published CAM stock-setup practice;
//! the layout is our own over the `layout` form helpers; no vendor material.

use egui::{RichText, Ui};

use camcraft_app::stock::StockShape;
use camcraft_app::units::Unit;
use camcraft_app::{model, setup, stock_fit, stock_proposal};

use crate::state::{CommandKind, ErrorScope, State, StockEdit};

use super::fields::{combo_owned, num};
use super::layout::{Look, Seg, choice_line, grammar, grid_row, group, group_open, kit_segments, prop_grid, prop_row};

/// The two ways to size a box or a cylinder, in the order of the choice.
pub(super) const SIZES: [&str; 2] = ["Around the model", "Fixed size"];
/// What the page says while nobody confirmed the proposed stock, and the
/// button that takes it as it is.
pub(super) const PROPOSED: &str = "Proposed around the model. Operations generate when you use it or set it.";
pub(super) const USE_STOCK: &str = "Use this stock";
/// What the page says while the setup has no stock and no model.
pub(super) const NO_STOCK: &str = "No stock yet. Import a model and a block is proposed around it, or type a size below to set one.";
/// The words of the stock rows by machine (flow slice 51a, flow v2 3.3): a
/// wire machine cuts a plate, a round or a solid, over the same shapes.
pub(super) struct Words {
    pub shapes: [&'static str; 3],
    pub block: [&'static str; 3],
    pub round: [&'static str; 2],
    /// Around the model the plate is one Thickness row (Q3).
    pub plate: bool,
}
pub(super) const MILL: Words = Words { shapes: ["Box", "Cylinder", "From model"], block: ["Length (X)", "Width (Y)", "Height (Z)"], round: ["Diameter", "Height"], plate: false };
pub(super) const WIRE: Words = Words { shapes: ["Plate", "Round", "Solid"], block: ["Length X", "Width Y", "Thickness"], round: ["Diameter", "Thickness"], plate: true };
/// The extra length of a lathe's bar at the chuck side.
pub(super) const CLAMP: &str = "Add to clamp";
/// The sides of a box fitted by a room on each side, in `fit_sides` order.
const SIDES: [&str; 6] = ["Add -X", "Add +X", "Add -Y", "Add +Y", "Add bottom", "Add top"];

/// The stock in one screen: the shape, the size and the material.
pub(super) fn stock_body(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    let active = setup::active(&state.world);
    proposed(ui, state);
    // The walk of 22 Dec: with no stock and no model the numbers below read
    // as a stock that the view did not draw. Say that there is none yet.
    let none = setup::stock_entity(&state.world, active.as_deref()).is_none() && !has_part(state);
    if none {
        ui.add(egui::Label::new(NO_STOCK).wrap());
    }
    shape_row(ui, state, &MILL);
    size_rows(ui, state, u, &MILL);
    let grammar = super::layout::grammar::label_column().is_some();
    if let Some(line) = size_line(state, u) {
        if grammar { super::layout::grammar::line(ui, &line) } else { ui.label(line); }
    }
    // #197: the models' size, beside the numbers it informs.
    match super::stock_info::part_size_lines(&state.world, u) {
        Some([size, extents]) if grammar => {
            super::layout::grammar::line(ui, &size);
            super::layout::hint(ui, &extents);
        }
        Some([size, extents]) => {
            ui.label(RichText::new(size).weak()).on_hover_text(extents);
        }
        None if none => {}
        None => {
            ui.label(RichText::new("No models yet - load one to see its size.").weak());
        }
    }
    super::stock_material_row::stock_material_row(ui, state);
}

/// A proposed stock says so, with the page's one primary button.
pub(super) fn proposed(ui: &mut Ui, state: &mut State) {
    if stock_proposal::of_setup(&state.world, setup::active(&state.world).as_deref()) {
        ui.add(egui::Label::new(PROPOSED).wrap());
        if super::layout::kit_primary(ui, true, USE_STOCK).clicked() {
            state.stock_ui.edit = Some(StockEdit::Confirm);
        }
    }
}

/// What a job needs now and then: the place and the turn, the room on each
/// side, the profiles and the operations made from the stock. The unit is a
/// preference of new projects (D38), not a field of the stock.
pub(super) fn stock_more(ui: &mut Ui, state: &mut State) {
    place_more(ui, state);
    // #1863 / #2679: profiles placed on this stock's top.
    let profiles = group(ui, "Profiles", None, |ui| super::stock_profiles::profiles_group(ui, state));
    if profiles.inner.is_none() && let Some(draft) = &mut state.sketch_ui.text {
        draft.picking = false;
    }
    group(ui, super::stock_quick_op::GROUP, None, |ui| super::stock_quick_op::group_body(ui, state));
    // #3196: face this block to height from numbers, one undo step.
    group(ui, super::stock_face_to_size::GROUP, None, |ui| super::stock_face_to_size::group_body(ui, state));
    // #4476: a Drill, Bore or Thread from a hole pattern, one undo step.
    group(ui, super::stock_quick_op::hole_pattern::GROUP, None, |ui| super::stock_quick_op::hole_pattern::group_body(ui, state));
}

/// The place and the turn of the stock, and its delete: what every machine's
/// stock has behind "Advanced" (a wire plate has no more, flow slice 51a).
pub(super) fn place_more(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    group_open(ui, "Position and rotation", None, false, |ui| position_fields(ui, state, u));
    delete_row(ui, state);
}

/// The edit that a changed size field makes: a fixed size and a model's own
/// shape are the draft as it stands, else the room around the model.
fn edit_of(state: &State) -> StockEdit {
    if state.stock_ui.fixed || state.stock_ui.shape == 2 || !has_part(state) { StockEdit::Pose } else { StockEdit::Fit }
}

fn has_part(state: &State) -> bool {
    stock_fit::part_bounds(&state.world, setup::active(&state.world).as_deref()).is_some()
}

/// The shape choice: a plain line, or a "Shape" row in a grammar card.
pub(super) fn shape_row(ui: &mut Ui, state: &mut State, words: &Words) {
    let before = state.stock_ui.shape;
    let [a, b, c] = words.shapes;
    let opts = [Seg::new(0_i32, a), Seg::new(1, b), Seg::new(2, c)];
    // The milling stock keeps its choice line as before 51a; the wire plate's
    // is a "Shape" row (mockup 23), whose choices keep their own names.
    if words.plate && grammar::label_column().is_some() {
        grammar::plain_row(ui, "Shape", |ui| kit_segments(ui, "Stock shape", &mut state.stock_ui.shape, &opts, Look::Fill));
    } else {
        choice_line(ui, true, |ui| kit_segments(ui, "Stock shape", &mut state.stock_ui.shape, &opts, Look::Inline));
    }
    if state.stock_ui.shape == before {
        return;
    }
    if state.error_for(ErrorScope::Setup).is_some() {
        // A refusal describes the previous shape, including its status echo.
        if let Some((_, msg)) = state.feedback.take()
            && state.status == msg
        {
            *state.status = String::from("ready");
        }
        state.feedback_ctx = None;
        state.feedback_at = None;
        state.feedback_ghost = None;
    }
    if state.stock_ui.shape != 2 {
        state.stock_ui.edit = Some(edit_of(state));
    } else if let Some(source) = sources(state).pop() {
        state.stock_ui.source = source;
        state.stock_ui.edit = Some(StockEdit::Pose);
    }
}

/// A size row: a grammar row inside a grammar card, else a grid row.
fn size_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    if grammar::label_column().is_some() { prop_row(ui, label, add) } else { grid_row(ui, label, add).1 }
}

/// The size of the chosen shape, or the source picker.
pub(super) fn size_rows(ui: &mut Ui, state: &mut State, u: Unit, words: &Words) {
    if state.stock_ui.shape == 2 {
        return source_rows(ui, state);
    }
    let around = has_part(state);
    let mut mode = usize::from(state.stock_ui.fixed || !around);
    // Q3: around the model a plate's Thickness is the stock's height, the room on top only.
    let part_h = stock_fit::part_bounds(&state.world, setup::active(&state.world).as_deref()).map_or(0.0, |b| b.max.z - b.min.z);
    let mut thin = None;
    let lathe = camcraft_app::part_in_spindle::work_kind(&state.world, setup::active(&state.world).as_deref()) == camcraft_app::machine::Kind::Lathe;
    let mut rows = |ui: &mut Ui| {
        if around {
            size_row(ui, "Size", |ui| {
                // R2: in a grammar card the choice fills the field column.
                let w = if grammar::label_column().is_some() { ui.available_width() } else { 150.0 };
                let size = super::layout::kit_dropdown(ui, "stock_size_mode", &mut mode, &SIZES, w);
                super::layout::name_by_row(ui, size)
            });
        }
        let s = &mut state.stock_ui;
        let plate = words.plate && mode == 0 && s.shape == 0;
        // A refused thickness stays in its field, as typed.
        let mut thick = match s.thin {
            Some([typed, _]) if plate => typed,
            _ => part_h + s.fit_sides[4] + s.fit_sides[5],
        };
        let [lx, wy, hz] = words.block;
        let mut fields: Vec<(&str, &mut f64)> = match (mode, s.shape) {
            (1, 1) => vec![(words.round[0], &mut s.diameter), (words.round[1], &mut s.height)],
            (1, _) => vec![(lx, &mut s.dx), (wy, &mut s.dy), (hz, &mut s.dz)],
            (_, 1) if lathe => vec![("Add all round", &mut s.fit_margin), (CLAMP, &mut s.fit_clamp)],
            (_, 1) => vec![("Add all round", &mut s.fit_margin)],
            // Flow slice 52g: a plate has its room around the part too (the
            // bottom stays on the part's bottom: 0).
            _ if plate && s.fit_per_side => {
                let [x0, x1, y0, y1, _, _] = &mut s.fit_sides;
                vec![(SIDES[0], x0), (SIDES[1], x1), (SIDES[2], y0), (SIDES[3], y1), (hz, &mut thick)]
            }
            _ if plate => {
                let [x0, _, _, _, _, _] = &mut s.fit_sides;
                vec![(ADD_SIDES, x0), (hz, &mut thick)]
            }
            _ if s.fit_per_side => SIDES.into_iter().zip(s.fit_sides.iter_mut()).collect(),
            _ => {
                let [x0, _, _, _, bottom, top] = &mut s.fit_sides;
                vec![(ADD_SIDES, x0), ("Add top", top), ("Add bottom", bottom)]
            }
        };
        let was: Vec<u64> = fields.iter().map(|(_, v)| v.to_bits()).collect();
        let mut field = None;
        for (label, v) in &mut fields {
            field = Some(size_row(ui, label, |ui| super::fields::num_rect(ui, u, v)));
        }
        let edited = fields.iter().zip(was).any(|((_, v), was)| v.to_bits() != was);
        drop(fields);
        if plate {
            s.fit_sides[4] = 0.0;
        }
        let top = thick - part_h - s.fit_sides[4];
        if edited && plate && !s.fit_per_side {
            let side = s.fit_sides[0];
            s.fit_sides[..4].fill(side);
        }
        if edited && plate {
            // A plate thinner than the part is refused by name, never clamped.
            if top.is_finite() && top >= 0.0 {
                (s.fit_sides[5], s.edit, s.thin) = (top, Some(StockEdit::Fit), None);
            } else {
                thin = Some(part_h + s.fit_sides[4]);
                s.thin = Some([thick, part_h + s.fit_sides[4]]);
            }
        } else if edited {
            if mode == 0 && s.shape == 0 && !s.fit_per_side {
                let side = s.fit_sides[0];
                s.fit_sides[..4].fill(side);
            }
            s.edit = Some(if mode == 0 { StockEdit::Fit } else { StockEdit::Pose });
        }
        if !plate {
            s.thin = None;
        }
        // The refusal stands at its field: the kit's flagged outline and one line.
        if let (Some([_, least]), Some(field)) = (s.thin, field) {
            thin_mark(ui, field, least, u);
        }
    };
    if grammar::label_column().is_some() { rows(ui) } else { prop_grid(ui, "stock_size_grid", rows) }
    if lathe && mode == 0 && state.stock_ui.shape == 1 && state.stock_ui.fit_clamp > 0.0 {
        grammar::fact(ui, &format!("= {} {} to clamp, at the chuck side", super::stock_info::shown_len(state.stock_ui.fit_clamp, u), u.suffix()));
    }
    if let Some(min) = thin {
        *state.status = format!("The plate must be at least {} {} thick: the part stands that high", super::stock_info::shown_len(min, u), u.suffix());
    }
    if around && (mode == 1) != state.stock_ui.fixed {
        state.stock_ui.fixed = mode == 1;
        // "Around the model" is the block around the model from here on; the
        // step to "Fixed size" keeps the block and opens its numbers.
        if mode == 0 {
            state.stock_ui.edit = Some(StockEdit::Fit);
        }
    }
    if mode == 0 && state.stock_ui.shape == 0 {
        let r = if grammar::label_column().is_some() {
            super::layout::check_row(ui, "Each side on its own", &mut state.stock_ui.fit_per_side)
        } else {
            ui.checkbox(&mut state.stock_ui.fit_per_side, "Each side on its own")
        };
        r.on_hover_text("A room of its own on each side of the box"); // #198
    }
}

/// The row of the room on every side (milling and a wire's plate).
pub(super) const ADD_SIDES: &str = "Add sides";

/// The row of a plate's thickness, where its refusal stands (Issues fix key).
pub(super) const THICKNESS: &str = "Thickness";

/// The line under a refused thickness.
pub(super) fn thin_line(least: f64, u: Unit) -> String {
    format!("At least {} {} (the part)", super::stock_info::shown_len(least, u), u.suffix())
}

#[cfg(test)]
thread_local! {
    static THIN_DRAWN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Whether a refused thickness drew its outline since the last call (tests).
#[cfg(test)]
pub(super) fn thin_drawn() -> Option<bool> {
    THIN_DRAWN.with(std::cell::Cell::take)
}

/// The refusal at the field: the warning outline of the kit's
/// `checked_field` round the field, then its line in the field column.
fn thin_mark(ui: &mut Ui, field: egui::Rect, least: f64, u: Unit) {
    let t = solidcraft_theme::Tokens::get();
    ui.painter().rect_stroke(field, t.control_radius, egui::Stroke::new(1.5, t.warning), egui::StrokeKind::Inside);
    grammar::warning(ui, &thin_line(least, u));
    #[cfg(test)]
    THIN_DRAWN.with(|d| d.set(Some(true)));
}

/// The parts that can be the stock, as the op Source picker: no fixture.
fn sources(state: &State) -> Vec<String> {
    model::model_entities(&state.world).into_iter().filter(|(_, e)| !model::is_fixture(&state.world, e)).map(|(n, _)| n).collect()
}

fn source_rows(ui: &mut Ui, state: &mut State) {
    let models = sources(state);
    if models.is_empty() {
        ui.label("No models to take stock from.");
        // The raw-stock row (and its hint) shows with no models too.
        super::raw_stock_row::raw_stock_row(ui, state);
        return;
    }
    prop_grid(ui, "stock_source_grid", |ui| {
        grid_row(ui, "Source", |ui| {
            let mut idx = models.iter().position(|m| *m == state.stock_ui.source).unwrap_or(models.len() - 1);
            let before = idx;
            combo_owned(ui, "stk_src", &mut idx, &models);
            // #3261: the draft holds the part the picker shows. Only a pick
            // is an edit: a page that opens changes no stock.
            if let Some(shown) = models.get(idx).or(models.last())
                && state.stock_ui.source != *shown
            {
                state.stock_ui.source = shown.clone();
                if idx != before {
                    state.stock_ui.edit = Some(StockEdit::Pose);
                }
            }
        });
    });
    super::raw_stock_row::raw_stock_row(ui, state);
}

/// The result line: "= 89.000 × 200.000 × 24.000 mm", read off the document.
fn size_line(state: &State, u: Unit) -> Option<String> {
    let active = setup::active(&state.world);
    let e = setup::stock_entity(&state.world, active.as_deref())?;
    let len = |v: f64| super::stock_info::shown_len(v, u);
    Some(match model::stock_def_of(&state.world, &e)? {
        StockShape::Box { dx, dy, dz } => format!("= {} \u{d7} {} \u{d7} {} {}", len(dx), len(dy), len(dz), u.suffix()),
        StockShape::Cylinder { diameter, height } => format!("= \u{d8} {} \u{d7} {} {}", len(diameter), len(height), u.suffix()),
        StockShape::FromModel { source } => format!("= the shape of {source}"),
    })
}

fn position_fields(ui: &mut Ui, state: &mut State, u: Unit) {
    // Around the model the place follows from the parts; the turn does not.
    let edit = edit_of(state);
    if edit == StockEdit::Pose {
        prop_grid(ui, "stock_position_grid", |ui| {
            let s = &mut state.stock_ui;
            let was = [s.x, s.y, s.z].map(f64::to_bits);
            for (label, v) in [("X center", &mut s.x), ("Y center", &mut s.y), ("Z bottom", &mut s.z)] {
                grid_row(ui, label, |ui| num(ui, u, v));
            }
            if [s.x, s.y, s.z].map(f64::to_bits) != was {
                s.edit = Some(StockEdit::Pose);
            }
        });
    }
    let was = (state.stock_ui.axis, state.stock_ui.angles_deg.map(f64::to_bits));
    super::stock_axis_rows::axis_rows(ui, &mut state.stock_ui);
    // Custom opens its angles; the turn changes with the first one.
    let now = (state.stock_ui.axis, state.stock_ui.angles_deg.map(f64::to_bits));
    if now != was {
        state.stock_ui.edit = Some(edit);
    }
}

fn delete_row(ui: &mut Ui, state: &mut State) {
    // The page edits the ACTIVE setup's stock entity (M3.2 A): with no
    // setups in the document this resolves to the old global "Stock".
    let active = setup::active(&state.world);
    if setup::stock_entity(&state.world, active.as_deref()).is_some() && super::layout::button(ui, "Delete stock").clicked() {
        let name = setup::stock_entity_name(&state.world, active.as_deref());
        state.pending.push_back(CommandKind::DeleteByName(name));
    }
}
