//! The Drill operation's Tool and Cutting data groups in the card grammar
//! (ui/card-layout/GRAMMAR.md, owner 22 Dec). Tool: the tool, one "Spindle
//! speed" (R3: the tool's speed until typed; a typed speed is this
//! operation's own, with the value dot and "Back to automatic" in the
//! field's menu - the second row "Operation spindle speed" is gone), Feed
//! with the feed per revolution as its result line, Coolant, and the plunge
//! feed behind "Advanced". Cutting data: the material read-only with the way
//! to the Stock group (R7), the tool's material and flutes, one status line
//! with the suggestion (G5) and one button, "Use suggestion" (G6). The
//! surface speed and the feed per revolution are result lines, not rows.
//! Every edit lands as before: the page draft (Apply), `ChangeTool`,
//! `ApplyCuttingData`.
//! Provenance: our own layout over the SolidCraft kit's rows, status line
//! and buttons, and this repo's cutting data; no vendor material.

use egui::Ui;

use camcraft_app::operation::OpParams;
use camcraft_app::tools::{Tool, ToolMaterial};
use camcraft_app::units::{self, Unit};
use camcraft_app::{cutting, model};

use crate::state::{CommandKind, State};

use super::super::fields::{combo, combo_owned, num_feed};
use super::super::issues_card::causes::TOOL_FIELD;
use super::super::layout::{grammar, prop_row, prop_row_hint};
use super::table::Rows;

/// The rows' labels.
pub(crate) const SPINDLE: &str = "Spindle speed";
pub(crate) const FEED: &str = "Feed";
pub(crate) const USE: &str = "Use suggestion";
/// The flute counts a combo offers.
const FLUTES: [u32; 6] = [1, 2, 3, 4, 5, 6];

/// The tool of the page's draft, when the document has it.
fn draft_tool(state: &State) -> Option<Tool> {
    model::find_by_name(&state.world, &state.op_ui.tool).and_then(|e| model::tool_of(&state.world, &e))
}

/// The Tool group of a Drill.
pub(super) fn tool(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    let u = state.units();
    grammar::form(ui, |ui| {
        tool_row(ui, state);
        if rows.live.is_some() {
            grammar::plain_row(ui, "", |ui| super::header::library_door(ui, state));
        }
        if let Some(t) = draft_tool(state) {
            spindle(ui, state, &t, u);
            feed(ui, state, &t, u);
        }
        coolant(ui, state, rows.live.is_some());
    });
    cutting_data(ui, state, rows.target, rows.pal);
}

/// The Tool group of a Wire Contour (flow slice 52): the wire and the way
/// to the library, then the page's rows (the feed is the control's). A wire
/// turns no spindle and has no coolant.
pub(super) fn tool_wire(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    grammar::form(ui, |ui| {
        tool_row(ui, state);
        if rows.live.is_some() {
            grammar::plain_row(ui, "", |ui| super::header::library_door(ui, state));
        }
        super::super::params_page::params_fields(ui, state, super::table::GroupId::Tool.section());
    });
}

/// The Tool group of every other kind that mounts a library tool, on the
/// Drill's pattern (coordinator, 22 Dec): Tool, one Spindle speed with Vc in
/// it, the kind's own feed rows, Coolant; then Cutting data with the feed
/// per tooth.
pub(super) fn tool_any(ui: &mut Ui, state: &mut State, rows: &Rows<'_>) {
    let u = state.units();
    grammar::form(ui, |ui| {
        tool_row(ui, state);
        if rows.live.is_some() {
            grammar::plain_row(ui, "", |ui| super::header::library_door(ui, state));
        }
        if let Some(t) = draft_tool(state) {
            spindle(ui, state, &t, u);
        }
        // Coolant before the kind's feed rows: their Advanced fold ends the group (G2).
        coolant(ui, state, rows.live.is_some());
        super::super::params_page::params_fields(ui, state, super::table::GroupId::Tool.section());
    });
    cutting_data(ui, state, rows.target, rows.pal);
}

fn tool_row(ui: &mut Ui, state: &mut State) {
    let tools = state.tool_names();
    if tools.is_empty() {
        grammar::value(ui, TOOL_FIELD, "none - the Tools group has a catalog");
        return;
    }
    let mut idx = tools.iter().position(|t| *t == state.op_ui.tool).unwrap_or(0);
    let before = idx;
    // The tool's glyph and the library's picker (each item paints its kind).
    let control = prop_row(ui, TOOL_FIELD, |ui| {
        super::super::tool_icons::named_glyph(ui, &state.world, &state.op_ui.tool);
        super::super::tool_icons::tool_combo(ui, &state.world, "op_tool", &mut idx, &tools);
        ui.min_rect()
    });
    // An issue whose cause is the tool lands here (flow design 2.7).
    if super::super::layout::field_find::take(ui.ctx(), TOOL_FIELD) {
        ui.scroll_to_rect(control, Some(egui::Align::Center));
    }
    super::super::layout::field_mark::paint(ui, TOOL_FIELD, control);
    if idx != before
        && let Some(t) = tools.get(idx)
    {
        state.put_tool_in_draft(t);
    }
    if let Some(t) = draft_tool(state) {
        // D17: the number that the program has, on the machine of the setup.
        let setup = crate::interact::shown_setup(state);
        let number = camcraft_app::tool_numbers_on::in_setup(&state.world, setup.as_deref(), &state.op_ui.tool)
            .ok()
            .flatten()
            .map(|n| format!("T{n} · "))
            .unwrap_or_default();
        let tip = if t.tip_angle.is_finite() && t.tip_angle > 0.0 { format!(" · {:.0}°", t.tip_angle) } else { String::new() };
        let u = state.units();
        grammar::result(ui, &format!("{number}{} \u{d8}{}{tip}", t.kind, units::len(t.diameter, u, 3)));
    }
}

/// #8143 (main): the speed the post commands when the operation states
/// none - the tool's row for the material in force on the operation's
/// setup (`cutting_rows::rpm_in`, the same answer as `posted_rpm_in`).
fn auto_rpm(state: &State, t: &Tool) -> f64 {
    let live = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e));
    let setup = match live {
        Some(op) => op.setup,
        None => camcraft_app::setup::active(&state.world),
    };
    camcraft_app::cutting_rows::rpm_in(&state.world, setup.as_deref(), t)
}

/// Where the automatic speed comes from, in words ("the Aluminium row").
fn auto_source(state: &State, t: &Tool) -> String {
    let live = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e));
    let setup = match live {
        Some(op) => op.setup,
        None => camcraft_app::setup::active(&state.world),
    };
    camcraft_app::cutting_rows::speed_source(t, camcraft_app::stock_material::in_force(&state.world, setup.as_deref()))
}

fn spindle(ui: &mut Ui, state: &mut State, t: &Tool, u: Unit) {
    let auto = auto_rpm(state, t);
    // Owner rule of 22 Dec: the operation runs the tool's speed unless it
    // states its own; what is typed here is the operation's own (stored as
    // rpm, as on main), and "Back to automatic" gives the tool's back. The
    // field shows rpm or surface speed (#225's switch, coordinator 22 Dec);
    // the other one is the dim word in the field.
    let typed = state.op_ui.spindle_rpm;
    let rpm_now = typed.unwrap_or(auto);
    let as_vc = state.spindle_as_vc;
    let vc_of = |rpm: f64| super::super::spindle_row::surface_speed(rpm, t.diameter, u);
    let shown = if as_vc { vc_of(rpm_now) } else { rpm_now };
    let vc_unit = if u == Unit::Inches { "SFM" } else { "m/min" };
    let suffix = if as_vc { if u == Unit::Inches { " SFM" } else { " m/min" } } else { " rpm" };
    // The value being typed is held until the field is left (Enter moves the
    // focus on through the pane's field ring), then it lands in the draft.
    let id = ui.make_persistent_id(("op-spindle-held", as_vc));
    let held = ui.data(|d| d.get_temp::<f64>(id));
    let mut v = held.unwrap_or(shown);
    let mut flip = false;
    let r = prop_row(ui, SPINDLE, |ui| {
        let width = super::super::layout::field_width(ui, 96.0);
        let h = ui.spacing().interact_size.y;
        let layout = egui::Layout::centered_and_justified(ui.layout().main_dir()).with_main_align(egui::Align::Min).with_cross_align(egui::Align::Min);
        let field = super::super::fields::numeric::Field { suffix, max_decimals: Some(0), ..super::super::fields::numeric::Field::new(10.0) };
        let r = ui.allocate_ui_with_layout(egui::vec2(width, h), layout, |ui| super::super::fields::numeric::add(ui, &mut v, 0.0..=200_000.0, field)).inner;
        grammar::note_field(r.rect, true);
        super::super::layout::name_by_row(ui, r)
    });
    if typed.is_some() {
        grammar::typed_dot(ui, r.rect, "typed for this operation - the field's menu has Back to automatic");
    }
    // The field menu: Back to automatic, and the unit the field shows
    // (#225's rpm / surface switch; R1 keeps the field column clear).
    let unit_item = if as_vc { SHOW_RPM } else { SHOW_VC };
    let back = [
        solidcraft_ui_kit::Item::action(grammar_back(), grammar_back(), "").on_if(typed.is_some()),
        solidcraft_ui_kit::Item::action(unit_item, unit_item, ""),
    ];
    let editing = r.has_focus() || r.dragged();
    // Typed into (not only focused): a confirmed value is the operation's
    // own even when it equals the number shown (as main stores it), so a
    // later material or tool change never moves a speed the user typed.
    // The kit's field reports a change only when the value moves, so a typed
    // number equal to the shown one is seen in the keys typed into it.
    let touched_id = id.with("touched");
    let typed_keys = ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(e, egui::Event::Text(_) | egui::Event::Paste(_))
                || matches!(e, egui::Event::Key { key: egui::Key::Backspace | egui::Key::Delete, pressed: true, .. })
        })
    });
    if editing && (r.changed() || typed_keys) {
        ui.data_mut(|d| d.insert_temp(touched_id, true));
    }
    let touched = ui.data(|d| d.get_temp::<bool>(touched_id)).unwrap_or(false);
    if editing {
        ui.data_mut(|d| d.insert_temp(id, v));
    } else {
        ui.data_mut(|d| {
            d.remove::<f64>(id);
            d.remove::<bool>(touched_id);
        });
    }
    let landed = (!editing && !flip)
        .then(|| {
            let moved = Some(v).filter(|v| (v - shown).abs() > 1e-6).or(held.filter(|h| (h - shown).abs() > 1e-6));
            // Typed, and equal to the number shown: that number is the operation's own.
            if touched { moved.or(Some(v)) } else { moved }
        })
        .flatten();
    let picked = solidcraft_ui_kit::Menu::context_items(&r, &back).map(|i| i.id);
    if picked.as_deref() == Some(unit_item) {
        flip = true;
    }
    if flip {
        state.spindle_as_vc = !as_vc;
        ui.data_mut(|d| d.remove::<f64>(id));
    } else if picked.is_some() {
        state.op_ui.spindle_rpm = None;
    } else if let Some(v) = landed {
        // A typed surface speed is this operation's rpm for its tool.
        let rpm = if as_vc { super::super::spindle_row::rpm_for(v, t.diameter, u) } else { Some(v) };
        match rpm {
            Some(rpm) => {
                // The machine of the operation's setup (main's op_row).
                let setup = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e)).and_then(|op| op.setup);
                let max = camcraft_app::machine::of_setup(&state.world, setup.as_deref()).1.and_then(|m| m.spindle_max);
                let (rpm, held) = super::super::spindle_row::hold_to_machine(rpm, max);
                // A typed speed is the operation's own, also when it equals
                // the tool's number or a row's: the post writes what was typed.
                state.op_ui.spindle_rpm = (rpm > 0.0).then_some(rpm);
                if let Some(note) = held {
                    *state.status = note;
                }
            }
            None => *state.status = "a surface speed needs the tool's diameter".to_owned(),
        }
    }
    let rpm_now = state.op_ui.spindle_rpm.unwrap_or(auto);
    let from = if state.op_ui.spindle_rpm.is_some() { "typed for this operation".to_owned() } else { format!("from {}", auto_source(state, t)) };
    let (text, short) = if as_vc {
        (format!("S {rpm_now:.0} rpm · {from}"), format!("S {rpm_now:.0}"))
    } else {
        let vc = vc_of(rpm_now);
        (format!("Vc {vc:.0} {vc_unit} · {from}"), format!("Vc {vc:.0}"))
    };
    grammar::result_as(ui, &text, &short);
    // The machine's limit is a fact of the job: in view, not only in a hover.
    if let Some(op) = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e)) {
        for note in cutting::spindle_override_notes(&state.world, &op, t) {
            grammar::line(ui, &note);
        }
    }
}

/// The field menu items that switch the unit the speed shows in.
pub(crate) const SHOW_VC: &str = "Show surface speed (Vc)";
pub(crate) const SHOW_RPM: &str = "Show rpm";

/// The words of the field menu item that gives a typed value back.
fn grammar_back() -> &'static str {
    super::super::vise_card::BACK
}

fn feed(ui: &mut Ui, state: &mut State, t: &Tool, u: Unit) {
    let rpm = state.op_ui.spindle_rpm.unwrap_or_else(|| auto_rpm(state, t));
    // The feed keeps its own row in both densities: a machinist checks a
    // drill by its feed per revolution, which stands in the field.
    // The drill's one feed is the F its cycle posts: the plunge feed
    // (coordinator check, 23 Dec: Feed 137 posted F620). The row shows that
    // and a typed value writes both fields, so they never part; an opened
    // page never changes a saved file.
    let OpParams::Drill { feed, plunge_feed, .. } = &mut state.op_ui.params else { return };
    let mut cycle = *plunge_feed;
    prop_row(ui, FEED, |ui| num_feed(ui, u, &mut cycle));
    if (cycle - *plunge_feed).abs() > 1e-9 {
        (*feed, *plunge_feed) = (cycle, cycle);
    }
    if rpm > 0.0 && cycle.is_finite() {
        let per_rev = cycle / rpm;
        grammar::result(ui, &format!("{} {}/rev", units::len(per_rev, u, 3), u.suffix()));
    }
}

fn coolant(ui: &mut Ui, state: &mut State, exists: bool) {
    if !exists {
        return;
    }
    use camcraft_app::operation::CoolantMode;
    let labels: Vec<String> = CoolantMode::ALL.iter().map(|m| m.label().to_owned()).collect();
    let mut idx = CoolantMode::ALL.iter().position(|m| *m == state.op_ui.coolant).unwrap_or(1);
    let before = idx;
    prop_row_hint(ui, "Coolant", "the cutting fluid the post switches on for this operation, by the machine's own code", |ui| {
        combo_owned(ui, "drill_coolant", &mut idx, &labels)
    });
    if idx != before
        && let Some(m) = CoolantMode::ALL.get(idx)
    {
        state.op_ui.coolant = *m;
    }
}

/// The Cutting data group of a Drill (`feeds_page::cutting_group` for the
/// other kinds).
/// The group's header is the page's group header (G1), open by default;
/// its summary says whether a suggestion stands.
fn cutting_data(ui: &mut Ui, state: &mut State, name: &str, pal: &super::super::theme::Tokens) {
    let Some(op) = model::find_by_name(&state.world, name).and_then(|e| model::operation_of(&state.world, &e)) else { return };
    let id = egui::Id::unique("drill-cutting-data-open");
    let open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
    let summary = match cutting::suggest(&state.world, name) {
        Ok(s) => format!("suggests S{:.0} · F{:.0}", s.rpm, s.feed),
        Err(_) => "no suggestion".to_owned(),
    };
    let marks = super::groups::Marks { warn: None, field: false, check: None };
    let warn = ui.visuals().warn_fg_color;
    if super::groups::header(ui, pal, warn, CUTTING_DATA, &summary, &marks, open).clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(id, !open));
    }
    if open {
        grammar::form(ui, |ui| cutting_body(ui, state, name, &op));
    }
}

/// The group's title.
pub(crate) const CUTTING_DATA: &str = "Cutting data";

fn cutting_body(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation) {
    let setup = model::find_by_name(&state.world, name).and_then(|e| camcraft_app::program_entry::effective_setup(&state.world, &e));
    let in_force = camcraft_app::stock_material::in_force(&state.world, setup.as_deref());
    if grammar::value_link(ui, "Material", in_force.map_or("Not stated", |m| m.label()), "Stock") {
        if let Some(s) = setup.clone().filter(|s| !s.is_empty()) {
            state.pending.push_back(CommandKind::ActivateSetup(Some(s)));
        }
        crate::actions::target(state, crate::state::UiTarget::Stock);
    }
    let tool_name = op.tool.clone();
    let Some(tool) = model::find_by_name(&state.world, &tool_name).and_then(|t| model::tool_of(&state.world, &t)) else { return };
    // Flow v2 slice 40: the row of the tool's table, against the page's values.
    let shown = state.drafted_operation(name, op.clone());
    super::super::cutting_record::row(ui, state, &shown, &tool, in_force);
    let tm_names = ["Not stated", ToolMaterial::Hss.label(), ToolMaterial::Carbide.label()];
    let mut tm_idx = tool.tool_material.map_or(0, |m| m as usize + 1);
    prop_row_hint(ui, "Tool material", &format!("edits tool '{tool_name}' - every operation using it"), |ui| combo(ui, "drill.tool_material", &mut tm_idx, &tm_names));
    super::super::feeds_page::changes(ui, state, &tool_name);
    let tm = tm_idx.checked_sub(1).and_then(|i| ToolMaterial::ALL.get(i).copied());
    // A count the list does not hold (an 8-flute tool) stands at its end.
    let odd = tool.flutes.filter(|z| !FLUTES.contains(z));
    let counts: Vec<u32> = FLUTES.iter().copied().chain(odd).collect();
    let z_names: Vec<String> = std::iter::once("Not stated".to_owned()).chain(counts.iter().map(u32::to_string)).collect();
    let mut z_idx = tool.flutes.and_then(|z| counts.iter().position(|f| *f == z)).map_or(0, |i| i + 1);
    prop_row_hint(ui, "Flutes", &format!("edits tool '{tool_name}' - every operation using it"), |ui| combo_owned(ui, "drill.flutes", &mut z_idx, &z_names));
    super::super::feeds_page::changes(ui, state, &tool_name);
    let flutes = z_idx.checked_sub(1).and_then(|i| counts.get(i).copied());
    if tm != tool.tool_material || flutes != tool.flutes {
        state.pending.push_back(CommandKind::ChangeTool { name: tool_name.clone(), tool: Tool { tool_material: tm, flutes, ..tool.clone() } });
    } else if !matches!(state.op_ui.params, OpParams::Drill { .. }) {
        // A milling kind: the feed per tooth of its feeds, at the speed it runs.
        let op_tool = Tool { rpm: state.op_ui.spindle_rpm.unwrap_or_else(|| auto_rpm(state, &tool)), ..tool.clone() };
        super::super::feeds_page::op_chip_load_rows(ui, state, &op_tool, state.units(), false);
    }
    suggestion(ui, state, name, op, &tool);
}

/// The suggestion as the group's status line (G5) and its one button (G6).
fn suggestion(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation, tool: &Tool) {
    let dirty = state.has_page_edits();
    let u = state.units();
    match cutting::suggest(&state.world, name) {
        Err(why) => {
            // Walk 4 (#8143): under a stated stock material, "pick one first"
            // points at a choice this page does not have: say what is true.
            // Shop words (coordinator, 23 Dec): what is missing, not how the
            // code reads it; the engine's reason is the hover.
            let in_force = camcraft_app::stock_material::in_force(&state.world, op.setup.as_deref());
            let words = match in_force {
                Some(m) if why.to_string().starts_with("no workpiece material is stated") => format!("No suggestion for {}", m.label().to_lowercase()),
                _ => format!("No suggestion: {why}"),
            };
            solidcraft_ui_kit::check_status_line(ui, "drill-suggestion", &words, solidcraft_ui_kit::CheckStatus::Warning);
        }
        Ok(s) => {
            let mut params = op.params.clone();
            let feed_now = camcraft_app::cutting_hole::hole_feed(&op.params).or_else(|| cutting::feed_mut(&mut params).map(|f| *f)).unwrap_or(0.0);
            let rpm_now = camcraft_app::posting::posted_rpm_in(&state.world, op, tool);
            let same = (feed_now - s.feed).abs() < 1e-9 && (rpm_now - s.rpm).abs() < 1e-9;
            let words = format!("Suggested S{:.0} · F{} ({})", s.rpm, units::feed(s.feed, u), s.material.label());
            let status = if same { solidcraft_ui_kit::CheckStatus::Ok } else { solidcraft_ui_kit::CheckStatus::Warning };
            solidcraft_ui_kit::check_status_line(ui, "drill-suggestion", &words, status);
            let why = if dirty {
                Some("apply or revert the page's own edits first - a suggestion never overwrites typing")
            } else if same {
                Some("the operation already runs the suggestion")
            } else {
                None
            };
            let mut ok = super::super::layout::kit_button(ui, why.is_none(), false, USE).on_hover_text("write the suggested spindle speed and feed (one undoable command)");
            if let Some(w) = why {
                ok = ok.on_disabled_hover_text(w);
            }
            if ok.clicked() {
                state.pending.push_back(CommandKind::ApplyCuttingData(name.to_owned()));
            }
        }
    }
}
