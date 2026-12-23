//! Workholding slice 42k: a shank holder's rows in the Workholding group:
//! the shank's length, the turn of its key, the part seat and the
//! holder's height, with the other figures in a fold. A typed
//! length lands at once as one `SetAccessory` (no Apply button); a turn of
//! the key is one undo step that turns the part with the shank
//! (`shank_turn::plan`). A holder that does not stand under the stock says
//! so, with the button that seats it. The work zero stays the user's own
//! choice, and the row says that too.
//! Provenance: our own layout over our own commands and the SolidCraft kit
//! (workholding DESIGN 5a, card grammar); no HSMWorks material involved.

use egui::Ui;
use solidcraft_ui_kit::{CheckStatus, Text, check_status_line, text};

use camcraft_app::accessory::shank::seat_under;
use camcraft_app::accessory::{Accessory, ShankHolder};
use camcraft_app::commands::{SetAccessory, shank_turn};
use camcraft_app::units::{Unit, len};
use camcraft_app::{fixture, model};

use super::fields::num_row;
use super::layout::{Look, Seg, button, grammar, kit_segments, prop_row};
use crate::state::{CommandKind, ErrorScope, State, euler_deg};

/// The row's words for the seat.
pub(crate) const SEAT: &str = "Shank end, centre";
/// The button that stands a holder under the stock.
pub(crate) const SEAT_IT: &str = "Seat under the stock";
/// What the holder does not do.
pub(crate) const ZERO: &str = "The work zero is your own choice in the Work zero group: the holder does not set it.";

/// The fold of the other figures.
pub(crate) const FIGURES: &str = "Block and shank";

/// The turns the segments offer, and their words.
const TURNS: [(u32, &str); 4] = [(0, "0°"), (90, "90°"), (180, "180°"), (270, "270°")];

fn mm(v: f64, u: Unit) -> String {
    format!("{} {}", len(v, u, 3), u.suffix())
}

/// The key's positions as segments, for the dialog, the library editor and
/// the row: "0°", "180°" or "90°" from one position to the next.
pub(crate) fn key_positions(ui: &mut Ui, n: &mut u32) {
    let opts = [Seg::new(1, "0°"), Seg::new(2, "180°"), Seg::new(4, "90°")];
    prop_row(ui, "Key turns every", |ui| kit_segments(ui, "Key turns every", n, &opts, Look::Fill));
}

/// Draw the rows of shank holder `name`, `live` as it stands now.
pub(super) fn rows(ui: &mut Ui, state: &mut State, name: &str, live: &ShankHolder) {
    let u = state.units();
    let Some(entity) = model::find_by_name(&state.world, name) else { return };
    let setup = fixture::def_of(&state.world, &entity).and_then(|d| d.setup).or_else(|| camcraft_app::setup::active(&state.world));
    let pose = model::transform_of(&state.world, &entity).unwrap_or_default();
    let mut turn = live.key_turn;
    let whole = Accessory::ShankHolder(*live);
    if let Accessory::ShankHolder(d) = state.accessory_size_draft(name, &whole) {
        prop_row(ui, "Shank length", |ui| num_row(ui, u, &mut d.shank_length));
        key_turn(ui, live, &mut turn);
        grammar::value(ui, "Part seat", SEAT);
        grammar::value(ui, "Holder height", &mm(live.height(), u));
        grammar::fold_as(ui, ("shank-figures", name), FIGURES, &[], |ui| {
            for (key, label, v) in d.dims_mut() {
                if key != "shank_length" {
                    prop_row(ui, label, |ui| num_row(ui, u, v));
                }
            }
            key_positions(ui, &mut d.key_positions);
        });
    }
    seat(ui, state, name, setup.as_deref(), &pose);
    text(ui, ZERO, Text::Note("shank-work-zero"));
    let turning = turn != live.key_turn;
    if land(ui, state, name, &whole, turning) && turning {
        turn_shank(state, name, turn);
    }
}

fn key_turn(ui: &mut Ui, live: &ShankHolder, turn: &mut u32) {
    let opts = TURNS.map(|(deg, words)| Seg::new(deg, words).off((!live.permits(deg)).then_some("The key of this holder does not permit this turn")));
    prop_row(ui, "Key turn", |ui| kit_segments(ui, "Key turn", turn, &opts, Look::Fill));
}

/// A typed figure lands when no button is down (a drag is one edit), or
/// before the turn that the same click asks for: the turn then reads the
/// typed figures. The draft goes with it, so a refused figure shows the live
/// one again. False when the figure is refused and the turn must not run.
fn land(ui: &Ui, state: &mut State, name: &str, live: &Accessory, turning: bool) -> bool {
    let typed = state.accessory_size_draft(name, live).clone();
    if typed == *live || (!turning && ui.input(|i| i.pointer.any_down())) {
        return true;
    }
    state.accessory_sizes.remove(name);
    if !turning {
        state.pending.push_back(CommandKind::SetAccessory { name: name.to_owned(), params: typed });
        return true;
    }
    match SetAccessory::new(&state.world, name, typed) {
        Ok(c) => {
            state.execute_edit(c);
            true
        }
        Err(why) => {
            state.refuse(ErrorScope::Setup, format!("accessory not changed: {why}"));
            false
        }
    }
}

/// Whether the holder stands under the stock, and the way to seat it.
fn seat(ui: &mut Ui, state: &mut State, name: &str, setup: Option<&str>, pose: &camcraft_app::schema::Location) {
    // A carried setup: the stock that reaches it, measured once for each
    // document version, not on every frame.
    let carried = shank_turn::takes_incoming(&state.world, setup);
    let at = match &carried {
        Some(from) => super::setup_stock_pick::incoming(ui, state, from).ok().and_then(|i| seat_under(&shank_turn::box_of(&i)).ok()),
        None => shank_turn::seat(&state.world, setup).ok(),
    };
    let Some(at) = at else {
        let words = if carried.is_some() { "The stock that reaches this setup is not known yet" } else { "No stock yet: it stands where it was placed" };
        check_status_line(ui, "shank-seat", words, CheckStatus::Warning);
        return;
    };
    if shank_turn::stands_at(at, pose) {
        check_status_line(ui, "shank-seat", "Under the middle of the stock", CheckStatus::Ok);
        return;
    }
    check_status_line(ui, "shank-seat", "Not under the middle of the stock", CheckStatus::Warning);
    if button(ui, SEAT_IT).on_hover_text("Stand the holder upright with the end of the shank under the middle of the stock").clicked() {
        let yaw_deg = euler_deg(pose.rot)[2];
        state.pending.push_back(CommandKind::MoveFixture { name: name.to_owned(), pos: [at.x, at.y, at.z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg });
    }
}

/// Turn the shank, one undo step; a refusal names itself.
fn turn_shank(state: &mut State, name: &str, turn: u32) {
    match shank_turn::plan(&state.world, name, turn) {
        Ok(batch) => {
            state.execute_edit(batch);
            *state.status = format!("{name}: the shank and the part stand at {turn}°");
        }
        Err(why) => state.refuse(ErrorScope::Setup, format!("shank not turned: {why}")),
    }
}

#[cfg(test)]
#[path = "fixture_shank_rows_tests.rs"]
mod tests;
