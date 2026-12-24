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
            super::super::holes_page::picker::tool_group(ui, state);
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
            super::super::holes_page::picker::tool_group(ui, state);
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
        // What another tool kept of this operation (owner, 23 Dec).
        if let Some(words) = state.kept_words() {
            grammar::line(ui, words);
        }
    }
}

/// #8143 (main): the speed the post commands when the operation states
/// none - the tool's row for the material in force on the operation's
/// setup (`cutting_rows::rpm_in`, the same answer as `posted_rpm_in`).
fn auto_rpm(state: &State, t: &Tool) -> f64 {
    if let Some(rpm) = state.draft_given_rpm() {
        return rpm;
    }
    let live = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e));
    let setup = match live {
        Some(op) => op.setup,
        None => camcraft_app::setup::active(&state.world),
    };
    camcraft_app::cutting_rows::rpm_in(&state.world, setup.as_deref(), t)
}

/// Where the automatic speed comes from, in words ("from the Aluminium row").
fn auto_source(state: &State, t: &Tool) -> String {
    let given = state.draft_given_rpm();
    let live = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e));
    let Some(op) = live.map(|op| state.drafted_operation(&state.op_ui.name, op)) else { return "from the tool".to_owned() };
    let material = camcraft_app::stock_material::in_force(&state.world, op.setup.as_deref());
    let op = camcraft_app::schema::Operation { spindle_rpm: given, ..op };
    format!("from {}", camcraft_app::cutting_law::speed_from(&op, t, material))
}

fn spindle(ui: &mut Ui, state: &mut State, t: &Tool, u: Unit) {
    let auto = auto_rpm(state, t);
    if synchronised(state, Some(t)) {
        grammar::value(ui, SPINDLE, &format!("{auto:.0} rpm"));
        grammar::result(ui, "Set the speed on the tool for tapping.");
        if state.op_ui.spindle_rpm.is_some()
            && grammar::value_link(ui, "", "Operation speed must be cleared for tapping", grammar_back())
        {
            state.op_ui.spindle_rpm = None;
        }
        return;
    }
    let live = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e));
    let setup = match &live {
        Some(op) => op.setup.clone(),
        None => camcraft_app::setup::active(&state.world),
    };
    if super::super::spindle_row::css_row(ui, state, setup.as_deref(), t, u) {
        return;
    }
    let turning = state.op_ui.params.kind().info().family() == camcraft_app::operation::Family::Turn;
    let diameter = super::super::spindle_row::speed_diameter(state, setup.as_deref(), t);
    // Owner rule of 22 Dec: the operation runs the tool's speed unless it
    // states its own; what is typed here is the operation's own (stored as
    // rpm, as on main), and "Back to automatic" gives the tool's back. The
    // field shows rpm or surface speed (#225's switch, coordinator 22 Dec);
    // the other one is the dim word in the field.
    let typed = state.op_ui.spindle_rpm.filter(|_| state.draft_given_rpm().is_none());
    let rpm_now = typed.unwrap_or(auto);
    let as_vc = state.spindle_as_vc;
    let vc_of = |rpm: f64| super::super::spindle_row::surface_speed(rpm, diameter, u);
    let shown = if as_vc { vc_of(rpm_now) } else { rpm_now };
    let vc_unit = if u == Unit::Inches { "SFM" } else { "m/min" };
    let suffix = if as_vc { if u == Unit::Inches { " SFM" } else { " m/min" } } else { " rpm" };
    let mut v = shown;
    let (r, committed) = prop_row(ui, SPINDLE, |ui| {
        let width = super::super::layout::field_width(ui, 96.0);
        let h = ui.spacing().interact_size.y;
        let layout = egui::Layout::centered_and_justified(ui.layout().main_dir()).with_main_align(egui::Align::Min).with_cross_align(egui::Align::Min);
        let field = super::super::fields::numeric::Field { suffix, max_decimals: Some(0), ..super::super::fields::numeric::Field::new(10.0) };
        let (r, committed) = ui.allocate_ui_with_layout(egui::vec2(width, h), layout, |ui| super::super::fields::numeric::add_with_commit(ui, &mut v, 0.0..=200_000.0, field)).inner;
        grammar::note_field(r.rect, true);
        (super::super::layout::name_by_row(ui, r), committed)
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
    let picked = solidcraft_ui_kit::Menu::context_items(&r, &back).map(|i| i.id);
    if picked.as_deref() == Some(unit_item) {
        state.spindle_as_vc = !as_vc;
    } else if picked.is_some() {
        state.op_ui.spindle_rpm = None;
    } else if committed {
        let rpm = if as_vc { super::super::spindle_row::rpm_for(v, diameter, u) } else { Some(v) };
        if let Some(why) = super::super::spindle_row::refusal(rpm, as_vc, diameter) {
            *state.status = if as_vc && turning && diameter <= 0.0 {
                "Spindle speed not changed: a positive work diameter is needed".to_owned()
            } else {
                why.to_owned()
            };
        } else if let Some(rpm) = rpm {
            let max = camcraft_app::machine::of_setup(&state.world, setup.as_deref()).1.and_then(|m| m.spindle_max);
            let (rpm, held) = super::super::spindle_row::hold_to_machine(rpm, max);
            if let Some(why) = super::super::spindle_row::refusal(Some(rpm), as_vc, diameter) {
                *state.status = why.to_owned();
            } else {
                state.op_ui.spindle_rpm = Some(rpm);
                if let Some(note) = held {
                    *state.status = note;
                }
            }
        }
    }
    let rpm_now = state.op_ui.spindle_rpm.unwrap_or(auto);
    let from = if typed.is_some() || state.op_ui.spindle_rpm != state.op_ui.feeds_at { "typed for this operation".to_owned() } else { auto_source(state, t) };
    let from = if turning { format!("G97 · {from}") } else { from };
    let (text, short) = if as_vc {
        (format!("S {rpm_now:.0} rpm · {from}"), format!("S {rpm_now:.0}"))
    } else {
        let vc = vc_of(rpm_now);
        (format!("Vc {vc:.0} {vc_unit} · {from}"), format!("Vc {vc:.0}"))
    };
    grammar::result_as(ui, &text, &short);
    // The machine's limit is a fact of the job: in view, not only in a hover.
    if let Some(op) = live {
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

fn synchronised(state: &State, tool: Option<&Tool>) -> bool {
    camcraft_app::posting::feed_depends_on_spindle(&state.op_ui.params, tool.map(|t| t.kind))
}

/// The feed generated by the cycle, also for older diverging feed fields.
pub(super) fn cycle_feed(state: &State, tool: Option<&Tool>) -> Option<f64> {
    if synchronised(state, tool) {
        let t = tool?;
        let f = t.pitch * auto_rpm(state, t);
        (f.is_finite() && f > 0.0).then_some(f)
    } else {
        camcraft_app::cutting_hole::hole_feed(&state.op_ui.params)
    }
}

fn feed(ui: &mut Ui, state: &mut State, t: &Tool, u: Unit) {
    if synchronised(state, Some(t)) {
        let value = cycle_feed(state, Some(t)).map_or_else(|| "Needs positive pitch and speed on the tool".to_owned(), |f| format!("{} {}", units::feed(f, u), u.feed_suffix()));
        grammar::value(ui, FEED, &value);
        grammar::result(ui, &format!("Pitch {} {}/rev", units::len(t.pitch, u, 3), u.suffix()));
        return;
    }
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

/// The Cutting data group (`feeds_page::cutting_group` on the other pages): the
/// page's group header (G1), open by default, says if a suggestion stands.
fn cutting_data(ui: &mut Ui, state: &mut State, name: &str, pal: &super::super::theme::Tokens) {
    let Some(op) = model::find_by_name(&state.world, name).and_then(|e| model::operation_of(&state.world, &e)) else { return };
    // The page's own tool and values, also before Apply.
    let op = state.drafted_operation(name, op);
    let id = egui::Id::unique("drill-cutting-data-open");
    // An Issues button that asks for a row in here opens the group.
    let wanted = super::super::layout::field_find::pending(ui.ctx()).is_some_and(|l| [camcraft_app::chip_pair::TOOL_MATERIAL_FIELD, camcraft_app::chip_pair::FLUTES_FIELD].contains(&l));
    let open = wanted || ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
    let summary = match super::super::suggestion_own::for_page(&state.world, &op) {
        Ok(s) => folded_words(state, &op, &s),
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

/// The folded group: where the numbers come from when the suggestion is in
/// them, else what it would be.
fn folded_words(state: &State, op: &camcraft_app::schema::Operation, s: &cutting::Suggestion) -> String {
    use camcraft_app::cutting_law::{At, Source, Sources};
    let sources = At::of(&state.world, op).map(|at| Sources::of(op, &at)).filter(|s| s.has_suggestion());
    sources.map_or_else(|| format!("suggests {}", super::super::suggestion_own::speed_feed_words(s, state.units())), |s| s.phrase(Source::words))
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
    super::super::cutting_record::row(ui, state, op, &tool, in_force);
    // The way out of values far over the table stands right under them.
    suggestion(ui, state, name, op, &tool);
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
}

/// The suggestion as the group's status line (G5), its button (G6) and the
/// quiet "Save in the tool" (`suggestion_own`).
fn suggestion(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation, tool: &Tool) {
    super::super::suggestion_own::row(ui, state, name, op, tool, "drill-suggestion");
}
