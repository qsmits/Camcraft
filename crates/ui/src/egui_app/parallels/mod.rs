//! Choose a pair or type the desired stock projection. Both UI doors use the
//! vise's own preview and send the same checked placement through history.
//! Provenance: workshop parallels and CamCraft's existing accessory fit.

mod dialog;
mod editor;
pub(super) use dialog::{draft_preview, fit_rows};
pub(crate) use editor::Set;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{AccessoryPlacement, accessory::Preview};
use camcraft_app::fixture_library::{ParallelSize, matching_parallel};
use camcraft_app::units::{self, Unit};
use egui::Ui;

use super::{
    fields,
    issues_card::seat_rows,
    layout::{self, grammar, prop_row},
    vise_card::ABOVE,
};
use crate::state::{CommandKind, State};

fn short(mm: f64, u: Unit) -> String {
    units::len(mm, u, 3).trim_end_matches('0').trim_end_matches('.').into()
}

fn label(h: f64, u: Unit) -> String {
    format!("{} {}", short(h, u), u.suffix())
}

fn section(p: ParallelSize, u: Unit) -> String {
    let len = p.length.map(|v| format!(" × {}", short(v, u))).unwrap_or_default();
    format!("{} × {}{len} {}", short(p.height, u), short(p.thickness, u), u.suffix())
}

fn size(a: &Accessory) -> Option<ParallelSize> {
    let Accessory::Parallels { height, thickness, length, .. } = *a else { return None };
    Some(ParallelSize { height, thickness, length: Some(length) })
}

enum Pick {
    Floor,
    Pair(ParallelSize),
    Other,
}

/// A named size has priority over the automatic height. No rounding of the
/// displayed value enters this comparison.
fn typed(set: &Set, fit: &Preview, above: f64) -> Option<ParallelSize> {
    // A previous setup may have left steps under the bars. Compare the
    // seated result for each size, including its actual contact width.
    let mut best = None;
    for &p in &set.rows {
        let Ok((result, _)) = fit.measure(p) else { continue };
        let delta = above - result;
        if matching_parallel(&[p], p.height + delta).is_some() && best.is_none_or(|(distance, _)| delta.abs() < distance) {
            best = Some((delta.abs(), p));
        }
    }
    // If the listed height only exists in a thickness the vise cannot
    // take, submit that pair for a named refusal. Never silently substitute
    // the default, thinner bar.
    best.map(|(_, p)| p).or_else(|| matching_parallel(&set.rows, above - fit.above_floor).filter(|&p| fit.measure(p).is_err()))
}

const EXAMPLE: &str = "Example set, change it to yours";

fn projection(above: f64, u: Unit) -> String {
    format!("{} above the jaws", units::len(above, u, 3))
}

fn menu(ui: &mut Ui, set: &mut Set, fit: &Preview, u: Unit, shown: &str) -> Option<Pick> {
    let mut pick = None;
    let mut edit = false;
    prop_row(ui, "Parallels", |ui| {
        let w = ui.available_width();
        let r = layout::kit_menu(ui, "parallel-size", shown, w, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = 18.0;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            if ui.add_enabled_ui(fit.pair.is_some(), |ui| ui.selectable_label(shown == "None", "None")).inner.clicked() {
                pick = Some(Pick::Floor);
            }
            if set.starter && set.error.is_none() {
                edit = ui.link(egui::RichText::new(EXAMPLE).small()).clicked();
            }
            let mut rows = set.rows.iter().peekable();
            let mut prev = None;
            while let Some(&p) = rows.next() {
                let repeated = prev == Some(p.height) || rows.peek().is_some_and(|q| q.height == p.height);
                prev = Some(p.height);
                let words = if repeated { section(p, u) } else { label(p.height, u) };
                let row = match fit.measure(p) {
                    Ok((above, _)) => {
                        let result = egui::RichText::new(projection(above, u)).small().weak();
                        ui.add(egui::Button::selectable(false, words).right_text(result))
                    }
                    Err(why) => {
                        let why = if u == Unit::Inches {
                            why.replace("less than 1 mm in", &format!("less than {} in", label(1.0, u)))
                                .replace(&format!("{:.3} mm", p.thickness), &label(p.thickness, u))
                                .replace(&format!("{:.3} mm", fit.opening), &label(fit.opening, u))
                        } else {
                            why
                        };
                        ui.add_enabled(false, egui::Button::selectable(false, format!("{words} · {why}")))
                    }
                };
                if row.on_hover_text(section(p, u)).clicked() {
                    pick = Some(Pick::Pair(p));
                }
            }
            if ui.selectable_label(false, "Other height…").clicked() {
                pick = Some(Pick::Other);
            }
            edit |= ui.add_enabled_ui(set.error.is_none(), |ui| ui.selectable_label(false, "Edit my parallels…")).inner.clicked();
        });
        layout::name_by_row(ui, r);
    });
    if edit {
        set.edit(u);
    }
    if let Some(why) = &set.error {
        super::error_text::error_text(ui, ui.visuals().error_fg_color, why);
    }
    pick
}

fn suggestions(ui: &mut Ui, set: &Set, fit: &Preview, u: Unit, h: f64) -> Option<ParallelSize> {
    let mut nearest = [None; 2];
    for &p in &set.rows {
        let Ok((above, _)) = fit.measure(p) else { continue };
        let mut candidate = Some(((h - p.height).abs(), p, above));
        for best in &mut nearest {
            if candidate.as_ref().is_some_and(|a| best.as_ref().is_none_or(|b: &(f64, ParallelSize, f64)| a.0 < b.0)) {
                std::mem::swap(best, &mut candidate);
            }
        }
    }
    let same = matches!(nearest, [Some((_, a, _)), Some((_, b, _))] if a.height == b.height);
    let mut pick = None;
    for (_, p, above) in nearest.into_iter().flatten() {
        let height = if same { section(p, u) } else { label(p.height, u) };
        let words = format!("{height}: {}", projection(above, u));
        if layout::small_button(ui, words).on_hover_text(section(p, u)).clicked() {
            pick = Some(p);
        }
    }
    pick
}

/// Do not turn each intermediate drag position into a new undo step.
fn committed(ui: &mut Ui, name: &str, field: &str, u: Unit, now: f64) -> Option<f64> {
    let id = ui.make_persistent_id(("parallel-drag", name, field));
    let held = ui.data(|d| d.get_temp::<(f64, f64)>(id)).filter(|(base, _)| *base == now);
    let mut v = held.map_or(now, |(_, value)| value);
    let r = ui.push_id((name, field), |ui| prop_row(ui, field, |ui| fields::num_field(ui, u, &mut v))).inner;
    if r.dragged() || r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, (now, v)));
        None
    } else {
        ui.data_mut(|d| d.remove::<(f64, f64)>(id));
        ((held.is_some() || r.changed()) && (v - now).abs() > 1e-8).then_some(v)
    }
}

/// The free dimensions are independent of the workshop set. Until a
/// height is entered, changes of thickness and length are only a draft.
fn custom(ui: &mut Ui, name: &str, id: egui::Id, u: Unit, pair: Option<ParallelSize>) -> Option<ParallelSize> {
    let mut p = pair.or_else(|| ui.data(|d| d.get_temp::<ParallelSize>(id))).unwrap_or(ParallelSize {
        height: 0.0,
        thickness: 8.0,
        length: None,
    });
    let height = committed(ui, name, "Other height", u, p.height);
    let thickness = committed(ui, name, "Bar thickness", u, p.thickness);
    let length = committed(ui, name, "Bar length", u, p.length.unwrap_or(6.0 * 25.4));
    if height.is_none() && thickness.is_none() && length.is_none() {
        return None;
    }
    p.height = height.unwrap_or(p.height);
    p.thickness = thickness.unwrap_or(p.thickness);
    p.length = length.or(p.length);
    if p.height == 0.0 && height.is_none() {
        ui.data_mut(|d| d.insert_temp(id, p));
        return None;
    }
    ui.data_mut(|d| d.remove::<ParallelSize>(id));
    Some(p)
}

pub(super) fn vise(ui: &mut Ui, state: &mut State, name: &str, setup: Option<String>, u: Unit) {
    let fit = match seat_rows::parallels(state, setup.as_deref(), name) {
        Ok(fit) => fit,
        Err(why) => {
            if seat_rows::box_of(state, setup.as_deref()).is_some() {
                layout::note(ui, why);
            }
            return;
        }
    };
    let path = state.fixture_library_path();
    let set = &mut state.parallel_set;
    set.refresh(path);
    let pair = fit.pair.as_ref().and_then(size);
    let shown = pair.map_or_else(|| "None".to_owned(), |p| label(p.height, u));
    let mut pick = menu(ui, set, &fit, u, &shown);
    let other = ui.make_persistent_id(("other-parallel", name));
    if pick.is_some() {
        ui.data_mut(|d| {
            d.remove::<ParallelSize>(other);
            d.insert_temp(other, matches!(pick, Some(Pick::Other)));
        });
    }
    if ui.data(|d| d.get_temp::<bool>(other)).unwrap_or(false)
        && let Some(p) = custom(ui, name, other, u, pair)
    {
        pick = Some(Pick::Pair(p));
    }
    let actual = fit.current_above;
    let above = committed(ui, name, ABOVE, u, actual);
    if let Some(p) = pair {
        let h = label(p.height, u);
        grammar::result_as(ui, &format!("on parallels of {}", section(p, u)), &format!("{h} parallels"));
        if fit.fixed {
            match fit.measure(p) {
                Ok((seated, _)) if (actual - seated).abs() > 1e-6 => {
                    layout::note(ui, format!("Seat on the stock for {} above the jaws.", label(seated, u)));
                }
                Ok(_) => {
                    layout::note(ui, "Stock edits keep this pair. Above follows.");
                }
                Err(why) => {
                    super::error_text::error_text(ui, ui.visuals().error_fg_color, &why);
                }
            }
        } else if let Some(p) = suggestions(ui, set, &fit, u, p.height) {
            pick = Some(Pick::Pair(p));
        }
    } else {
        grammar::result_as(ui, "on the vise floor · type a height", "on the floor");
    }
    if let Some(value) = above
        && pick.is_none()
    {
        pick = typed(set, &fit, value).map(Pick::Pair);
        ui.data_mut(|d| d.remove::<bool>(other));
    }
    if pick.is_none() && above.is_none() {
        return;
    }
    let vise = name.to_owned();
    let (params, placement) = match pick {
        Some(Pick::Floor) => {
            let Some(params) = fit.pair else { return };
            (params, AccessoryPlacement::ViseFloor { vise })
        }
        Some(Pick::Pair(p)) => (p.accessory(), AccessoryPlacement::FixedParallels { vise, above: None }),
        _ => {
            let (Some(above), Some(params)) = (above, Accessory::default_of("parallels")) else { return };
            (params, AccessoryPlacement::UnderStockInVise { vise, above })
        }
    };
    state.pending.push_back(CommandKind::InsertAccessory { setup, params, placement });
}
