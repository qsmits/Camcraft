//! The Workholding group of the Setup page (and the Fixtures page), in the
//! card grammar (ui/card-layout/GRAMMAR.md, owner 22 Dec): one item for each
//! fixture the collision checks see (`fixture_rows`), the group's status
//! line at its foot (how deep the jaws grip the stock), then one button,
//! "Add workholding", whose menu holds the ways to add. The machine table
//! is a fact of the Machine group (`table_rows`). The page is layout only:
//! every edit still lands through its command (`MoveFixture`,
//! `SetFixtureFixed`, `UntagFixture`, `DeleteFixture`, `SetVise`, ...), and
//! the adds only queue the dialog arms and `TagFixture`.
//!
//! Provenance: our own layout over the SolidCraft kit's rows, status line,
//! button and menu, and our own commands; no vendor material.

use egui::Ui;

use camcraft_app::{fixture, model, units};

use crate::state::{CommandKind, FixtureUi, State};

use super::layout::grammar;

/// The workholding section of the Setups and Fixtures pages (M3.2 stage
/// B): the solids the collision law sees in this context. `ctx` is the
/// setup, `None` for the document's implicit one.
pub(super) fn fixtures_section(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let fixtures = fixture::tagged(&state.world, ctx);
    // A draft whose row vanished (deleted or untagged, here or via
    // undo) retires with it - the pane never edits a ghost.
    if !state.fixture_ui.name.is_empty() && !fixtures.iter().any(|(n, _)| n == &state.fixture_ui.name) {
        state.fixture_ui = FixtureUi::default();
    }
    state.retire_vise_opening_drafts();
    state.retire_plate_place_drafts();
    state.retire_mod_vise_drafts();
    state.retire_accessory_size_drafts();
    state.retire_profile_edit_drafts();
    grammar::form(ui, |ui| {
        for (name, entity) in &fixtures {
            let loc = model::transform_of(&state.world, entity).unwrap_or_default();
            let fixed = fixture::def_of(&state.world, entity).is_some_and(|d| d.fixed);
            super::fixture_rows::row(ui, state, name, &loc, fixed);
            ui.separator();
        }
        grip_status(ui, state, ctx, fixtures.is_empty());
        add_menu(ui, state, ctx);
    });
}

/// The status line of a setup that holds nothing yet.
pub(crate) const NONE_YET: &str = "No workholding: the collision checks see stock and part only.";
/// The same with a machine whose file states a table: the checks see it too.
pub(crate) const TABLE_ONLY: &str = "No workholding: the collision checks see stock, part and the machine table.";
/// The group's one action button (G6); its menu holds the ways to add.
pub(crate) const ADD: &str = "Add workholding";
/// The adds, in the menu's order (walk 4: the built-in vise first).
pub(crate) const ADDS: [&str; 5] = ["Add built-in vise\u{2026}", "Import fixture\u{2026}", "Add accessory\u{2026}", "Add fixture plate\u{2026}", "Add DXF / profile\u{2026}"];

/// The first row of the menu: the Workholding library (workholding DESIGN 6).
pub(crate) const FROM_LIBRARY: &str = "From the library\u{2026}";

/// The group's status line (G5): how deep the jaws grip the stock, or that
/// the checks see stock and part only.
fn grip_status(ui: &mut Ui, state: &State, ctx: Option<&str>, empty: bool) {
    if empty {
        let words = if fixture::table_box(&state.world, ctx).is_some() { TABLE_ONLY } else { NONE_YET };
        solidcraft_ui_kit::status_line(ui, words, solidcraft_ui_kit::StatusTone::Dim);
        return;
    }
    let u = state.units();
    let jaws = camcraft_app::vise_jaws::jaw_top_z(&state.world, ctx);
    let stock = super::issues_card::seat_rows::box_of(state, ctx);
    if let (Some(top), Some(b)) = (jaws, stock) {
        let grip = (top.min(b.max.z) - b.min.z).max(0.0);
        let mut words = format!("Grips {} {} of stock", units::len(grip, u, 3), u.suffix());
        let mut tone = solidcraft_ui_kit::CheckStatus::Ok;
        // A stock that lies between the jaws leaves the tool no way past them.
        if b.max.z < top - 1e-6 {
            words = format!("{words}, but its top lies {} {} below the top of the jaws. Type a height above the jaws to raise it", units::len(top - b.max.z, u, 3), u.suffix());
            tone = solidcraft_ui_kit::CheckStatus::Warning;
        }
        solidcraft_ui_kit::check_status_line(ui, "workholding-grip", &words, tone);
    }
}

/// "Add workholding" (G6): one primary button at the group foot whose menu
/// holds the adds, and "Mark <model> as fixture" with exactly one model
/// selected. The import greys with its reason in the browser build (#1431).
fn add_menu(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let setup = ctx.unwrap_or_default().to_owned();
    let import_off = state.browser_refusal_of(&CommandKind::ImportFixtureDialog).map(str::to_owned);
    let sel: Vec<String> = state
        .selected_names()
        .into_iter()
        .filter(|n| model::find_by_name(&state.world, n).is_some_and(|e| model::is_model(&state.world, &e)))
        .collect();
    let mut adds: Vec<solidcraft_ui_kit::Item> = ADDS.iter().enumerate().map(|(i, l)| solidcraft_ui_kit::Item::action(&i.to_string(), l, "")).collect();
    if let Some(item) = adds.get_mut(1) {
        *item = item.clone().on_if(import_off.is_none()).off_because(import_off.clone());
    }
    let mut items = vec![solidcraft_ui_kit::Item::action("library", FROM_LIBRARY, ""), solidcraft_ui_kit::Item::sep()];
    items.append(&mut adds);
    if let [name] = sel.as_slice() {
        items.push(solidcraft_ui_kit::Item::sep());
        items.push(solidcraft_ui_kit::Item::action("mark", &format!("Mark {name} as fixture"), ""));
    }
    // The button row (G6): the menu first, then the save of the whole stack.
    let holds = !fixture::tagged(&state.world, ctx).is_empty();
    let resp = ui
        .horizontal(|ui| {
            let resp = super::layout::kit_primary(ui, true, &format!("{ADD}\u{2026}"));
            if holds {
                super::workholding_window::setup_page::save_button(ui, state, ctx);
            }
            resp
        })
        .inner;
    resp.ctx.accesskit_node_builder(resp.id, |b| b.set_label(ADD));
    let Some(picked) = solidcraft_ui_kit::Menu::button_items(&resp, &items) else { return };
    let cmd = match picked.id.as_str() {
        "library" => return state.open_workholding_library(setup),
        // #788: a generic parametric vise, placed in one undoable step.
        "0" => CommandKind::BuiltinViseDialog(setup),
        "1" => CommandKind::ImportFixtureDialog,
        // #789: parallels, blocks, strap clamps, soft jaws.
        "2" => CommandKind::AccessoryDialog(setup),
        // #819: a parametric grid plate, fixtures placed on its holes.
        "3" => CommandKind::FixturePlateDialog(setup),
        // #744: spun turning or extruded milling profile / DXF fixture.
        "4" => CommandKind::ProfileFixtureDialog(setup),
        "mark" => match sel.into_iter().next() {
            Some(name) => CommandKind::TagFixture { name, setup: ctx.map(str::to_owned) },
            None => return,
        },
        _ => return,
    };
    state.pending.push_back(cmd);
}

/// The machine table as facts of the Machine group (card grammar, section
/// 3): its span and its top, read from the machine file.
pub(super) fn table_rows(ui: &mut Ui, state: &State, ctx: Option<&str>) {
    let Some(t) = fixture::table_box(&state.world, ctx) else { return };
    let u = state.units();
    let minus = |s: String| s.replace('-', "\u{2212}");
    grammar::form(ui, |ui| {
        let span = format!("{} \u{d7} {} {}", units::len(t.max.x - t.min.x, u, 0), units::len(t.max.y - t.min.y, u, 0), u.suffix());
        grammar::value(ui, "Table", &span);
        grammar::value(ui, "Table top", &format!("Z {} {}", minus(units::len(t.max.z, u, 3)), u.suffix()));
        grammar::result(ui, "from the machine file");
    });
}
