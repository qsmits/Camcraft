//! The Wire Contour's Tabs group (flow slice 52): the tabs that hold the
//! freed piece (#539, #1148; their cut-off condition is the pass plan's
//! stop row), the statement that it is caught, the two statements of an open cut-off that only the Agie post reads (#3996),
//! and when the tabs are cut off - a word, not a field (Q10).
//!
//! Provenance: our own UI over our own wire parameters (general wire EDM
//! practice, cited in `motion::wire_edm`); no vendor text.

use super::super::fields::*;
use super::super::layout::grammar;
use camcraft_app::operation::wire_defaults;
use camcraft_app::operation::{WireContourOp, WireSide};

/// The rows' labels and the count the rule gives.
pub(crate) const TAB_COUNT: &str = "Tab count";
pub(crate) const TAB_WIDTH: &str = "Tab width";
pub(crate) const FROM_RULE: &str = "= from the rule";
const TAB_COUNT_RULE: u32 = 1;

/// The value dot of a typed field and its menu's "Back to automatic"
/// (as the milling pages'): true when the user asks for the rule's value.
fn typed_field(ui: &mut Ui, r: &egui::Response, typed: bool) -> bool {
    if typed {
        grammar::typed_dot(ui, r.rect, "typed - the field's menu has Back to automatic");
    }
    let items = [solidcraft_ui_kit::Item::action(BACK, BACK, "").on_if(typed)];
    typed && solidcraft_ui_kit::Menu::context_items(r, &items).is_some()
}

/// The grey line under a field (G3, under it, not in it): where its value
/// comes from.
fn rule_line(ui: &mut Ui, from_rule: bool, rule: &str, typed: &str) {
    if from_rule {
        grammar::line(ui, &format!("{FROM_RULE} \u{b7} {rule}"));
    } else {
        grammar::line(ui, &format!("typed \u{b7} {typed}"));
    }
}

/// The field menu's way back to the rule's value.
pub(crate) const BACK: &str = "Back to automatic";

/// Places for `want` tabs: the stated ones, then automatic places at equal
/// steps of the profile from the first tab; the count follows. Without a
/// profile one place at 0, 0 is added for the user to type (Add) - a
/// typed count then asks for the rest by name.
fn add_places(world: &World, p: &mut WireContourOp, cx: &Cx<'_>, want: usize) {
    let profile = wire_defaults::profile(world, cx.op_ctx.as_deref(), cx.tool_name, cx.op_src, p);
    let Some(t) = p.tabs.as_mut() else { return };
    let have = t.at.len();
    match (profile, t.at.first().copied()) {
        (Some(profile), Some(first)) => {
            let places = wire_defaults::tab_places(&profile, want, first);
            t.at.extend(places.into_iter().skip(have).take(want.saturating_sub(have)));
        }
        (Some(profile), None) => t.at.extend(wire_defaults::tab_position(&profile, None)),
        (None, _) if want == have + 1 => t.at.push([0.0, 0.0]),
        (None, _) => {}
    }
    if !t.at.is_empty() {
        t.count = u32::try_from(t.at.len()).ok();
    }
}

fn tab_fields(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &Cx<'_>) {
    let (u, setup) = (cx.u, cx.op_ctx.as_deref());
    let mut on = p.tabs.is_some();
    check_row(ui, "Hold with tabs", &mut on);
    if !on {
        p.tabs = None;
        return;
    }
    // Flow slice 52d: one tab, its width from the plate, the main cut's
    // condition for the cut-off and a place on a long side - all changeable.
    if p.tabs.is_none() {
        p.tabs = Some(wire_defaults::tab_defaults(world, setup, cx.tool_name, cx.op_src, p));
    }
    let thick = wire_defaults::thickness(world, setup, cx.op_src, p);
    let rule_width = thick.map_or(wire_defaults::TAB_WIDTH_MIN, wire_defaults::tab_width);
    let Some(t) = p.tabs.as_mut() else { return };
    // Flow slice 52d: the fields stand filled from the rule; a typed value
    // is the user's own (the value dot), "Back to automatic" in the field's
    // menu gives the rule's back. A file without a count or a width takes
    // the rule's into the draft.
    // Walk f12: with stated positions the count IS their number.
    let placed = t.at.len();
    let rule_count = if placed == 0 { TAB_COUNT_RULE } else { u32::try_from(placed).unwrap_or(u32::MAX) };
    let count = t.count.get_or_insert(rule_count);
    let was = *count;
    let r = prop_row(ui, TAB_COUNT, |ui| drag_row(ui, count, 1..=1024, super::super::fields::numeric::Field::new(1.0)));
    if typed_field(ui, &r, *count != rule_count) {
        *count = rule_count;
    }
    let typed_count = *count;
    let rule_words = if placed == 0 { "one tab".to_owned() } else { format!("one for each place ({placed})") };
    rule_line(ui, typed_count == rule_count, &rule_words, &format!("{placed} places stated"));
    let width = t.width.get_or_insert(rule_width);
    let r = prop_row(ui, TAB_WIDTH, |ui| num_field(ui, u, width));
    let typed = (*width - rule_width).abs() > 1e-6;
    if typed_field(ui, &r, typed) {
        *width = rule_width;
    }
    let rule = match thick {
        Some(th) => format!("{} \u{d7} thickness {} {}", wire_defaults::TAB_WIDTH_SHARE, units::len(th, u, 3), u.suffix()),
        None => format!("{} {} (the plate's thickness is not known)", units::len(rule_width, u, 3), u.suffix()),
    };
    rule_line(ui, !typed, &rule, &format!("the rule gives {} {}", units::len(rule_width, u, 3), u.suffix()));
    let mut remove = None;
    for (i, xy) in t.at.iter_mut().enumerate() {
        prop_row(ui, &format!("Tab {} X", i + 1), |ui| num(ui, u, &mut xy[0]));
        prop_row(ui, &format!("Tab {} Y", i + 1), |ui| num(ui, u, &mut xy[1]));
        prop_row(ui, "Tab position", |ui| {
            if button(ui, format!("Remove tab position {}", i + 1)).clicked() {
                remove = Some(i);
            }
        });
    }
    let mut grow = None;
    if let Some(i) = remove {
        t.at.remove(i);
        if !t.at.is_empty() {
            t.count = u32::try_from(t.at.len()).ok();
        }
    }
    prop_row(ui, "Tab positions", |ui| {
        if button_enabled(ui, t.at.len() < 1024, "Add tab position").clicked() {
            grow = Some(t.at.len() + 1);
        }
    });
    // A typed count with places stated: fewer drops the last places, more
    // asks for automatic places along the profile.
    let n = usize::try_from(typed_count).unwrap_or(usize::MAX);
    if typed_count != was && placed > 0 && remove.is_none() && grow.is_none() {
        if n < t.at.len() {
            t.at.truncate(n.max(1));
            t.count = u32::try_from(t.at.len()).ok();
        } else if n > t.at.len() {
            grow = Some(n);
        }
    }
    let have = t.at.len();
    let ask = t.count.and_then(|c| usize::try_from(c).ok()).filter(|c| have > 0 && *c != have);
    if let Some(want) = grow {
        add_places(world, p, cx, want);
    } else if let Some(c) = ask {
        grammar::fact(ui, &format!("{c} tabs, {have} places stated: state the other places (Add tab position) or set the count to {have}"));
    }
    hint(ui, "state one world XY position on the profile per tab; the count, width and cut-off condition must be stated before generation");
    // The cut-off condition is the stop row of the pass plan (slice 52b).
    // Q10: when the tabs are cut follows the side that stays; while skims
    // and tabs are refused together, that is always right after the main cut.
    grammar::value(ui, "Cut off", "after the main cut");
}

/// The rows of the Tabs group.
pub(super) fn fields(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &Cx<'_>) {
    let setup = cx.op_ctx.as_deref();
    tab_fields(ui, world, p, cx);
    check_row(ui, "Freed piece captured", &mut p.capture);
    hint(ui, "state that the freed piece is caught by a slug catcher, magnet or the machine's slug retention before allowing it to drop");
    // Agie-only: only the Agie Wire EDM post reads these two statements.
    if matches!(p.side, WireSide::Left | WireSide::Right) && super::super::agie_inspection::agie_job(world, setup) {
        check_row(ui, "Both pieces clamped through all passes", &mut p.both_pieces_restrained);
        check_row(ui, "Stock centered in installed XY travel", &mut p.stock_centered_in_xy_travel);
        hint(ui, "The Agie Wire EDM job requires both clamps to hold independently until all trims finish. Center the stock on both installed travel midpoints and clear the wire corridors at both ends.");
    }
}
