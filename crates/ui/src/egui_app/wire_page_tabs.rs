//! The Wire Contour's Tabs group: the tabs that hold the freed piece (#539,
//! #1148; their cut-off condition is the stop row of the pass plan), the
//! statement that it is caught, and the two statements of an open cut-off that
//! only the Agie post reads (#3996).
//!
//! "Hold with tabs" starts from the rule of `wire_defaults`: one tab, a width
//! from the thickness of the plate and a place on a long side. The page writes
//! a number only when the user changes it or asks for the rule's.
//!
//! Provenance: our own UI over our own wire parameters (general wire EDM
//! practice, cited in `motion::wire_edm`); no vendor text.

use super::super::fields::*;
use super::super::layout::note;
use camcraft_app::operation::wire_defaults;
use camcraft_app::operation::{WireContourOp, WireSide};

/// The rows' labels.
pub(crate) const TAB_COUNT: &str = "Tab count";
pub(crate) const TAB_WIDTH: &str = "Tab width";

/// The line under a field: that the rule gives its value, or what the rule
/// gives, with a button that takes it. True when the user asks for it.
fn rule_line(ui: &mut Ui, stated: bool, same: bool, gives: &str, button: &str) -> bool {
    if stated && same {
        note(ui, format!("= from the rule: {gives}"));
        return false;
    }
    let lead = if stated { "the rule gives" } else { "not stated - the rule gives" };
    ui.horizontal_wrapped(|ui| {
        note(ui, format!("{lead} {gives}"));
        small_button(ui, button).clicked()
    })
    .inner
}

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
    if p.tabs.is_none() {
        p.tabs = Some(wire_defaults::tab_defaults(world, setup, cx.tool_name, cx.op_src, p));
    }
    let thick = wire_defaults::thickness(world, setup, cx.op_src, p);
    let rule_width = thick.map_or(wire_defaults::TAB_WIDTH_MIN, wire_defaults::tab_width);
    let Some(t) = p.tabs.as_mut() else { return };
    // With stated places the count is their number: the command says so too.
    let placed = t.at.len();
    let rule_count = u32::try_from(placed.max(1)).unwrap_or(u32::MAX);
    let was = t.count.unwrap_or(rule_count);
    let mut count = was;
    prop_row(ui, TAB_COUNT, |ui| drag_row(ui, &mut count, 1..=1024, super::super::fields::numeric::Field::new(1.0)));
    let gives = if placed == 0 { "1 tab".to_owned() } else { format!("{rule_count}, one for each place") };
    let mut typed = count != was;
    if rule_line(ui, t.count.is_some(), count == rule_count, &gives, "Take the rule's count") {
        (count, typed) = (rule_count, false);
        t.count = Some(count);
    }
    if typed {
        t.count = Some(count);
    }
    let was = t.width.unwrap_or(rule_width);
    let mut width = was;
    prop_row(ui, TAB_WIDTH, |ui| num(ui, u, &mut width));
    if width.to_bits() != was.to_bits() {
        t.width = Some(width);
    }
    let len = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    let gives = match thick {
        Some(th) => format!("{} (a tenth of the thickness {}, 1 to 5 mm)", len(rule_width), len(th)),
        None => format!("{} (the thickness is not known)", len(rule_width)),
    };
    if rule_line(ui, t.width.is_some(), (width - rule_width).abs() <= 1e-6, &gives, "Take the rule's width") {
        t.width = Some(rule_width);
    }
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
    // A typed count with places stated: fewer drops the last places, more adds
    // places along the profile.
    let n = usize::try_from(count).unwrap_or(usize::MAX);
    if typed && placed > 0 && remove.is_none() && grow.is_none() {
        if n < t.at.len() {
            t.at.truncate(n.max(1));
        } else if n > t.at.len() {
            grow = Some(n);
        }
    }
    let have = t.at.len();
    let ask = t.count.and_then(|c| usize::try_from(c).ok()).filter(|c| have > 0 && *c != have);
    if let Some(want) = grow {
        add_places(world, p, cx, want);
    } else if let Some(c) = ask {
        note(ui, format!("{c} tabs, {have} places stated: state the other places (Add tab position) or set the count to {have}"));
    }
    hint(ui, "state one world XY position on the profile per tab; the count, width and cut-off condition must be stated before generation");
    // The cut-off condition is the stop row of the pass plan.
    prop_row(ui, "Cut off", |ui| list_row(ui, "after the main cut, before the skims"));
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
