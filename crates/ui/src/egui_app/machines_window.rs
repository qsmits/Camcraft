//! #6570: the Machines window. Machine selection and setup are not a tab
//! of Properties: a non-modal in-app window on the SolidCraft kit's `Window`
//! with two pages. "This setup" holds the machine of one setup (the own /
//! document choice, the library pick, the overview, Load / Edit / Clear, the
//! rotary and trunnion sections); "Library" holds the machine catalogue
//! (`library`). Every change is the command that the Properties page queued
//! before; the window itself is view state, never saved, never undoable.
//! The Browser's Machine node, the Browser's View menu, the Issues card and
//! the gate route open it through `actions::target` / `open_machines_window`.
//! Flow v2 slice 31: the frame, the grouped list and the detail card are the
//! shared library scaffold (`library_view`). Slice 32: the window opens on
//! the library when its setup has no machine, and "Use for" closes it.
//! Provenance: our own window over the kit `Window` glue (`kit_window`) and
//! the kit's `PageSwitch`;
//! no HSMWorks material involved.

use egui::{Id, Rect, ScrollArea, Ui, pos2, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::Action;

use super::library_view::frame::{self, Frame};
use super::library_view::place;
use super::machine_file_editor as file_editor;
use crate::state::{SetupPage, State, UiTarget};

pub(super) mod actions;
pub(super) mod detail;
pub(crate) mod library;
pub(super) mod marks;
pub(super) mod pick;
pub(super) mod rows;
mod rows_filter;

/// The window's pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The machine of the window's setup.
    #[default]
    Setup,
    /// The machine catalogue.
    Library,
}

/// The pages' names, in the order of [`Page`].
pub(crate) const PAGES: [&str; 2] = ["This setup", "Library"];

/// The window's title.
pub(crate) const TITLE: &str = "Machines";
/// What the window's ids are salted with.
const HOST: &str = "machines-window";
/// The width of the "This setup" column: kit rows have a label column, and
/// wider than this a value runs far from its label, and at 1280 px it would reach the Properties leaf.
pub(crate) const SETUP_W: f32 = 600.0;

impl State {
    /// Open the Machines window for setup `name` (`""` - the implicit
    /// context): on "This setup" when the setup has a machine, else on the
    /// library. A second call retargets the open window and keeps its page.
    pub(crate) fn open_machines_window(&mut self, name: &str) {
        let declared = (!name.is_empty()).then_some(name);
        // A pick for a new setup is another question: the window starts over.
        let first = self.machines_pane.pick.take().is_some() || self.machines_pane.window.is_none();
        if first && camcraft_app::machine::of_setup(&self.world, declared).1.is_none() {
            return self.open_machines_library(name);
        }
        if first {
            self.machines_pane.page = Page::Setup;
        }
        self.machines_pane.window = Some(name.to_owned());
    }

    /// Open the Machines window for setup `name` on its Library page, with
    /// the cursor in the search box ("Change..." of the setup's machine).
    pub(crate) fn open_machines_library(&mut self, name: &str) {
        self.machines_pane.window = Some(name.to_owned());
        self.machines_pane.page = Page::Library;
        self.machines_pane.pick = None;
        // The library opens on the machine in use, not on an older
        // pick or search.
        self.machines_pane.selected = None;
        self.machines_pane.browse.show_all();
        library::show(self);
        self.machines_pane.browse.focus = true;
    }

    /// The door of `actions::target`: a setup's Machine node opens the window
    /// for that setup (and nothing else changes). `false` for each other target.
    pub(crate) fn machine_node_opens_window(&mut self, t: &UiTarget) -> bool {
        let UiTarget::SetupNode(name, SetupPage::Machine) = t else { return false };
        self.open_machines_window(name);
        true
    }
}

/// The window's card on a screen of `size`: its outer rect (the shared
/// library frame's; the tests measure the window by it).
#[cfg(test)]
pub(crate) use super::library_view::frame::card;

/// The footer's way out of an editor.
pub(crate) const CLOSE_EDITOR: &str = "Close editor";

fn window_id() -> Id {
    Id::unique(HOST)
}

/// Draw the window when it is open. The title row's close, the footer's
/// Close, or Escape while it is the top window, closes it; nothing is queued
/// then. The footer's primary action and its file actions belong to the
/// Library page; the primary mounts the machine and closes the window (flow
/// v2 slice 32).
pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    // Flow v2 slice 41: the editor of the mounted machine stands in this
    // window, also when it was opened from another place.
    let editing = state.machine_editor.is_some();
    let active = || camcraft_app::setup::active(&state.world).unwrap_or_default();
    let Some(setup) = state.machines_pane.window.clone().or_else(|| editing.then(active)) else { return };
    if editing {
        edit_window(ctx, state);
        return;
    }
    let title = match &state.machines_pane.pick {
        Some(p) => pick::title(p),
        None if setup.is_empty() => TITLE.to_owned(),
        None => format!("{TITLE} - {setup}"),
    };
    let on_library = state.machines_pane.page == Page::Library;
    let gate = if on_library { library::gate(state) } else { Default::default() };
    // A machine file in the editor: its save, its copy and the way out.
    let draft = state.machines_pane.editor.as_ref().filter(|_| on_library).map(|ed| ed.reasons.is_empty());
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let frame = match draft {
        Some(ready) => Frame { id: window_id(), icon: "settings", title: &title, primary: file_editor::SAVE, ready, close: CLOSE_EDITOR, third: ready.then_some(file_editor::SAVE_AS), whole: false },
        None => Frame { id: window_id(), icon: "settings", title: &title, primary: &gate.label, ready: gate.ready(), close: "Close", third: None, whole: false },
    };
    let (closed, action) = frame::window(
        ctx,
        &frame,
        state,
        |ui, s, body_h| body(ui, s, &setup, body_h),
        |ui, s| {
            if on_library {
                let why = match draft {
                    Some(ready) => (!ready).then_some(file_editor::BLOCKED),
                    None => gate.reason(),
                };
                super::kit_window::primary_hint(ui, || if draft.is_some() { "Write this machine file (asks first)".to_owned() } else { gate.hint() });
                actions::file_actions(ui, s, HOST);
                super::library_view::item_menu::reason(ui, why);
            }
        },
    );
    actions::confirms(ctx, state);
    if !closed && let (Some(_), Some(ed)) = (draft, state.machines_pane.editor.as_mut()) {
        match action {
            Action::Ok => file_editor::ask_save(ed),
            Action::Apply => ed.prompt = Some(file_editor::Prompt::SaveAs),
            // Escape closes the window; the draft waits for the next visit.
            Action::Cancel if escape => state.machines_pane.window = None,
            Action::Cancel if file_editor::ask_close(ed) => state.machines_pane.editor = None,
            _ => {}
        }
        return;
    }
    let used = action == Action::Ok && on_library && library::assign(state);
    if closed || action == Action::Cancel || used {
        state.machines_pane.window = None;
        state.machines_pane.pick = None;
    }
}

/// The window while the editor of the mounted machine is open: the editor in
/// place of the pages, and Close editor, Revert and Apply in the footer. A key
/// neither applies nor drops the draft.
fn edit_window(ctx: &egui::Context, state: &mut State) {
    use super::machine_editor as editor;
    let title = state.machine_editor.as_ref().map(editor::title).unwrap_or_default();
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let frame = Frame { id: window_id(), icon: "settings", title: &title, primary: "Apply", ready: true, close: CLOSE_EDITOR, third: Some(editor::REVERT), whole: false };
    let (closed, action) = frame::window(
        ctx,
        &frame,
        state,
        |ui, s, height| {
            ScrollArea::both().id_salt("machine-editor").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
                // A dense form with wide rows, made for CamCraft's own rows.
                ui.set_style(ui.ctx().global_style());
                editor::body(ui, s);
            });
        },
        |_, _| {},
    );
    match action {
        _ if closed => {
            state.machines_pane.window = None;
            editor::leave(state);
        }
        Action::Ok => editor::apply(state),
        Action::Apply => editor::revert(state),
        Action::Cancel if !escape => editor::leave(state),
        _ => {}
    }
}

/// The page switch, then the page, in a block `height` tall.
fn body(ui: &mut Ui, state: &mut State, setup: &str, height: f32) {
    let t = Tokens::get();
    if state.machines_pane.pick.is_some() {
        let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
        return place(ui, "machines-library", room, |ui| library::page(ui, state, HOST, 0.0));
    }
    let mut page = state.machines_pane.page as usize;
    let (changed, under) = frame::pages(ui, ("machines-pages", "machines_page"), &PAGES, &mut page, height);
    if changed {
        state.machines_pane.page = if page == 0 { Page::Setup } else { Page::Library };
        if page != 0 {
            library::show(state);
        }
    }
    let page = state.machines_pane.page;
    // The setup's long form takes the smaller gap: its last row then fits at 768 px.
    let gap = if page == Page::Library { t.space_12 } else { t.space_4 };
    let below = Rect::from_min_max(pos2(under.left(), under.top() + gap), under.max);
    match page {
        Page::Library => place(ui, "machines-library", below, |ui| library::page(ui, state, HOST, 0.0)),
        Page::Setup => {
            let half = (SETUP_W / 2.0).min(below.width() / 2.0);
            let column = Rect::from_x_y_ranges(below.center().x - half..=below.center().x + half, below.y_range());
            place(ui, "machines-setup", column, |ui| {
                super::kit_window::wrap_text(ui);
                ScrollArea::vertical().id_salt("machines_window_setup").auto_shrink([false, false]).show(ui, |ui| {
                    solidcraft_ui_kit::scope(ui, |ui| super::setup_pages::machine_body(ui, state, (!setup.is_empty()).then_some(setup)));
                });
            });
        }
    }
}
