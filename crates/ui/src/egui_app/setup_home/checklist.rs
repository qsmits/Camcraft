//! The checklist of a setup (flow slice 8): for each group of the Setup home
//! its mark and one line of facts. A mark only reads the document. It lets
//! nothing through: the generators and the post keep their own gates, and a
//! tick says that a fact is set, not that a check passed.
//! Provenance: our own page design; no vendor material.

use camcraft_app::machine::Kind;
use camcraft_app::stock::StockShape;
use camcraft_app::{fixture, model, posting, setup, setup_mount, setup_origin, setup_stock, stock_fit, stock_proposal, tool_numbers, units};

use crate::carried_stock;
use crate::state::State;

use super::super::browser_tree::count;
use super::super::issues_card::{number_reasons, rows::Fix, seat_rows, setup_refusals, stock_reasons};
use super::super::op_page::groups::Check;
use super::super::tool_list_page;

/// The mounted machine is the user's default one, which the window mounted
/// without a question.
pub(in crate::egui_app) fn default_machine(state: &State, ctx: Option<&str>) -> bool {
    let mounted = setup_mount::machine_of(&state.world, ctx).0;
    state.session_prefs.library.default_machine.as_deref() == Some(mounted.as_str())
}

/// The machine; "default" while it is the user's default machine, which the
/// window mounted without a question. The word stands first: the line is cut
/// at its end, and it must not read as a choice.
pub(in crate::egui_app) fn machine(state: &State, ctx: Option<&str>) -> (Check, String) {
    let w = &state.world;
    let mount = setup_mount::machine_of(w, ctx);
    if mount.1.is_none() && mount.0.is_empty() {
        return (Check::Open, "Choose a machine".to_owned());
    }
    let post = setup_mount::post_of(w, ctx);
    // Flow slice 52f: a post that does not serve the machine's kind is never
    // a tick, also when the machine names no post of its own.
    let unfit = posting::post_name(&post).is_some_and(|n| !posting::post_serves(n, setup_mount::kind_of_setup(w, ctx)));
    let misfit = unfit || posting::post_mismatch_warning(&mount.1, Some(&post), "").is_some();
    let name = setup_mount::machine_label(&mount);
    let summary = if default_machine(state, ctx) { format!("default \u{b7} {name}") } else { name };
    (if misfit { Check::Issue } else { Check::Set }, summary)
}

/// The size of the stock and what it stands on.
pub(in crate::egui_app) fn stock(state: &State, ctx: Option<&str>) -> (Check, String) {
    let (w, u) = (&state.world, state.units());
    let taken = ctx.and_then(|n| setup_stock::previous(w, n)).filter(|_| {
        ctx.is_some_and(|n| setup_stock::effective(w, n) == Some(setup_stock::StockSource::FromPrevious))
    });
    if let Some(prev) = taken {
        let refused = stock_reasons::refusals(state).iter().any(|r| r.stops(ctx.unwrap_or_default()));
        let old = ctx.and_then(|n| carried_stock::carry(state, n)).is_some_and(|c| matches!(c, carried_stock::Carry::OutOfDate(_)));
        let summary = carried_stock::as_left(&prev);
        return if refused || old { (Check::Issue, if old { format!("{summary} \u{b7} out of date") } else { summary }) } else { (Check::Set, summary) };
    }
    let Some(shape) = setup::stock_entity(w, ctx).and_then(|e| model::stock_def_of(w, &e)) else {
        return (Check::Open, "Not set".to_owned());
    };
    // Up to two decimals: the line is short, the result line has them all.
    let len = |v: f64| {
        let s = units::len(v, u, 2);
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
    };
    let size = match &shape {
        StockShape::Box { dx, dy, dz } => format!("{} \u{d7} {} \u{d7} {}", len(*dx), len(*dy), len(*dz)),
        StockShape::Cylinder { diameter, height } => format!("\u{d8} {} \u{d7} {}", len(*diameter), len(*height)),
        StockShape::FromModel { source } => return (Check::Set, format!("The shape of {source}")),
    };
    if stock_proposal::of_setup(w, ctx) {
        return (Check::Issue, format!("proposed \u{b7} {size}"));
    }
    if stock_reasons::outside(state).iter().any(|n| n == ctx.unwrap_or_default()) {
        return (Check::Issue, format!("{size} \u{b7} the model is not inside"));
    }
    // The block of a setup that cannot take what the one before it leaves.
    if ctx.is_some_and(|n| setup_stock::previous(w, n).is_some()) && stock_reasons::refusals(state).iter().any(|r| r.about(ctx.unwrap_or_default())) {
        return (Check::Set, format!("raw block \u{b7} {size}"));
    }
    let around = stock_fit::sides(w, ctx).is_some();
    (Check::Set, if around { format!("{size} \u{b7} around the model") } else { size })
}

/// The work offset by its name, and the point that the zero sits on.
pub(in crate::egui_app) fn work_zero(state: &State, ctx: Option<&str>) -> (Check, String) {
    let (w, u) = (&state.world, state.units());
    let offset = crate::gizmo_label::offset_words(w, ctx);
    let mut rows = Vec::new();
    setup_refusals::collect(state, &mut rows);
    if setup::wcs_entity(w, ctx).is_none() {
        let offset = match crate::lathe_zero::proposal(state, ctx) {
            Some(_) => format!("{} \u{b7} {}", setup::wcs_name(w, ctx), crate::lathe_zero::PROPOSED),
            None => offset,
        };
        let asked = rows.iter().any(|r| matches!(&r.fix, Fix::SetWorkZero(n) if n == ctx.unwrap_or_default()));
        return (if asked { Check::Issue } else { Check::Open }, offset);
    }
    // A shared offset, or a zero that a later cut left beside the stock: no tick over an Issues row.
    let asked = rows.iter().any(|r| matches!(&r.fix, Fix::ChooseOffset(n) | Fix::SetWorkZero(n) if n == ctx.unwrap_or_default()));
    let point = crate::lathe_zero::placed_words(state, ctx).map_or_else(|| setup_origin::origin_words(w, ctx, &|v| units::len(v, u, 2)), str::to_owned);
    (if asked { Check::Issue } else { Check::Set }, format!("{offset} \u{b7} {point}"))
}

/// How many tools the operations use. No tool is no hole in the setup: an
/// operation page can add one.
pub(in crate::egui_app) fn tools(state: &State, ctx: Option<&str>) -> (Check, String) {
    let used: Vec<String> = tool_list_page::tools_of(state, ctx).into_iter().map(|(tool, _)| tool).filter(|t| !t.is_empty()).collect();
    if used.is_empty() && setup_mount::kind_of_setup(&state.world, ctx) == Kind::WireEdm {
        // The wire is the machine's: no tool is missing.
        return (Check::None, "None".to_owned());
    }
    if used.is_empty() {
        // The walk of 22 Dec: "None yet" beside three tools in the job read as
        // a page that missed them. Say that they are there and not used yet.
        let in_job = model::named_entities(&state.world).iter().filter(|(_, e)| model::is_tool(&state.world, e)).count();
        let text = if in_job == 0 { "None yet".to_owned() } else { format!("{}, none used yet", count(in_job, "tool")) };
        return (Check::Open, text);
    }
    let clash = tool_numbers::clash(&state.world, &setup_mount::machine_of(&state.world, ctx).0, &used).is_some();
    // D17: a number that changed with the machine stands here too, and so in
    // the "Ready to post" list, which reads these words.
    let moved: Vec<String> = number_reasons::pending(state)
        .iter()
        .filter(|p| setup::effective(&state.world, Some(p.setup.as_str()).filter(|s| !s.is_empty())) == setup::effective(&state.world, ctx))
        .map(|p| format!("T{} is T{} now", p.from, p.to))
        .collect();
    let words = std::iter::once(count(used.len(), "tool")).chain(moved.iter().cloned()).collect::<Vec<_>>().join(" \u{b7} ");
    (if clash || !moved.is_empty() { Check::Issue } else { Check::Set }, words)
}

/// The bodies that hold the part, for the collision checks.
pub(in crate::egui_app) fn workholding(state: &State, ctx: Option<&str>) -> (Check, String) {
    match fixture::tagged(&state.world, ctx).len() {
        0 => (Check::None, "None".to_owned()),
        n if seat_rows::off_the_stock(state, ctx) => (Check::Issue, format!("{} \u{b7} not on the stock", count(n, "fixture"))),
        n => (Check::Set, count(n, "fixture")),
    }
}
