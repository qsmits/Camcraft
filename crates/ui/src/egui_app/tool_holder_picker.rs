//! The tool editor's holder library picker (#793, #792): choose a
//! built-in holder (BT30 / BT40 / CAT40 or Tormach TTS, ER chuck or
//! Weldon, or a standalone ER chuck), set its gauge length and projection. The
//! editor's one Apply lands it (#8275), as `SetToolBody::library`. #2018: one Weldon row for each taper, its
//! bore the library's standard bore for the tool's shank. #2016: the tool keeps a reference to the
//! entry; the Profile table above shows its outline, and an edited
//! point makes it a drawn profile of its own. Provenance: our own
//! pane over `app::holder_library`; no vendor material consulted. #3895:
//! the tool library window's assembly group draws the same fields; #3930:
//! the tool shape window no longer does.

use egui::{Color32, Ui};

use camcraft_app::holder_library::{self, Clamp, HolderEntry, PickerRow};
use camcraft_app::units::{self, Unit};

use crate::state::State;

fn note_ink() -> Color32 {
    crate::egui_app::theme::current().tool_note
}

/// #3895: the picker - the pick, the
/// gauge length, the projection and what the pick is. The tool library
/// window's assembly group adds its own rows. #3930:
/// that group is the one place that draws the picker. #4336 (U10): the
/// rows read as the #3663 mock-up - Holder, Stick-out (the projection),
/// then the holder's own gauge length; the group shows the total and the
/// clamping-range check (`assembly_group`).
pub(super) fn holder_fields(ui: &mut Ui, state: &mut State, u: Unit) {
    let picked = state.tool_profile_ui.library.clone();
    let mut choose = None;
    super::layout::prop_row(ui, HOLDER, |ui| {
        let rows = holder_library::picker_rows();
        let items: Vec<super::layout::SearchItem> = rows
            .iter()
            .map(|r| {
                let n = r.name();
                let mut it = super::layout::SearchItem::new(n.clone(), picked.as_deref() == Some(n.as_str()));
                it.hover = Some(describe_row(r, u));
                it
            })
            .collect();
        let shown = picked.as_deref().unwrap_or("choose a holder");
        let (resp, chosen) = super::layout::searchable_combo(ui, "tool_library_holder", shown, 170.0, &items);
        // #7414: the Holder row's Edit door (a field request, #7202) gives
        // the pick the focus, so the request ends on a held focus.
        super::layout::field_ring::claim_focus(ui, resp.id);
        if let Some(i) = chosen {
            choose = rows.get(i).map(|r| r.name());
        }
        let picker = egui::InnerResponse::new((), resp);
        super::layout::name_by_row(ui, picker.response);
    });
    if let Some(n) = choose {
        state.pick_library_holder(&n);
    }
    let outside = state.tool_ui.flute_len + state.tool_ui.shank_len;
    let Some(n) = state.tool_profile_ui.library.clone() else {
        // #8277: always shown. Without a library holder it is where the
        // plain holder, the drawn body or the component stack stands: the
        // value that the drawing has.
        let at = super::tool_library_dialog::model::of(state).dims.stick_out;
        super::layout::prop_row_hint(ui, STICK_OUT, STICK_OUT_HINT, |ui| {
            super::layout::readout(ui, format!("{} {}", units::len(at, u, 3), u.suffix()))
        });
        lengths_note(ui, None);
        return;
    };
    super::layout::prop_row_hint(ui, STICK_OUT, STICK_OUT_HINT, |ui| {
        super::fields::num_row(ui, u, &mut state.tool_profile_ui.projection)
    });
    let l = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    let stick = state.tool_profile_ui.projection;
    let shank = stick - state.tool_ui.flute_len;
    let differs = ((stick - outside).abs() > 1e-6 && shank >= 0.0).then(|| {
        format!("Flutes and shank are {} together, the stick-out is {}: the shank outside the holder is then {}.", l(outside), l(stick), l(shank))
    });
    lengths_note(ui, differs);
    super::layout::prop_row_hint(
        ui,
        HOLDER_GAUGE,
        "the holder's own length: from the gauge line (the spindle face) to its nose face",
        |ui| super::fields::num_row(ui, u, &mut state.tool_profile_ui.gauge),
    );
    // What the pick is: the entry as the tool's shank resolves it (a
    // Weldon row takes its bore from the shank, #2018), else the row.
    let shank = state.tool_ui.shank_d;
    let what = holder_library::resolve(&n, shank).map(|e| describe(&e, u)).ok().or_else(|| {
        holder_library::picker_rows().into_iter().find(|r| r.name() == n).map(|r| describe_row(&r, u))
    });
    if let Some(w) = what {
        ui.colored_label(note_ink(), w);
    }
}

/// #4336: the row labels of the picker.
pub(crate) const HOLDER: &str = "Holder";
pub(crate) const STICK_OUT: &str = "Stick-out (tip to holder)";
/// #8277: what to measure, and one example with every length.
pub(crate) const STICK_OUT_HINT: &str = "Measure from the tip to the face of the holder. Do not include the part in the collet.";
pub(crate) const EXAMPLE: &str = "Example: a tool of 80 mm overall with 20 mm flutes, clamped 30 mm deep: flute length 20, shank outside the holder 30, stick-out 50.";
pub(crate) const HOLDER_GAUGE: &str = "Holder gauge length";

/// The lines under the stick-out: what to measure, and a word when the three
/// lengths do not agree (#8277).
fn lengths_note(ui: &mut Ui, differs: Option<String>) {
    super::layout::note(ui, STICK_OUT_HINT);
    super::layout::note(ui, EXAMPLE);
    if let Some(line) = differs {
        ui.colored_label(note_ink(), line);
    }
}

/// One line on what a picker row is: an entry as [`describe`] says, or
/// a taper's Weldon or shrink-fit row with the bores it takes the tool's
/// shank into.
fn describe_row(r: &PickerRow, u: Unit) -> String {
    match r {
        PickerRow::Entry(e) => describe(e, u),
        PickerRow::Weldon { taper: t, bores } | PickerRow::Shrink { taper: t, bores } | PickerRow::Hydraulic { taper: t, bores } => {
            let l = |v: f64| units::len(v, u, 2);
            let b: Vec<String> = bores.iter().map(|b| format!("Ø{}", l(*b))).collect();
            let kind = match r {
                PickerRow::Shrink { .. } => "shrink fit",
                PickerRow::Hydraulic { .. } => "hydraulic expansion",
                _ => "Weldon",
            };
            format!(
                "{} {} Ø{} × {} {}; {kind}, bore for the tool's shank: {}",
                t.name,
                t.ring,
                l(t.flange_d),
                l(t.flange_t),
                u.suffix(),
                b.join(", ")
            )
        }
    }
}

/// One line on what the entry is: flange, then nut or body.
fn describe(e: &HolderEntry, u: Unit) -> String {
    let l = |v: f64| units::len(v, u, 2);
    let nose = match e.clamp {
        Clamp::Er(er) => format!(
            "{} nut Ø{} × {}, collets Ø{}-{}",
            er.name,
            l(er.nut_d),
            l(er.nut_len),
            l(er.min_bore),
            l(er.max_bore)
        ),
        Clamp::Weldon { bore, body_d } => format!("Weldon bore Ø{}, body Ø{}", l(bore), l(body_d)),
        Clamp::Shrink { bore, nose_d, body_d } => {
            format!("shrink-fit bore Ø{}, nose Ø{}, body Ø{}", l(bore), l(nose_d), l(body_d))
        }
        Clamp::Hydraulic { bore, nose_d, body_d } => {
            format!("hydraulic expansion bore Ø{}, tool side Ø{}, body Ø{}", l(bore), l(nose_d), l(body_d))
        }
    };
    match e.taper {
        Some(t) => format!("{} {} Ø{} × {} {}; {nose}", t.name, t.ring, l(t.flange_d), l(t.flange_t), u.suffix()),
        None => format!("straight-shank chuck {}; {nose}", u.suffix()),
    }
}
