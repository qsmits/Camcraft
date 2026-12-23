//! The Issues rows of the open Wire Contour and Sinker Burn pages (#6300, UI
//! audit #6292 group B): the compensation refusal of a wire draft, the
//! measured-wear refusal of a sinker draft, and a condition id that the
//! mounted machine does not state. The pages show a state word and "see
//! Issues"; the reason is here. Derived at read time from the open draft,
//! so nothing grows and the rows go with the page.
//! Provenance: our own code over our own refusal texts; no HSMWorks material.

use super::rows::{Fix, IssueRow, Level};
use crate::state::{State, UiTarget};
use camcraft_app::operation::{OpParams, SinkerBurnOp};

fn failed(op: &str, cause: String) -> IssueRow {
    IssueRow { level: Level::Failed, cause, fix: Fix::Open(op.to_owned()), op: Some(op.to_owned()), say: Default::default() }
}

/// The rows of the open EDM operation page, and a plate thickness that the
/// wire Setup home refused.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let mut out = page_rows(state);
    out.extend(thin_plate(state));
    out
}

/// Flow slice 51a fix (Q3): a plate thinner than the part, typed on the
/// Stock group, stands here until a thickness that fits is typed; the fix
/// opens the Stock group at the Thickness field.
fn thin_plate(state: &State) -> Option<IssueRow> {
    let [typed, least] = state.stock_ui.thin?;
    let setup = camcraft_app::setup::active(&state.world).unwrap_or_default();
    let u = state.units();
    let len = |v: f64| format!("{} {}", crate::egui_app::stock_info::shown_len(v, u), u.suffix());
    let who = if setup.is_empty() { "The stock".to_owned() } else { format!("{setup}: the stock") };
    let cause = format!("{who} is not taken: a plate {} thick is thinner than the part; it must be at least {}.", len(typed), len(least));
    let key = crate::egui_app::stock_page::THICKNESS;
    Some(IssueRow { level: Level::Failed, cause, fix: Fix::SetupField(setup, key), op: None, say: Default::default() })
}

fn page_rows(state: &State) -> Vec<IssueRow> {
    let UiTarget::Operation(n) = state.pane_target() else {
        return Vec::new();
    };
    if n != state.op_ui.name {
        return Vec::new();
    }
    match &state.op_ui.params {
        OpParams::WireContour(w) => camcraft_app::operation::wire_comp::refusal(w).map(|why| failed(&n, format!("{n}: {why}"))).into_iter().collect(),
        OpParams::SinkerBurn(p) => sinker_rows(state, &n, p),
        OpParams::SinkerSideBurn(s) => sinker_rows(state, &n, &s.burn),
        _ => Vec::new(),
    }
}

fn sinker_rows(state: &State, n: &str, p: &SinkerBurnOp) -> Vec<IssueRow> {
    let mut out = Vec::new();
    if let Some(why) = p.wear_refusal() {
        out.push(failed(n, format!("{n}: {why}")));
    }
    let setup = camcraft_app::model::find_by_name(&state.world, n)
        .and_then(|e| camcraft_app::model::operation_of(&state.world, &e))
        .and_then(|o| o.setup);
    let m = camcraft_app::machine::of_setup(&state.world, setup.as_deref()).1;
    let stated = m.as_ref().and_then(|m| m.edm.as_ref()).is_some_and(|e| e.conditions.iter().any(|c| c.id == p.condition));
    if !stated {
        out.push(failed(n, format!("{n}: the mounted machine states no condition with id \"{}\"; the burn is refused until it does.", p.condition)));
    }
    out
}
