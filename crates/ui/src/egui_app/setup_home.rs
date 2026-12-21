//! The Setup home (flow slice 7): one Properties page for a setup, with five
//! fold groups in the order of the work - Machine, Stock, Work zero, Tools,
//! Workholding. It is the page of the setup row and the page for no
//! selection. A group hosts the body of the page that it replaces, so each
//! control queues the same undoable command as before; the page itself has no
//! command, only its open groups (`setup_groups`, view state).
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

use crate::setup_groups::HomeGroup;
use crate::state::{State, UiTarget};

use super::layout;
use super::op_page::groups::{self, Marks};
use super::theme::Tokens;

mod bodies;
mod menu;
#[cfg(test)]
pub(super) use menu::MENU_NAME;

/// The body of a group for the setup `ctx` (`None`: the unnamed one).
type Body = fn(&mut Ui, &mut State, Option<&str>);

/// One group: its place, its title, what a daily job needs, and what a job
/// needs now and then, behind "Advanced".
pub(super) struct Group {
    pub id: HomeGroup,
    pub title: &'static str,
    body: Body,
    more: Option<Body>,
}

/// The groups of a machine that cuts chips. The other kinds use them until
/// they have their own (flow v2, 3.3).
static CUTTING: [Group; 5] = [
    Group { id: HomeGroup::Machine, title: "Machine", body: bodies::machine, more: Some(bodies::machine_more) },
    Group { id: HomeGroup::Stock, title: "Stock", body: bodies::stock, more: Some(bodies::stock_more) },
    Group { id: HomeGroup::WorkZero, title: "Work zero", body: bodies::work_zero, more: Some(bodies::work_zero_more) },
    Group { id: HomeGroup::Tools, title: "Tools", body: bodies::tools, more: Some(bodies::tools_more) },
    Group { id: HomeGroup::Workholding, title: "Workholding", body: bodies::workholding, more: None },
];

/// The five groups for a machine kind. A match without a rest arm: a new kind
/// says which groups it has.
pub(super) fn groups_for(kind: Kind) -> &'static [Group; 5] {
    match kind {
        Kind::Mill | Kind::Lathe | Kind::MillTurn | Kind::Plasma | Kind::Waterjet | Kind::Laser | Kind::WireEdm | Kind::SinkerEdm => &CUTTING,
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
        for group in groups_for(part_in_spindle::work_kind(&state.world, ctx)) {
            let open = state.setup_groups.is_open(group.id);
            let r = groups::header(ui, pal, warn, group.title, "", &Marks { warn: None, field: false }, open);
            // The ribbon and the Browser have a "Stock" and a "Tools" too.
            let name = group_name(group.title);
            r.ctx.accesskit_node_builder(r.id, |b| b.set_label(name));
            if to == Some(group.id) {
                r.scroll_to_me(None);
            }
            if r.clicked() {
                state.setup_groups.set_open(group.id, !open);
            }
            if state.setup_groups.is_open(group.id) {
                ui.push_id(group.title, |ui| body(ui, state, ctx, group));
                ui.add_space(6.0);
            }
        }
    });
}

fn body(ui: &mut Ui, state: &mut State, ctx: Option<&str>, group: &Group) {
    let _span = crate::frame_cost::span("ui/properties.setup.group");
    (group.body)(ui, state, ctx);
    let Some(more) = group.more else { return };
    let open = state.setup_groups.more_open(group.id);
    let r = solidcraft_ui_kit::button(ui, ADVANCED, solidcraft_ui_kit::Button::Ghost);
    let name = format!("{ADVANCED}: {}", group.title);
    r.ctx.accesskit_node_builder(r.id, |b| {
        b.set_label(name);
        b.set_expanded(open);
    });
    if r.on_hover_text(if open { "Fold what a job needs now and then" } else { "Open what a job needs now and then" }).clicked() {
        state.setup_groups.toggle_more(group.id);
    }
    if open {
        more(ui, state, ctx);
    }
}
