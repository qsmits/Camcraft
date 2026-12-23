//! The Setup home (flow slice 7): one Properties page for a setup, with five
//! fold groups in the order of the work - Machine, Stock, Work zero, Tools,
//! Workholding. It is the page of the setup row and the page for no
//! selection. A group hosts the body of the page that it replaces, so each
//! control queues the same undoable command as before; the page itself has no
//! command, only its open groups (`setup_groups`, view state).
//!
//! The headers are the checklist of the setup (flow slice 8): a tick, a ring for
//! what is not set yet, "!" where an Issues row points, a dash for an optional
//! group that is empty, and one line of facts while the group is folded.
//!
//! What a group holds comes from a table by machine kind (`groups_for`), so
//! turning, wire EDM and sheet work can put their own bodies in the same five
//! places later (flow v2, 3.3).
//!
//! The page edits the setup that is mounted, as each setup page did: for a
//! setup that is not the active one it offers to activate it and draws no
//! editor.
//!
//! Provenance: our own page design; no vendor material.

use egui::{ScrollArea, Ui};

use camcraft_app::machine::Kind;
use camcraft_app::{part_in_spindle, setup};

use crate::setup_groups::{HomeGroup, SetupGroups};
use crate::state::{State, UiTarget};

use super::layout;
use super::op_page::groups::{self, Check, Marks};
use super::theme::Tokens;

mod bodies;
mod part_turn; // owner test 10
pub(super) mod start_hole_row; // flow slice 50
pub(super) mod wire; pub(super) mod wire_rows; // flow slices 51a, 51c
pub(super) mod checklist;
pub(super) mod menu;
#[cfg(test)]
pub(super) use menu::MENU_NAME;

/// The body of a group for the setup `ctx` (`None`: the unnamed one).
type Body = fn(&mut Ui, &mut State, Option<&str>);

/// The mark and the summary of a group.
type Fact = fn(&State, Option<&str>) -> (Check, String);

/// One group: its place, its title, its line of the checklist, what a daily job needs, and what a job
/// needs now and then, behind "Advanced".
pub(super) struct Group {
    pub id: HomeGroup,
    pub title: &'static str,
    pub fact: Fact,
    body: Body,
    more: Option<Body>,
}

/// The groups of a machine that cuts chips. The other kinds use them until
/// they have their own (flow v2, 3.3; wire EDM: `WIRE`).
static CUTTING: [Group; 5] = [
    Group { id: HomeGroup::Machine, title: "Machine", fact: checklist::machine, body: bodies::machine, more: Some(bodies::machine_more) },
    Group { id: HomeGroup::Stock, title: "Stock", fact: checklist::stock, body: bodies::stock, more: Some(bodies::stock_more) },
    Group { id: HomeGroup::WorkZero, title: "Work zero", fact: checklist::work_zero, body: bodies::work_zero, more: Some(bodies::work_zero_more) },
    Group { id: HomeGroup::Tools, title: "Tools", fact: checklist::tools, body: bodies::tools, more: Some(bodies::tools_more) },
    Group { id: HomeGroup::Workholding, title: "Workholding", fact: checklist::workholding, body: bodies::workholding, more: None },
];

/// The groups of a wire EDM machine (flow slice 51a, flow v2 3.3).
static WIRE: [Group; 5] = [
    Group { id: HomeGroup::Machine, title: "Machine", fact: checklist::machine, body: bodies::machine, more: Some(bodies::machine_more) },
    Group { id: HomeGroup::Stock, title: "Stock", fact: wire::stock_fact, body: wire::stock, more: Some(wire::stock_more) },
    Group { id: HomeGroup::WorkZero, title: "Work zero", fact: checklist::work_zero, body: bodies::work_zero, more: Some(bodies::work_zero_more) },
    Group { id: HomeGroup::Tools, title: "Tools", fact: wire::tools_fact, body: wire::tools, more: None },
    Group { id: HomeGroup::Workholding, title: "Workholding", fact: wire::workholding_fact, body: bodies::workholding, more: None },
];

/// The five groups for a machine kind. A match without a rest arm: a new kind
/// says which groups it has.
pub(super) fn groups_for(kind: Kind) -> &'static [Group; 5] {
    match kind {
        Kind::WireEdm => &WIRE,
        Kind::Mill | Kind::Lathe | Kind::MillTurn | Kind::Plasma | Kind::Waterjet | Kind::Laser | Kind::SinkerEdm => &CUTTING,
    }
}

/// The words of the fold in a group for what a job needs now and then.
pub(super) const ADVANCED: &str = "Advanced";

/// The accessible name of a group's header.
pub(super) fn group_name(title: &str) -> String {
    format!("{title} group")
}

/// The setup that a target is about: its own, else the active one. `None`: the
/// one setup of a document that names none.
fn setup_of(state: &State, target: &UiTarget) -> Option<String> {
    match target {
        UiTarget::SetupNode(name, _) => Some(name.clone()).filter(|n| !n.is_empty()),
        _ => setup::active(&state.world),
    }
}

/// Draw the page for `target`: the setup, or the group that the target names.
pub(super) fn page(ui: &mut Ui, state: &mut State, target: &UiTarget, pal: &Tokens) {
    state.sync_setup_ui();
    let name = setup_of(state, target);
    let ctx = name.as_deref();
    let to = state.setup_groups.follow(target);
    state.setup_groups.saw_holding(ctx.unwrap_or_default(), camcraft_app::fixture::tagged(&state.world, ctx).len());
    // A setup without a machine starts with that question, unless the user
    // came for one group.
    if SetupGroups::is_whole(target) && checklist::machine(state, ctx).0 == Check::Open {
        state.setup_groups.ask_machine(ctx.unwrap_or_default());
    } else if SetupGroups::is_whole(target) && camcraft_app::stock_proposal::of_setup(&state.world, ctx) {
        // Then the stock that waits for its yes.
        state.setup_groups.ask_stock(ctx.unwrap_or_default());
    } else if SetupGroups::is_whole(target) && camcraft_app::fixture::tagged(&state.world, ctx).is_empty() {
        // Walk 4: with the machine chosen, holding the part is the next step.
        state.setup_groups.ask_holding(ctx.unwrap_or_default());
        // A later setup starts with the part turned over ("Flip part") in the
        // stock that comes in: its group opens too, and stays when only one fits.
        if ctx.is_some_and(|n| camcraft_app::setup_stock::previous(&state.world, n).is_some()) {
            state.setup_groups.ask_stock(ctx.unwrap_or_default());
        }
    }
    // An Issues fix that lands on a field of this page keeps its mark here.
    super::layout::field_mark::on_page(ui.ctx(), &super::issues_card::setup_page(ctx.unwrap_or_default()), state.doc_version);
    menu::header(ui, state, ctx, pal);
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        // #3390: keep the gap that the scroll bar needs on the right.
        layout::keep_scroll_gutter(ui, 120.0);
        if !super::setup_pages::editable(ui, state, ctx) {
            return;
        }
        if let Some(msg) = state.error_for(crate::state::ErrorScope::Setup).map(str::to_owned) {
            super::error_text::error_text(ui, super::colorvision::text_inks(ui, &state.session_prefs).error, &msg);
        }
        let warn = super::colorvision::text_inks(ui, &state.session_prefs).warn;
        // Where each open group stands this frame (the fold rule below).
        let mut spans: Vec<(crate::setup_groups::HomeGroup, std::ops::Range<f32>)> = Vec::new();
        for group in groups_for(part_in_spindle::work_kind(&state.world, ctx)) {
            let top = ui.cursor().top();
            let open = state.setup_groups.is_open(group.id);
            let (check, summary) = (group.fact)(state, ctx);
            let r = groups::header(ui, pal, warn, group.title, &summary, &Marks { warn: None, field: false, check: Some(check) }, open);
            // The ribbon and the Browser have a "Stock" and a "Tools" too.
            let name = group_name(group.title);
            r.ctx.accesskit_node_builder(r.id, |b| b.set_label(name));
            if to == Some(group.id) {
                r.scroll_to_me(None);
            } else if state.setup_groups.reveal == Some(group.id) {
                state.setup_groups.reveal = None;
                r.scroll_to_me(Some(egui::Align::Min));
            }
            if r.clicked() {
                state.setup_groups.set_open(group.id, !open);
            }
            if state.setup_groups.is_open(group.id) {
                ui.push_id(group.title, |ui| body(ui, state, ctx, group));
                ui.add_space(super::layout::grammar::group_gap(6.0));
                spans.push((group.id, top..ui.cursor().top()));
            }
        }
        super::setup_home_fit::fold_to_fit(ui, state, &spans);
    });
}

fn body(ui: &mut Ui, state: &mut State, ctx: Option<&str>, group: &Group) {
    let _span = crate::frame_cost::span("ui/properties.setup.group");
    // The card grammar (ui/card-layout): one label column, fields that fill
    // it, fixed decimals, in every group of the Setup home.
    super::layout::grammar::form(ui, |ui| body_rows(ui, state, ctx, group));
}

fn body_rows(ui: &mut Ui, state: &mut State, ctx: Option<&str>, group: &Group) {
    (group.body)(ui, state, ctx);
    let Some(more) = group.more else { return };
    let open = state.setup_groups.more_open(group.id);
    // The grammar's fold row (G2), named by its group.
    let r = super::layout::grammar::fold_row(ui, open, &format!("{ADVANCED}: {}", group.title));
    if r.on_hover_text(if open { "Fold what a job needs now and then" } else { "Open what a job needs now and then" }).clicked() {
        state.setup_groups.toggle_more(group.id);
    }
    if open {
        more(ui, state, ctx);
    }
}
