//! The browser pane (#343, split from `panes`): the global view toggles,
//! then the tree, drawn by the SolidCraft kit's Browser (#5952,
//! `browser_kit`), with its click law here. A setup node's radio queues
//! `ActivateSetup` (view state since slice 43, no undo step); its row, an
//! operation row and an entry row activate their setup the same way first:
//! the bodies of the page edit the active setup's stock, zero and mount, so
//! they never edit a setup that the clicked node does not belong to.
//! Provenance: our own port of the imgui browser (our code) and the
//! maintainer's per-node behaviour (#343); no HSMWorks material consulted.

use std::collections::HashMap;

use egui::Ui;

use camcraft_app::{model, setup};

use crate::actions;
use crate::state::{CommandKind, SetupPage, State, UiTarget};
use crate::viewport::ProjectionMode;

use super::browser_kit::{self, Act};
use super::browser_tree::{Leaf, browser_rows};
use super::browser_setup_props::Prop;
use super::icons::IconSet;
use super::layout::{
    Look, Seg, button, checkbox, choice_line, kit_checkbox, kit_menu_compact, kit_segments, shelf_popup,
};
use super::theme::{Tokens, clamp};

#[path = "cut_recipe_dialog.rs"]
pub(super) mod cut_recipe_dialog;

/// The browser pane.
pub fn browser(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>) {
    shelf_popup::sync(ui.ctx(), state);
    // One compact chrome row: the view
    // switches behind a door, and the two whole-tree gestures beside
    // it. The tree starts right under it instead of under five rows
    // of checkboxes.
    egui::Frame::NONE
        .fill(pal.strip_fill())
        .inner_margin(egui::Margin::symmetric(
            clamp::range(pal.tree_pad_x, clamp::SPACING).round() as i8,
            clamp::range(pal.tree_pad_y, clamp::SPACING).round() as i8,
        ))
        .show(ui, |ui| {
            // Wrap the chrome at the visible pane edge so the tree below
            // keeps its trailing eyes and actions inside the pane.
            fit_to_pane(ui);
            ui.horizontal_wrapped(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                // #6302: View, Expand all and Collapse all stay on one row at
                // the default pane width: a short door and a small gap.
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().button_padding.x = 3.0;
                let _ = kit_menu_compact(ui, "browser_view_door", "View", |ui| view_menu(ui, state));
                if solidcraft_ui_kit::button(ui, "Expand all", solidcraft_ui_kit::Button::Normal)
                    .on_hover_text("Open every branch")
                    .clicked()
                {
                    state.set_browser_open(true);
                }
                if solidcraft_ui_kit::button(ui, "Collapse all", solidcraft_ui_kit::Button::Normal)
                    .on_hover_text("Fold every branch")
                    .clicked()
                {
                    state.set_browser_open(false);
                }
            });
        });
    ui.add_space(2.0);
    ui.scope(|ui| {
        fit_to_pane(ui);
        tree(ui, state, pal, icons);
    });
}

fn fit_to_pane(ui: &mut Ui) {
    let room = (ui.clip_rect().right() - ui.cursor().left()).min(ui.available_width()).max(0.0);
    ui.set_max_width(room);
}

fn tree(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>) {
    let (rows, leaves) = browser_rows(state);
    let setups = op_setups(state, &leaves);
    // The kit's menus read the state while the kit holds the Browser's own
    // gesture state: take that out for the pass and put it back.
    let mut kit = std::mem::take(&mut state.browser);
    let (drawn, acts) = browser_kit::show_with_menus(ui, &mut kit, &rows, &leaves, &setups, icons, Some(state));
    state.browser = kit;
    let rename_row = super::model_group_menu::tree_rename(ui, state, &drawn, &leaves);
    for act in acts {
        // The row under the name field takes no click of its own.
        if !matches!(act, Act::Click(ix) if Some(ix) == rename_row) {
            run(ui.ctx(), state, &leaves, act);
        }
    }
    super::model_group_menu::tree_picker(ui, state, pal, &drawn, &leaves);
}

/// The setup of each operation and entry row: a drag lands only within it.
fn op_setups(state: &State, leaves: &[Leaf]) -> HashMap<usize, Option<String>> {
    leaves
        .iter()
        .enumerate()
        .filter_map(|(ix, leaf)| match leaf {
            Leaf::Op(name) | Leaf::Entry(name) => Some((
                ix,
                model::find_by_name(&state.world, name)
                    .and_then(|e| camcraft_app::program_entry::effective_setup(&state.world, &e)),
            )),
            _ => None,
        })
        .collect()
}

/// Run one of the kit's events as CamCraft's command.
fn run(ctx: &egui::Context, state: &mut State, leaves: &[Leaf], act: Act) {
    let leaf = |ix: usize| leaves.get(ix).cloned();
    match act {
        Act::Click(ix) => {
            if let Some(leaf) = leaf(ix) {
                click(state, leaf);
            }
        }
        Act::Eye(ix) => {
            if let Some(leaf) = leaf(ix) {
                eye(state, &leaf);
            }
        }
        Act::Activate(ix) => {
            if let Some(Leaf::Setup(name)) = leaf(ix) {
                focus(state, &name);
            }
        }
        Act::Fold(ix, open) => match leaf(ix) {
            Some(Leaf::Parent(section)) => state.set_section_open(section, open),
            Some(Leaf::Setup(name)) => state.set_setup_open(&name, open),
            Some(Leaf::Prop(name, p)) => state.set_prop_open(&name, p, open),
            Some(Leaf::ModelGroup(key)) => state.set_model_group_expanded(&key, open),
            _ => {}
        },
        // The kit draws the menu (`browser_menu`): note its target.
        Act::Menu(ix) => state.tree_menu = super::browser_menu::target_of(leaves, ix),
        Act::MenuItem(_, id) if id == super::panes::import_model::TARGET => super::panes::run_cmd(super::panes::Cmd::Model, state),
        Act::MenuItem(ix, id) => super::browser_menu::pick(ctx, state, leaves, ix, &id),
        Act::Move { source, target, after } => {
            if let (Some(Leaf::Op(name) | Leaf::Entry(name)), Some(Leaf::Op(to) | Leaf::Entry(to))) = (leaf(source), leaf(target)) {
                state.pending.push_back(CommandKind::ReorderOperation { name, target: to, after });
            }
        }
        Act::Rename(ix) => match leaf(ix) {
            Some(Leaf::ModelGroup(key)) => state.begin_model_group_rename(&key),
            Some(Leaf::Op(name)) => super::tree_menu::rename(state, &name),
            _ => {}
        },
        // #5887: opens the Issues card at the row of its operation (and
        // selects the operation, as a click on the row does).
        // #6955: stops the generation of that operation (the Jobs tab's rule).
        Act::CancelGeneration(ix) => {
            if let Some(Leaf::Op(name)) = leaf(ix) {
                state.cancel_generation_of(&name);
            }
        }
        Act::ShowIssues(ix) => {
            let subject = leaf(ix);
            let name = match &subject {
                Some(Leaf::Op(name)) => Some(name.clone()),
                // A folded setup shows the state of its worst operation.
                Some(Leaf::Setup(setup)) => super::browser_tree::setup_state::refused_op(state, setup),
                _ => None,
            };
            if let Some(name) = name {
                click(state, Leaf::Op(name.clone()));
                state.issues_view.ask(&name);
            } else if let Some(cause) = subject.as_ref().and_then(|leaf| state.fixture_issue_for(leaf)) {
                state.issues_view.ask(&cause);
            }
        }
    }
}

/// Make `setup` the active setup unless it already is, or it is the
/// implicit setup of a setup-free document. Since slice 43 activation is
/// view state (`state_active_setup`): no undo step, no dirty flag.
pub(super) fn focus(state: &mut State, name: &str) {
    if name.is_empty() || setup::active(&state.world).as_deref() == Some(name) {
        return;
    }
    state.pending.push_back(CommandKind::ActivateSetup(Some(name.to_owned())));
}

/// Activate the setup of the operation or program entry `name` (slice 43).
pub(super) fn focus_owner(state: &mut State, name: &str) {
    let owner = model::find_by_name(&state.world, name)
        .and_then(|e| camcraft_app::program_entry::effective_setup(&state.world, &e));
    if let Some(setup) = owner {
        focus(state, &setup);
    }
}

/// The View door's contents: the same switches the inline block used to
/// show, now one click behind the header.
fn view_menu(ui: &mut Ui, state: &mut State) {
    if button(ui, super::setup_home::menu::NEW_SETUP).on_hover_text("The next clamping of the part: on this machine or on another one").clicked() {
        state.machines_pane.ask_new_setup = true;
        close_view_door(ui);
    }
    if button(ui, "Tool library…").clicked() {
        actions::target(state, UiTarget::Tool(String::new()));
        close_view_door(ui);
    }
    // #6570: machine selection and setup are in their own window.
    if button(ui, "Machines…").clicked() {
        let setup = camcraft_app::setup::active(&state.world).unwrap_or_default();
        state.open_machines_window(&setup);
        close_view_door(ui);
    }
    ui.separator();
    checkbox(ui, &mut state.show_world_axes, "Show world origin axes");
    // Owner test 22 Dec (7): the stock is drawn as left before the selected operation.
    if checkbox(ui, &mut state.session_prefs.library.raw_stock, "Show the raw stock").changed() {
        state.persist_prefs();
    }
    // Owner request 22 Dec evening (D2): the cards are Compact; this keeps the taller rows.
    if checkbox(ui, &mut state.session_prefs.library.comfortable_rows, "Comfortable rows").changed() {
        state.persist_prefs();
    }
    // #4494: "Show origin names" (#645) is a per-user setting now, in the
    // Settings window's Graphics section; the door links to it.
    if super::settings_moved::link(ui, state, super::settings_moved::LINK_ORIGIN_NAMES, super::settings_window::Section::Graphics) {
        close_view_door(ui);
    }
    let mut show_all_paths = state.show_all_paths;
    if checkbox(ui, &mut show_all_paths, "Show all toolpaths").changed() {
        if show_all_paths {
            state.show_all_toolpaths();
        } else {
            state.hide_all_toolpaths();
        }
    }
    // #6571: post selection and setup are in their own window.
    if button(ui, "Post process…").clicked() {
        let setup = camcraft_app::setup::active(&state.world).unwrap_or_default();
        state.open_post_window(&setup);
        close_view_door(ui);
    }
    // #1567: the machine's work envelope. Enabled only with a machine
    // mounted; the tooltip says why nothing is drawn when its travel
    // figures are missing. View state, never a command.
    let mounted = crate::work_envelope::machine_mounted(state);
    let tip = if mounted {
        crate::work_envelope::tooltip(state)
    } else {
        "Mount a machine on the active setup to show its work envelope.".to_owned()
    };
    ui.add_enabled_ui(mounted, |ui| kit_checkbox(ui, &mut state.show_work_envelope, "Show work envelope")).inner
        .on_hover_text(tip)
        .on_disabled_hover_text("Mount a machine on the active setup to show its work envelope.");
    // #2632: the operator-side arrow of the envelope. View state too.
    let envelope_on = mounted && state.show_work_envelope;
    ui.add_enabled_ui(envelope_on, |ui| kit_checkbox(ui, &mut state.show_operator_side, crate::operator_side::SWITCH)).inner
        .on_hover_text(crate::operator_side::TIP)
        .on_disabled_hover_text(crate::operator_side::TIP_OFF);
    // #6868: the generated model of the mounted 3-axis mill. View state
    // too; a machine with no picture disables the box and names why.
    let (can_show, tip) = crate::machine_view::switch(state);
    ui.add_enabled_ui(can_show, |ui| kit_checkbox(ui, &mut state.show_machine, crate::machine_view::LABEL)).inner
        .on_hover_text(&tip)
        .on_disabled_hover_text(tip);
    // The display mode moved to the viewport's Display menu (#2818).
    // Projection is view state the same way (#434): orthographic keeps
    // a side view straight - parallel edges, no converging - which is
    // what CAM eyeballing wants most of the time.
    choice_line(ui, false, |ui| {
        ui.label("Projection");
        let opts = [Seg::new(ProjectionMode::Perspective, "Perspective"), Seg::new(ProjectionMode::Orthographic, "Ortho")];
        // A nested dropdown would replace the View popup. Give the
        // segments their full width at the current theme's font size.
        let padding = solidcraft_theme::Tokens::get().space_16;
        let width = opts.iter().map(|o| solidcraft_ui_kit::ContentWidth::name(ui, o.label) + padding).sum();
        ui.set_min_width(width);
        kit_segments(ui, "Projection", &mut state.cam.projection, &opts, Look::Inline);
    });
}

fn close_view_door(ui: &mut Ui) {
    ui.close();
    ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
}

pub(super) fn eye(state: &mut State, leaf: &Leaf) {
    match leaf {
        Leaf::Model(n) | Leaf::Sketch(_, n) => State::toggle_visibility(&mut state.hidden_models, n),
        Leaf::ModelGroup(key) => state.toggle_model_group_visibility(key),
        Leaf::Op(n) => State::toggle_visibility(&mut state.hidden_paths, n),
        Leaf::Setup(n) => state.toggle_setup_display(n),
        _ => {}
    }
}

/// Open the Stock group of `setup`'s page with its block selected.
pub(super) fn open_stock(state: &mut State, setup: &str) {
    click(state, Leaf::Prop(setup.to_owned(), Prop::Stock));
}

pub(super) fn click(state: &mut State, leaf: Leaf) {
    match leaf {
        // A section header folds through the kit (`click_folds`).
        Leaf::Section | Leaf::Parent(_) => {}
        Leaf::Setup(name) => {
            focus(state, &name);
            state.pending.push_back(CommandKind::Select((!name.is_empty()).then(|| name.clone())));
            actions::target(state, UiTarget::SetupNode(name, SetupPage::Settings));
        }
        Leaf::Model(n) => {
            actions::target(state, UiTarget::Model(n.clone()));
            state.pending.push_back(CommandKind::Select(Some(n)));
        }
        Leaf::ModelGroup(key) => {
            actions::target(state, UiTarget::ModelGroup(key.clone()));
            state.pending.push_back(CommandKind::Select(Some(key)));
        }
        // #1863: a profile opens its Stock page (its placement lives
        // there) and is selected, so Del deletes it (undoable).
        Leaf::Sketch(s, n) => {
            focus(state, &s);
            actions::target(state, UiTarget::Stock);
            state.pending.push_back(CommandKind::Select(Some(n)));
        }
        // Slice 43 (flow v2 4.2): the active setup follows the selection.
        Leaf::Op(n) => {
            focus_owner(state, &n);
            actions::target(state, UiTarget::Operation(n.clone()));
            state.pending.push_back(CommandKind::Select(Some(n)));
        }
        // #155: selected, so Del deletes it (undoable); no page of its own.
        Leaf::Entry(n) => {
            focus_owner(state, &n);
            state.pending.push_back(CommandKind::Select(Some(n)));
        }
        // D2 fallback: a setup's row opens the matching group of its page.
        Leaf::Prop(setup, p) => {
            focus(state, &setup);
            actions::target_visible(state, p.target(&setup));
            // An empty row or group owns no entity. In particular Delete
            // must never fall back to a model selected on the previous row.
            let ctx = (!setup.is_empty()).then_some(setup.as_str());
            let entity = match p {
                Prop::Stock => setup::stock_entity(&state.world, ctx),
                Prop::WorkZero => setup::wcs_entity(&state.world, ctx),
                Prop::Tools | Prop::Fixtures => None,
            };
            let name = entity.and_then(|e| model::name_of(&state.world, &e));
            state.pending.push_back(CommandKind::Select(name));
        }
        Leaf::Tool(n) => {
            actions::target_visible(state, UiTarget::Tool(n.clone()));
            state.pending.push_back(CommandKind::Select(Some(n)));
        }
        // Flow slice 28: the program is no entity; the selection clears.
        Leaf::Program(path) => {
            state.show_program(&path);
            state.follow_shown_program();
            actions::target(state, UiTarget::Program);
            state.pending.push_back(CommandKind::Select(None));
        }
    }
}
