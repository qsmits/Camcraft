//! The setup page's stock source (#320; flow v2 4.3): "As Setup1 leaves it"
//! or "Its own stock", and for the first one the size of the stock that comes
//! in and its state. A pick queues the undoable `SetSetupStockSource`
//! (`CommandKind::SetSetupStockSource`); nothing here writes the world. The
//! first setup shows no choice, and a carry the sim refuses is not offered:
//! its reason is an Issues row (#6300, `stock_reasons`).
//!
//! Provenance: our own page law (issue #320, #343's per-node behaviour);
//! no HSMWorks material consulted.

use egui::{RichText, Ui};

use camcraft_app::setup_stock::{self, Incoming, StockSource};
use camcraft_app::units;

use super::layout::{grid_row, kit_dropdown, name_by_row, prop_grid};
use crate::carried_stock::{self, Carry};
use crate::state::{CommandKind, State};

/// The width of the choice, as the other choices of the group.
const CHOICE_W: f32 = 150.0;

/// Draw the stock-source choice of setup `name`.
pub(super) fn picker(ui: &mut Ui, state: &mut State, name: &str) {
    let (Some(prev), Some(now)) = (setup_stock::previous(&state.world, name), setup_stock::effective(&state.world, name))
    else {
        ui.label(RichText::new("The first setup has no setup before it to take stock from.").weak());
        return;
    };
    let refused = setup_stock::carry_refusal(&state.world, name).is_some();
    // A refused carry is no choice; it shows while it is the one in force.
    let as_left = carried_stock::as_left(&prev);
    let mut choices = Vec::new();
    if !refused || now == StockSource::FromPrevious {
        choices.push((StockSource::FromPrevious, as_left.as_str()));
    }
    choices.push((StockSource::Own, carried_stock::OWN));
    let names: Vec<&str> = choices.iter().map(|(_, n)| *n).collect();
    let was = choices.iter().position(|(s, _)| *s == now).unwrap_or(0);
    let mut at = was;
    let size = (now == StockSource::FromPrevious && !refused).then(|| incoming(ui, state, name));
    let carry = carried_stock::carry(state, name).filter(|_| !refused);
    let mut regenerate = None;
    prop_grid(ui, "setup_stock_source", |ui| {
        grid_row(ui, "Stock", |ui| {
            let r = kit_dropdown(ui, "setup_stock_source_pick", &mut at, &names, CHOICE_W);
            name_by_row(ui, r);
        });
        if let Some(size) = size {
            size_row(ui, state, &prev, size);
        }
        if let Some(carry) = &carry {
            regenerate = grid_row(ui, "State", |ui| state_words(ui, state, carry)).1;
        }
    });
    if let Some((source, _)) = choices.get(at).filter(|_| at != was) {
        state.pending.push_back(CommandKind::SetSetupStockSource { setup: name.to_owned(), source: *source });
    }
    if let Some(prev) = regenerate {
        crate::regenerate_actions::regenerate_stale_of_setup(state, Some(&prev));
    }
    // #6300: a state word only; the reason and the way out are an Issues row.
    match (refused, now) {
        (true, StockSource::FromPrevious) => {
            let ink = super::colorvision::text_inks(ui, &state.session_prefs).error;
            super::error_text::error_text(ui, ink, &format!("Cannot carry what {prev} leaves - see Issues"));
        }
        (true, StockSource::Own) => {
            // A user took the raw block here for a lost carry: say what it is.
            ui.add(egui::Label::new(carried_stock::raw_block(&prev)).wrap());
            ui.label(RichText::new(format!("Cannot take what {prev} leaves - see Issues")).weak());
        }
        (false, _) => {}
    }
}

/// The state of the carried stock, and the setup to regenerate when its link
/// was clicked.
fn state_words(ui: &mut Ui, state: &State, carry: &Carry) -> Option<String> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        match carry {
            Carry::Current(_) => ui.label(carry.words()),
            _ => ui.label(RichText::new(carry.words()).color(super::colorvision::text_inks(ui, &state.session_prefs).warn)),
        }
        .on_hover_text(match carry {
            Carry::OutOfDate(prev) => format!("{prev} has toolpaths that are older than their inputs, or that were refused"),
            Carry::Current(prev) => format!("Each cut of {prev} is generated and current"),
            Carry::Unfinished(prev) => format!("{prev} has operations without a toolpath: their cuts are not in this stock"),
        });
        if let Carry::OutOfDate(prev) = carry
            && !crate::regenerate_actions::stale_of_setup(state, Some(prev)).is_empty()
            && ui.link("Regenerate \u{203a}").on_hover_text(format!("Generate the stale operations of {prev} again")).clicked()
        {
            clicked = Some(prev.clone());
        }
    });
    clicked
}

/// The size of the stock that comes in; where it stands and its volume on hover.
fn size_row(ui: &mut Ui, state: &State, prev: &str, got: Result<Incoming, String>) {
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    grid_row(ui, "Size", |ui| match got {
        Ok(i) => {
            // Two decimals, as the Browser: the measure is a grid cell coarse.
            let [x, y, z] = [0, 1, 2].map(|a| super::browser_stock_dims::dim(i.max[a] - i.min[a], u));
            let place = |a: usize, axis: &str| format!("{axis} {} .. {}", len(i.min[a]), len(i.max[a]));
            ui.label(format!("{x} \u{d7} {y} \u{d7} {z} {}", u.suffix())).on_hover_text(format!(
                "The box around what {prev} leaves: {}, {}, {} {}\nIts volume: {} {}",
                place(0, "X"),
                place(1, "Y"),
                place(2, "Z"),
                u.suffix(),
                units::vol(i.volume, u, 1),
                u.vol_suffix()
            ));
        }
        Err(why) => {
            ui.label(RichText::new("Not known yet").weak()).on_hover_text(why);
        }
    });
}

/// The incoming stock's box and volume, measured once per document
/// version (the program sim is not run every frame): the viewport
/// sheet's measurement when it stands (#406), else measured here.
fn incoming(ui: &Ui, state: &State, name: &str) -> Result<Incoming, String> {
    let id = egui::Id::unique(("setup_incoming_stock", name.to_owned(), state.doc_version));
    // #406: the viewport's sheet measured this version already - one sim.
    let cached = crate::incoming_view::measured(state, name).or_else(|| ui.ctx().data(|d| d.get_temp(id)));
    cached.unwrap_or_else(|| {
        let v = setup_stock::incoming(&state.world, name);
        ui.ctx().data_mut(|d| d.insert_temp(id, v.clone()));
        v
    })
}
