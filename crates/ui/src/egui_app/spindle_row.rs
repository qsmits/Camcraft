//! The spindle speed of an operation (#225, #5172) as rpm, or as the cutting
//! (surface) speed through the tool's diameter - m/min in a millimetre
//! document, SFM in an inch one. Owner's rule, 22 Dec: a speed that is typed on
//! the operation page is this operation's own and never writes the tool, which
//! other operations use too; the tool's speeds are edited in the tool library.
//! The row here is the one of the pages without the card grammar. Provenance:
//! the handbook relation Vc = pi D n (machine-tool handbooks;
//! `camcraft_tools::cutting` uses the same).

use egui::Ui;

use camcraft_app::posting;
use camcraft_app::schema::Operation;
use camcraft_app::tool_cutting;
use camcraft_app::tools::Tool;
use camcraft_app::units::{self, Unit};

use super::layout::{button, list_row_wrapped, prop_row, prop_row_hint};
use crate::state::State;

/// The cutting speed of `rpm` on a cutter of diameter `d_mm`: m/min in a
/// millimetre document, SFM (surface feet per minute) in an inch one.
pub(super) fn surface_speed(rpm: f64, d_mm: f64, u: Unit) -> f64 {
    let m_per_min = camcraft_app::tool_cutting_inverse::surface_speed(d_mm, rpm);
    units::cutting_speed_to_display(m_per_min, u)
}

/// The rpm that gives cutting speed `vc` ([`surface_speed`]'s unit) on a
/// cutter of diameter `d_mm`; `None` for a diameter or speed that names no
/// spindle speed (zero, negative, non-finite).
pub(super) fn rpm_for(vc: f64, d_mm: f64, u: Unit) -> Option<f64> {
    if !(vc.is_finite() && vc > 0.0 && d_mm.is_finite() && d_mm > 0.0) {
        return None;
    }
    let m_per_min = units::cutting_speed_from_display(vc, u);
    let rpm = tool_cutting::rpm_for(m_per_min, d_mm);
    rpm.is_finite().then_some(rpm)
}

/// Why a committed value `v` set no speed, for the status line, or
/// `None` when it did (or was simply the tool's speed already). In
/// surface mode a zero / non-finite diameter is the cause, not the speed.
pub(super) fn refusal(rpm: Option<f64>, as_vc: bool, d_mm: f64) -> Option<&'static str> {
    if as_vc && !(d_mm.is_finite() && d_mm > 0.0) {
        return Some("spindle speed not changed: tool diameter must be above zero to show or set surface speed");
    }
    match rpm {
        Some(r) if r.is_finite() && r > 0.0 => None,
        _ => Some("spindle speed not changed: it must be above zero"),
    }
}

/// `rpm` held to the machine's stated `spindle_max`, with the note to show
/// when it was held (the same hold `cutting::compute` applies to a
/// suggestion; the machine check refuses an over-limit speed regardless).
pub(super) fn hold_to_machine(rpm: f64, spindle_max: Option<f64>) -> (f64, Option<String>) {
    match spindle_max {
        Some(hi) if hi.is_finite() && hi > 0.0 && rpm > hi => {
            (hi.floor(), Some(format!("spindle speed {rpm:.0} rpm held to the machine's maximum {hi:.0}")))
        }
        _ => (rpm, None),
    }
}

/// Format an optional per-operation spindle speed for the edit box:
/// blank when `None`, else rounded in the active unit (`rpm` or surface).
pub(super) fn op_shown_text(spindle_rpm: Option<f64>, as_vc: bool, d_mm: f64, u: Unit) -> String {
    match spindle_rpm {
        None => String::new(),
        Some(rpm) => {
            if as_vc {
                format!("{:.1}", surface_speed(rpm, d_mm, u))
            } else {
                format!("{rpm:.0}")
            }
        }
    }
}

/// A lathe turns the workpiece, so a fixed-RPM surface speed is at its
/// swing diameter, not the size of the insert. Unknown diameter is zero.
pub(super) fn speed_diameter(state: &State, setup: Option<&str>, tool: &Tool) -> f64 {
    if state.op_ui.params.kind().info().family() == camcraft_app::operation::Family::Turn {
        state.frame_cache.turning_diameter.read(&state.world, setup).unwrap_or_default()
    } else {
        tool.diameter
    }
}

/// Draw the constant-surface-speed mode as it goes to the lathe post
/// (G96, with the lower of the tool, chuck and machine ceilings).
/// Only an explicit switch chooses a fixed spindle speed at the work's
/// swing diameter; an editable conversion must never turn G96 off.
pub(super) fn css_row(ui: &mut Ui, state: &mut State, setup: Option<&str>, tool: &Tool, u: Unit) -> bool {
    if state.op_ui.spindle_rpm.is_some() {
        return false;
    }
    let Some(css) = camcraft_app::setup_workholding::css_of(
        &state.world, setup, camcraft_app::cutting_turn::css_of(&state.op_ui.params, tool)
    ) else {
        return false;
    };
    let machine_max = camcraft_app::machine::of_setup(&state.world, setup).1.and_then(|m| m.spindle_max);
    let cap = [css.max_rpm, machine_max].into_iter().flatten()
        .filter(|r| r.is_finite() && *r > 0.0).reduce(f64::min);
    let speed = units::cutting_speed_to_display(css.vc, u).round();
    let unit = if u == Unit::Inches { "SFM" } else { "m/min" };
    let clamp = cap.map_or_else(|| "no rpm limit - Post will refuse".to_owned(), |r| format!("max {:.0} rpm", r.round()));
    prop_row(ui, "Spindle speed", |ui| list_row_wrapped(ui, format!("G96 S{speed:.0} {unit} · {clamp}")));
    prop_row(ui, "", |ui| {
        if button(ui, "Use fixed rpm").on_hover_text("Switch to G97 at the workpiece's swing diameter, held to the spindle limits").clicked() {
            let diameter = camcraft_app::cutting_turn::working_diameter(&state.world, setup).unwrap_or_default();
            if let Some(rpm) = rpm_for(css.vc, diameter, Unit::Millimeters) {
                let (rpm, _) = hold_to_machine(rpm.round(), cap);
                if rpm > 0.0 {
                    state.op_ui.spindle_rpm = Some(rpm);
                    state.spindle_as_vc = false;
                    return;
                }
            }
            *state.status = "Fixed spindle speed not changed: a positive work diameter and speed are needed".to_owned();
        }
    });
    true
}

/// Per-operation spindle speed override row (#5172), an edit of the page's
/// draft: `op` is the drafted operation. Blank by default
/// (posts the tool's speed), accepts rpm or surface speed (the button beside
/// the field changes which), and clears back to blank.
pub(super) fn op_row(ui: &mut Ui, state: &mut State, op_name: &str, op: &Operation, tool: &Tool) {
    if !posting::spins_spindle(tool.kind) {
        return;
    }
    let u = state.units();
    if css_row(ui, state, op.setup.as_deref(), tool, u) {
        return;
    }
    let diameter = speed_diameter(state, op.setup.as_deref(), tool);
    let as_vc = state.spindle_as_vc;
    // The suggestion's speed is automatic: the field stays blank for it.
    let given = op.spindle_rpm.filter(|_| op.origins.speed_given());
    let typed = camcraft_app::cutting_law::typed_rpm(op);
    let shown = op_shown_text(typed, as_vc, diameter, u);
    // The speed that posts without an override: the tool's row for the
    // material in force (#8151), not the tool's general number.
    let auto = given.unwrap_or_else(|| camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), tool));
    let tool_shown = if as_vc {
        format!("{:.1} {}", surface_speed(auto, diameter, u), match u { Unit::Millimeters => "m/min", Unit::Inches => "SFM" })
    } else {
        format!("{auto:.0} rpm")
    };
    let hint_text = format!("tool ({tool_shown})");
    let material = camcraft_app::stock_material::in_force(&state.world, op.setup.as_deref());
    let source = {
        // The automatic speed, also while another one is typed.
        let auto_op = camcraft_app::schema::Operation { spindle_rpm: given, ..op.clone() };
        camcraft_app::cutting_law::speed_from(&auto_op, tool, material)
    };
    let suffix = match (as_vc, u) {
        (false, _) => "rpm",
        (true, Unit::Millimeters) => "m/min",
        (true, Unit::Inches) => "SFM",
    };
    let spindle_max = camcraft_app::machine::of_setup(&state.world, op.setup.as_deref())
        .1
        .and_then(|m| m.spindle_max);
    let help = match spindle_max {
        Some(hi) => format!(
            "optional spindle speed for '{op_name}' only (blank uses tool '{}' at {tool_shown} from {source}); the machine's maximum is {hi:.0} rpm",
            op.tool
        ),
        None => format!(
            "optional spindle speed for '{op_name}' only (blank uses tool '{}' at {tool_shown} from {source})",
            op.tool
        ),
    };
    let id = ui.scope_id().with(("op_spindle_rpm", op_name, as_vc));
    let mut draft = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| shown.clone());
    let mut clear_clicked = false;
    let mut committed: Option<String> = None;
    prop_row_hint(ui, "Spindle speed", &help, |ui| {
        if typed.is_some()
            && ui.small_button("Clear").on_hover_text("clear this operation's override and use the tool's speed").clicked()
        {
            clear_clicked = true;
        }
        if ui.small_button(suffix).on_hover_text("show the speed as rpm or as surface (cutting) speed").clicked() {
            state.spindle_as_vc = !as_vc;
        }
        // #5962 slice 2: the kit's own text field, drawn last in the row so
        // it fills the room left in the control column.
        let size = egui::vec2(super::layout::field_width(ui, 84.0), solidcraft_ui_kit::row_height());
        let resp = ui
            .push_id(id, |ui| ui.allocate_ui(size, |ui| solidcraft_ui_kit::text_field_reserving(ui, &mut draft, &hint_text, 0.0).1).inner)
            .inner;
        let resp = super::layout::name_by_row(ui, resp);
        if resp.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, draft.clone()));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
            let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if resp.lost_focus() && !escaped && draft.trim() != shown {
                committed = Some(draft);
            }
        }
    });
    if clear_clicked {
        ui.data_mut(|d| d.remove::<String>(id));
        state.op_ui.spindle_rpm = None;
        return;
    }
    if let Some(raw) = committed {
        let trimmed = raw.trim();
        let parsed = solidcraft_ui_kit::parse_number(trimmed);
        let rpm = match parsed {
            Some(v) if as_vc => rpm_for(v, diameter, u),
            Some(v) => Some(v),
            None => None,
        };
        if let Some(why) = refusal(rpm, as_vc, diameter) {
            *state.status = if parsed.is_none() {
                "Spindle speed not changed: enter a positive number or use Clear for automatic speed".to_owned()
            } else if as_vc && diameter <= 0.0 && op.params.kind().info().family() == camcraft_app::operation::Family::Turn {
                "Spindle speed not changed: a positive work diameter is needed".to_owned()
            } else {
                String::from(why)
            };
        } else if let Some(r) = rpm {
            let (r, held) = hold_to_machine(r, spindle_max);
            let same = typed.is_some_and(|cur| (r - cur).abs() < 1e-6);
            if !same {
                state.op_ui.spindle_rpm = Some(r);
            }
            if let Some(note) = held {
                *state.status = note;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_speed_and_rpm_invert_in_both_units() {
        // 10 mm cutter at 3183.1 rpm is 100 m/min (pi * 10 * 3183.1 / 1000).
        let vc = surface_speed(3183.0988618379, 10.0, Unit::Millimeters);
        assert!((vc - 100.0).abs() < 1e-6, "{vc}");
        // 1/2" (12.7 mm) at 1000 rpm: pi * 0.5 * 1000 / 12 = 130.9 SFM.
        let sfm = surface_speed(1000.0, 12.7, Unit::Inches);
        assert!((sfm - 130.899_693_899_6).abs() < 1e-6, "{sfm}");
        for u in [Unit::Millimeters, Unit::Inches] {
            let r = rpm_for(surface_speed(2500.0, 6.0, u), 6.0, u).expect("a speed");
            assert!((r - 2500.0).abs() < 1e-6, "{u:?}: {r}");
        }
        assert!(rpm_for(100.0, 0.0, Unit::Millimeters).is_none(), "no diameter, no rpm");
        assert!(rpm_for(-1.0, 6.0, Unit::Millimeters).is_none(), "a negative speed is none");
    }

    #[test]
    fn a_zero_diameter_is_named_as_the_cause_in_surface_mode() {
        let why = refusal(rpm_for(100.0, 0.0, Unit::Millimeters), true, 0.0).expect("refused");
        assert!(why.contains("tool diameter"), "{why}");
        let why = refusal(Some(0.0), false, 0.0).expect("refused");
        assert!(why.contains("must be above zero") && !why.contains("diameter"), "{why}");
        assert!(refusal(Some(3000.0), true, 6.0).is_none());
    }

    #[test]
    fn a_speed_over_the_machine_maximum_is_held_to_it() {
        let (r, note) = hold_to_machine(12_000.0, Some(10_000.0));
        assert_eq!(r, 10_000.0);
        assert!(note.is_some_and(|n| n.contains("10000")));
        assert_eq!(hold_to_machine(8_000.0, Some(10_000.0)), (8_000.0, None));
        assert_eq!(hold_to_machine(12_000.0, None), (12_000.0, None));
    }
}
