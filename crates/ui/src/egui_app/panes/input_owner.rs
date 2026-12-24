//! Keyboard ownership for a shell pass, from CamCraft's desktop window rules.
//! Snapshot before drawing. Closing a menu or question must never give its
//! triggering key to the document or to the window underneath it.

use egui::{Context, Event, Id, Key, Ui};

use super::{Cmd, ribbon_menus};
use crate::egui_app::{kit_prompt, kit_window};
use crate::state::State;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::egui_app) enum Owner {
    Document,
    Menu,
    Question,
    Window(Id),
}

impl Owner {
    pub(in crate::egui_app) fn allows(self, cmd: Cmd) -> bool {
        self == Self::Document || matches!(cmd, Cmd::Save | Cmd::Quit)
    }
}

/// The modal layer and the kit's stacking order cover windows opened by
/// widgets. Also check pending state before a new window has an egui layer.
pub(in crate::egui_app) fn owner(ctx: &Context, s: &State) -> Owner {
    if ctx.memory(|m| m.top_modal_layer().is_some())
        || kit_prompt::any_open(s)
        || s.import_failure().as_ref().is_some_and(|f| f.notice_open)
        || s.setups_ui.guide.is_some()
        || s.post_refusal.as_ref().is_some_and(|r| r.details_open)
        || s.machines_pane.remove.is_some()
        || s.workholding.remove.is_some()
        || s.post_pane.remove.is_some()
        || s.tool_library
            .as_ref()
            .is_some_and(|v| v.indexable_mill.is_some() || v.shelf.remove.is_some() || v.choice.is_some() || v.shelf.update.is_some())
    {
        return Owner::Question;
    }
    if egui::Popup::is_any_open(ctx)
        || solidcraft_ui_kit::Menu::any_open(ctx)
        || ribbon_menus::any_fixed_open(ctx)
        || s.tree_menu.is_some()
        || s.display_menu_open
        || s.ribbon_more.is_some()
        || s.ribbon_view.mode_open
        || s.ribbon_view.search_open
    {
        return Owner::Menu;
    }
    if let Some(id) = kit_window::top(ctx) {
        return Owner::Window(id);
    }
    for (open, name) in [
        (s.settings.open, "settings-window"),
        (s.report_open, "report-issue"),
        (s.post_view.as_ref().is_some_and(|v| v.open), "gcode-viewer"),
        (s.tool_shape_editor.is_some(), "tool-shape-editor"),
        (s.tool_library.is_some(), "tool-library"),
        (
            s.machines_pane.window.is_some() || s.machine_editor.is_some(),
            "machines-window",
        ),
        (s.workholding.window.is_some(), "workholding-window"),
        (s.post_library_open(), "post-window"),
        (s.post_dialog.is_some(), "post-dialog"),
        (s.parallel_set.editing(), "my-parallels"),
        (s.fixture_lib.is_some(), "fixture-library"),
        (
            s.cut_recipe_apply || crate::egui_app::browser_pane::cut_recipe_dialog::is_open(ctx),
            "cut-recipe-dialog",
        ),
        (s.panel_setups_open, "panel-setups"),
        (s.tips_open, "help-tips"),
        (s.shortcuts_open, "help-shortcuts"),
    ] {
        if open {
            return Owner::Window(Id::unique(name));
        }
    }
    Owner::Document
}

fn owner_id() -> Id {
    Id::unique("camcraft-input-owner")
}

/// The history as it was when a window came over the document.
#[derive(Clone, Copy)]
struct Floor {
    done: usize,
    revision: u64,
}

/// Whether Undo and Redo act for the window on top: on the steps that were made
/// while it is open, for example the unit or the post that the Post window
/// writes at once. A step from before stays: it is a change that the window
/// covers. While a text field has the keyboard they belong to that field.
pub(super) fn window_history(ctx: &Context, state: &State, who: Owner) -> (bool, bool) {
    let id = owner_id().with("history");
    let now = Floor { done: state.history.done_len(), revision: state.history.revision().get() };
    if who == Owner::Document {
        ctx.data_mut(|d| d.remove::<Floor>(id));
        return (false, false);
    }
    let floor = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || now));
    let field = ctx.memory(|m| m.focused()).is_some_and(|f| egui::TextEdit::load_state(ctx, f).is_some());
    if !matches!(who, Owner::Window(_)) || field {
        return (false, false);
    }
    (now.done > floor.done, now.done >= floor.done && now.revision != floor.revision)
}

/// Menus are drawn along with their invoking widgets. Leave their events
/// available to them, but keep the document's own key readers off.
pub(in crate::egui_app) fn document(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Owner>(owner_id()))
        .is_none_or(|o| o == Owner::Document)
}

pub(super) fn capture(ctx: &Context, state: &State) -> Owner {
    // These use native egui windows or the preferences frame rather than
    // kit_window::dialog. Include them in the same stacking order.
    for name in ["settings-window", "report-issue", "gcode-viewer"] {
        kit_window::note_window(ctx, Id::unique(name));
    }
    let who = owner(ctx, state);
    let typing = ctx
        .memory(|m| m.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
    let remove = match who {
        Owner::Window(id)
            if !typing
                && ctx.input(|i| {
                    i.events.iter().any(|e| {
                        matches!(
                            e,
                            Event::Key {
                                key: Key::Delete | Key::Backspace,
                                pressed: true,
                                repeat: false,
                                ..
                            }
                        )
                    })
                }) =>
        {
            Some(id)
        }
        _ => None,
    };
    ctx.data_mut(|d| {
        d.insert_temp(owner_id(), who);
        d.insert_temp(owner_id().with("remove"), remove);
    });
    who
}

pub(in crate::egui_app) fn begin(ui: &mut Ui, state: &mut State) -> Held {
    let who = super::shortcuts(ui, state);
    if matches!(who, Owner::Window(_) | Owner::Question)
        || (who == Owner::Menu && kit_window::any_open(ui.ctx()))
    {
        let held = Held::take(ui.ctx());
        // The API key editor is drawn inline by its pane, before the
        // floating windows. Deliver the events inside its frame only.
        if kit_window::is_top(ui.ctx(), Id::unique("ai_key_editor")) {
            ui.ctx().data_mut(|d| d.insert_temp(owner_id(), held));
            return Held::default();
        }
        held
    } else {
        Held::default()
    }
}

/// Did no window take the Delete of the last frame? Nothing in it could be removed.
pub(super) fn untaken(ctx: &Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<Option<Id>>(owner_id().with("remove"))).flatten().is_some()
}

/// Take a single fresh press for the top library only. Focus and the
/// selected layer were captured before any field could surrender focus.
pub(in crate::egui_app) fn remove(ui: &Ui) -> bool {
    ui.ctx().data_mut(|d| {
        let target = d.get_temp_mut_or_default::<Option<Id>>(owner_id().with("remove"));
        target.take_if(|id| *id == ui.layer_id().id).is_some()
    })
}

/// Keep key events (including native clipboard events) out of background
/// widgets. Pointer events stay with egui's layer hit testing.
#[derive(Clone, Default)]
pub(in crate::egui_app) struct Held(Vec<Event>);

impl Held {
    pub(in crate::egui_app) fn inline(ctx: &Context) -> Option<Self> {
        ctx.data_mut(|d| d.remove_temp::<Self>(owner_id()))
    }

    pub(in crate::egui_app) fn take(ctx: &Context) -> Self {
        ctx.input_mut(|i| {
            let (keys, other) = std::mem::take(&mut i.events).into_iter().partition(|e| {
                matches!(
                    e,
                    Event::Key { .. }
                        | Event::Text(_)
                        | Event::Copy
                        | Event::Cut
                        | Event::Paste(_)
                        | Event::Ime(_)
                )
            });
            i.events = other;
            Self(keys)
        })
    }

    pub(in crate::egui_app) fn restore(self, ctx: &Context) {
        if !self.0.is_empty() {
            ctx.input_mut(|i| i.events.extend(self.0));
        }
    }
}
