//! The Wire Contour's pass plan as one table (flow slice 52b, frame 24 of
//! flow v2): Cut, Condition, Offset and a row menu, in cut order - the main
//! cut, the stop that cuts the tabs off (only with tabs), then each skim.
//! Offset is the wire radius plus the condition's spark gap. A skim's
//! menu reverses, moves or removes it; "Add skim" proposes the next skim or
//! finish condition whose offset is not larger than the last pass's (Q8).
//! Each edit changes the page draft; Apply makes it one undoable command.
//! The table shows only what the command door admits: while skims and tabs
//! are refused together, the door says so by name.
//!
//! Provenance: our own UI over our own wire parameters (general wire EDM
//! practice: offset = wire radius + spark gap, skims step toward the
//! profile); no vendor text.

use egui::Ui;
use solidcraft_ui_kit::{Column, Item, Menu, Text, table_fitted};

use camcraft_app::machine::{self, Kind};
use camcraft_app::operation::{SKIMS_MAX, WireContourOp, WireSkim};
use camcraft_app::units::{self, Unit};
use camcraft_app::world::World;

use super::super::kit_table::{Face, button_width, cell_width};
use super::super::layout::kit_button;

/// The group's button.
pub(crate) const ADD: &str = "Add skim";
/// A skim row's menu is named "<cut> actions".
pub(crate) const ROW_MENU: &str = "actions";
/// Why "Add skim" is off on an Agie post.
pub(crate) const AGIE_OFF: &str = "the control runs the trims from its technology";
/// Why "Add skim" is off with tabs: the command door refuses skims together
/// with tabs (until the tab cut and the skims are planned together).
pub(crate) const TABS_OFF: &str = "skims and tabs are not cut together yet";
/// Why "Add skim" is off at the limit.
pub(crate) const FULL: &str = "16 skims at most";
/// An offset that the machine file does not state.
const NOT_STATED: &str = "not stated";
/// Two wires are the same within this, mm (`machine::WIRE_MATCH_MM`).
const SAME_WIRE: f64 = 0.001;

/// One machine condition, as the plan reads it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cond {
    pub id: String,
    pub gap: Option<f64>,
    pub wire: Option<f64>,
    pub role: String,
}

/// The conditions of the setup's wire EDM, in the file's order.
pub(crate) fn conditions(world: &World, setup: Option<&str>) -> Vec<Cond> {
    machine::of_setup(world, setup)
        .1
        .filter(|m| machine::kind(Some(m)) == Kind::WireEdm)
        .and_then(|m| m.edm)
        .map(|e| e.conditions.into_iter().map(|c| Cond { id: c.id, gap: c.gap, wire: c.wire_diameter, role: c.role }).collect())
        .unwrap_or_default()
}

/// One row of the plan, in cut order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cut {
    Main,
    /// The program stop that cuts the tabs off (only with tabs).
    Stop,
    Skim(usize),
}

/// The rows of `w`, in cut order.
pub(crate) fn cuts(w: &WireContourOp) -> Vec<Cut> {
    let mut v = vec![Cut::Main];
    if w.tabs.is_some() {
        v.push(Cut::Stop);
    }
    v.extend((0..w.skims.len()).map(Cut::Skim));
    v
}

/// The words of the Cut column.
pub(crate) fn cut_name(w: &WireContourOp, cut: Cut) -> String {
    match cut {
        Cut::Main => "Main cut".to_owned(),
        Cut::Stop => "Stop \u{b7} cut off tab".to_owned(),
        Cut::Skim(i) if w.skims.get(i).is_some_and(|s| s.reverse) => format!("Skim {} \u{b7} reverse", i + 1),
        Cut::Skim(i) => format!("Skim {}", i + 1),
    }
}

/// The accessible name of a row's condition dropdown.
pub(crate) fn condition_name(cut: Cut) -> String {
    match cut {
        Cut::Main => "Main cut condition".to_owned(),
        Cut::Stop => "Tab cut-off condition".to_owned(),
        Cut::Skim(i) => format!("Skim {} condition", i + 1),
    }
}

/// The condition id of a row.
pub(crate) fn condition(w: &WireContourOp, cut: Cut) -> &str {
    match cut {
        Cut::Main => &w.condition,
        Cut::Stop => w.tabs.as_ref().map_or("", |t| t.cutoff_condition.as_str()),
        Cut::Skim(i) => w.skims.get(i).map_or("", |s| s.condition.as_str()),
    }
}

fn condition_mut(w: &mut WireContourOp, cut: Cut) -> Option<&mut String> {
    match cut {
        Cut::Main => Some(&mut w.condition),
        Cut::Stop => w.tabs.as_mut().map(|t| &mut t.cutoff_condition),
        Cut::Skim(i) => w.skims.get_mut(i).map(|s| &mut s.condition),
    }
}

/// The wire radius and the spark gap of condition `id`: the mounted wire
/// (`wire`), else the condition's own; `None` when either is not stated.
pub(crate) fn kerf(conds: &[Cond], wire: Option<f64>, id: &str) -> Option<(f64, f64)> {
    let c = conds.iter().find(|c| c.id == id)?;
    let gap = c.gap.filter(|g| g.is_finite() && *g > 0.0)?;
    let d = wire.or(c.wire).filter(|d| d.is_finite() && *d > 0.0)?;
    Some((d * 0.5, gap))
}

/// Q8: the skim or finish condition that "Add skim" proposes - the one
/// with the largest offset that is not larger than the last pass's (the
/// first in the file's order on a tie), for the mounted wire, and not the
/// last pass's own; empty when none fits.
pub(crate) fn propose(conds: &[Cond], wire: Option<f64>, w: &WireContourOp) -> String {
    let last_id = cuts(w).last().map_or("", |c| condition(w, *c)).to_owned();
    let Some((r, g)) = kerf(conds, wire, &last_id) else { return String::new() };
    let last = r + g;
    let mut best: Option<(&str, f64)> = None;
    for c in conds {
        let fits_wire = c.wire.is_none_or(|d| wire.is_none_or(|m| (d - m).abs() <= SAME_WIRE));
        if !matches!(c.role.as_str(), "skim" | "finish") || c.id == last_id || !fits_wire {
            continue;
        }
        let Some((cr, cg)) = kerf(conds, wire, &c.id) else { continue };
        let k = cr + cg;
        if k <= last + 1e-9 && best.is_none_or(|(_, b)| k > b) {
            best = Some((c.id.as_str(), k));
        }
    }
    best.map_or_else(String::new, |(id, _)| id.to_owned())
}

/// The result line: the count of cuts and what the last offset is made of.
pub(crate) fn result_line(conds: &[Cond], wire: Option<f64>, w: &WireContourOp, u: Unit) -> String {
    let rows = cuts(w);
    let n = rows.len();
    let count = if n == 1 { "1 cut".to_owned() } else { format!("{n} cuts") };
    let last = rows.last().map_or("", |c| condition(w, *c));
    match kerf(conds, wire, last) {
        Some((r, g)) => format!("= {count} \u{b7} last offset = wire radius {} + gap {}", units::len(r, u, 3), units::len(g, u, 3)),
        None => format!("= {count} \u{b7} last offset {NOT_STATED}"),
    }
}

/// One edit of a skim from its row menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Reverse(usize),
    Up(usize),
    Down(usize),
    Remove(usize),
}

/// Apply `act` to the skims; an index past the list changes nothing.
pub(crate) fn apply(skims: &mut Vec<WireSkim>, act: Act) {
    let n = skims.len();
    match act {
        Act::Reverse(i) => {
            if let Some(s) = skims.get_mut(i) {
                s.reverse = !s.reverse;
            }
        }
        Act::Up(i) if i > 0 && i < n => skims.swap(i - 1, i),
        Act::Down(i) if i + 1 < n => skims.swap(i, i + 1),
        Act::Remove(i) if i < n => {
            skims.remove(i);
        }
        _ => {}
    }
}

/// What the table reads besides the draft.
pub(super) struct Plan<'a> {
    pub conds: &'a [Cond],
    pub wire: Option<f64>,
    pub agie: bool,
    pub u: Unit,
}

/// The menu of skim `i` of `n`.
pub(super) fn menu_items(reverse: bool, i: usize, n: usize) -> [Item; 5] {
    let off = |item: Item, on: bool, why: &str| if on { item } else { Item { enabled: false, tip: Some(why.to_owned()), ..item } };
    [
        Item { checked: Some(reverse), ..Item::action("reverse", "Reverse", "") },
        off(Item::action("up", "Move up", ""), i > 0, "the first skim"),
        off(Item::action("down", "Move down", ""), i + 1 < n, "the last skim"),
        Item::sep(),
        Item { danger: true, ..Item::action("remove", "Remove", "") },
    ]
}

/// The condition dropdown of one row: the machine's ids, and an id it no
/// longer states, named as such, until another is chosen.
fn condition_cell(ui: &mut Ui, name: &str, condition: &mut String, ids: &[String]) {
    let mut names = vec!["(none chosen)".to_owned()];
    names.extend(ids.iter().cloned());
    let mut idx = ids.iter().position(|i| i == condition).map_or(0, |i| i + 1);
    if idx == 0 && !condition.is_empty() {
        names.push(format!("{condition} (not stated by the machine)"));
        idx = names.len() - 1;
    }
    let was = idx;
    let r = super::super::fields::combo_owned(ui, name, &mut idx, &names);
    r.ctx.accesskit_node_builder(r.id, |b| b.set_label(name));
    if idx != was {
        *condition = idx.checked_sub(1).and_then(|i| ids.get(i)).cloned().unwrap_or_default();
    }
}

/// Draw the plan table, "Add skim" and the result line.
pub(super) fn draw(ui: &mut Ui, w: &mut WireContourOp, plan: &Plan<'_>) {
    let ids: Vec<String> = plan.conds.iter().map(|c| c.id.clone()).collect();
    let rows = cuts(w);
    let names: Vec<String> = rows.iter().map(|c| cut_name(w, *c)).collect();
    let offsets: Vec<String> = rows
        .iter()
        // A dash where the file states no gap: the result line says "not stated".
        .map(|c| kerf(plan.conds, plan.wire, condition(w, *c)).map_or_else(|| "\u{2013}".to_owned(), |(r, g)| units::len(r + g, plan.u, 3)))
        .collect();
    let cut_w = cell_width(ui, names.iter().map(String::as_str), Face::Cell);
    let off_w = cell_width(ui, offsets.iter().map(String::as_str).chain(["Offset"]), Face::Cell);
    let menu_w = button_width(ui, "\u{b7}\u{b7}\u{b7}");
    let columns = [
        Column::new("Cut", 1.0).flex().min_content_width(cut_w),
        Column::new("Condition", 1.0).flex().min_content_width(72.0),
        Column::new("Offset", 0.0).min_content_width(off_w),
        Column::new("Actions", 0.0).icon_only().min_content_width(menu_w),
    ];
    let n = w.skims.len();
    let mut act = None;
    // Fitted: the card has no room to scroll a four-column table sideways.
    table_fitted(ui, "wire_pass_plan", &columns, "", |ui, table| {
        table.compact();
        table.headers(ui, |_, _| false);
        for ((cut, name), offset) in rows.iter().zip(&names).zip(&offsets) {
            // The row is named by its cut, condition and offset, so the Cut
            // cell is the one node named with the cut alone.
            let key = format!("{name}: {} {offset}", condition(w, *cut));
            table.row(ui, &key, false, |row| {
                row.cell(|ui| solidcraft_ui_kit::text(ui, name, Text::Cell));
                row.cell(|ui| {
                    if let Some(c) = condition_mut(w, *cut) {
                        condition_cell(ui, &condition_name(*cut), c, &ids);
                    }
                });
                row.cell(|ui| solidcraft_ui_kit::text(ui, offset, Text::MonoCell));
                row.cell(|ui| {
                    // G6: an action on one skim is in its row's menu; the
                    // main cut and the stop have none.
                    let Cut::Skim(i) = *cut else { return };
                    let reverse = w.skims.get(i).is_some_and(|s| s.reverse);
                    let resp = kit_button(ui, true, true, "\u{b7}\u{b7}\u{b7}");
                    let label = format!("Skim {} {ROW_MENU}", i + 1);
                    resp.ctx.accesskit_node_builder(resp.id, |b| b.set_label(label.as_str()));
                    let picked = Menu::button_items(&resp.on_hover_text(label.as_str()), &menu_items(reverse, i, n)).map(|it| it.id);
                    act = match picked.as_deref() {
                        Some("reverse") => Some(Act::Reverse(i)),
                        Some("up") => Some(Act::Up(i)),
                        Some("down") => Some(Act::Down(i)),
                        Some("remove") => Some(Act::Remove(i)),
                        _ => act,
                    };
                });
            });
        }
    });
    if let Some(a) = act {
        apply(&mut w.skims, a);
    }
    // G6: the group's one action, at its foot.
    let room = w.skims.len() < SKIMS_MAX;
    let why = if plan.agie {
        Some(AGIE_OFF)
    } else if w.tabs.is_some() {
        Some(TABS_OFF)
    } else if room {
        None
    } else {
        Some(FULL)
    };
    let add = kit_button(ui, why.is_none(), false, ADD);
    if let Some(why) = why {
        add.on_disabled_hover_text(why);
    } else if add.clicked() {
        let condition = propose(plan.conds, plan.wire, w);
        w.skims.push(WireSkim { condition, reverse: false });
    }
    solidcraft_ui_kit::text(ui, &result_line(plan.conds, plan.wire, w, plan.u), Text::Note("wire-plan-result"));
    if plan.agie {
        solidcraft_ui_kit::text(ui, &format!("Skims: {AGIE_OFF}"), Text::Note("wire-plan-agie"));
    }
}
