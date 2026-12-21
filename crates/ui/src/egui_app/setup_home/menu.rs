//! The header of the Setup home: the setup's name and the "..." menu with the
//! commands of a setup. The same items open from its Browser row.
//! Provenance: our own page design; no vendor material.

use egui::{Align, Label, Layout, RichText, Ui};
use solidcraft_ui_kit::Item;

use camcraft_app::setup;

use crate::state::{CommandKind, State};

use super::super::icons::{Icon, IconSet};
use super::super::layout::kit_button;
use super::super::panes::Cmd;
use super::super::theme::Tokens;

/// The accessible name and hover of the menu button.
pub(in crate::egui_app) const MENU_NAME: &str = "Setup actions";

const ACTIVATE: &str = "setup-activate";
const NEW: &str = "setup-new";
const NEW_HERE: &str = "setup-new-here";
const GUIDE: &str = "setup-guide";
const SHEETS: &str = "setup-sheets";
const DELETE: &str = "setup-delete";
/// The commands of the program that the menu has too, with their ids.
const PROGRAM: [(&str, &str, Cmd); 4] = [
    ("setup-stale", "Regenerate stale", Cmd::RegenerateStale),
    ("setup-all", "Regenerate all", Cmd::RegenerateAll),
    ("setup-simulate", "Simulate", Cmd::Simulate),
    ("setup-post", "Post\u{2026}", Cmd::Post),
];

pub(super) fn header(ui: &mut Ui, state: &mut State, ctx: Option<&str>, pal: &Tokens) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // The button is drawn first, so the title takes the cut.
            let resp = kit_button(ui, true, true, "\u{b7}\u{b7}\u{b7}");
            resp.ctx.accesskit_node_builder(resp.id, |b| b.set_label(MENU_NAME));
            let resp = resp.on_hover_text(MENU_NAME);
            if let Some(item) = solidcraft_ui_kit::Menu::button_items(&resp, &items(state, ctx)) {
                pick(state, ctx, &item.id);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if let Some(tex) = IconSet::from_ctx(ui.ctx()).and_then(|set| set.texture(Icon::Setup).map(egui::TextureHandle::id)) {
                    ui.add(egui::Image::new((tex, egui::Vec2::splat(16.0))).tint(pal.text));
                }
                ui.add(Label::new(RichText::new(ctx.unwrap_or("Setup")).heading()).truncate());
                if ctx.is_some() {
                    ui.label(RichText::new("Setup").color(pal.text_dim));
                }
            });
        });
    });
}

/// The commands of the setup `ctx`. A dark item says why on hover.
pub(in crate::egui_app) fn items(state: &State, ctx: Option<&str>) -> Vec<Item> {
    let active = setup::active(&state.world).as_deref() == ctx;
    let mut out = Vec::new();
    if !active {
        out.push(Item::action(ACTIVATE, "Make active", ""));
        out.push(Item::sep());
    }
    out.push(Item::action(NEW, "New setup", ""));
    out.push(Item::action(NEW_HERE, "New setup with this stock and work zero", ""));
    out.push(Item::action(GUIDE, super::super::guided_setup::ENTRY, ""));
    out.push(Item::sep());
    for (id, label, cmd) in PROGRAM {
        out.push(Item::action(id, label, "").on(super::super::panes::enabled(cmd, state)));
    }
    out.push(Item::action(SHEETS, "Export setup sheets\u{2026}", "").off_because(state.browser_refusal_of(&CommandKind::SetupSheetDialog).map(str::to_owned)));
    out.push(Item::sep());
    let why = match ctx {
        Some(name) => state.only_setup_refusal(name),
        None => Some("a document always has one setup".to_owned()),
    };
    out.push(Item { danger: true, ..Item::action(DELETE, "Delete setup", "") }.off_because(why));
    out
}

/// Run the picked item: each one is the command that the pages had before.
pub(in crate::egui_app) fn pick(state: &mut State, ctx: Option<&str>, id: &str) {
    match id {
        ACTIVATE => state.pending.push_back(CommandKind::ActivateSetup(ctx.map(str::to_owned))),
        NEW => state.pending.push_back(CommandKind::AddSetup { carry: false }),
        NEW_HERE => {
            // The copy is of the active setup, so this one becomes active first.
            super::super::browser_pane::focus(state, ctx.unwrap_or_default());
            state.pending.push_back(CommandKind::AddSetup { carry: true });
        }
        GUIDE => super::super::guided_setup::open(state),
        SHEETS => state.pending.push_back(CommandKind::SetupSheetDialog),
        DELETE => state.pending.extend(ctx.map(|n| CommandKind::DeleteSetup(n.to_owned()))),
        _ => {
            if let Some((_, _, cmd)) = PROGRAM.into_iter().find(|(i, _, _)| *i == id) {
                super::super::panes::run_cmd(cmd, state);
            }
        }
    }
}
