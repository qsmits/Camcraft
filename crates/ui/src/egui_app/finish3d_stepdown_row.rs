//! The 3D Finish Waterline's "Stepdown" row (#1531): a ball spaces its
//! levels by the scallop law (Auto); a flat end mill or bull-nose cuts at
//! the stepdown stated here. It edits the page draft; Apply sends the
//! undoable `EditOperationParams`. Provenance: our own page code; no
//! vendor material consulted.

use super::fields::*;

/// What the row does: its hover text.
const STEPDOWN_HINT: &str = "Auto: a ball-nose spaces its levels by the scallop law from the cusp height. A flat end mill or bull-nose needs a stated stepdown: every level from Top to Bottom is cut as whole loops around the part, so shallow ground between levels keeps step marks. Stated with a ball-nose, the operation is refused";

/// The seed a stated stepdown starts from, mm.
const SEED_MM: f64 = 0.5;

/// Shown for the Waterline pattern only: the only one that reads it.
pub(super) fn stepdown_row(ui: &mut Ui, u: Unit, pattern: camcraft_app::finishing3d::FinishPattern, stepdown: &mut Option<f64>, tool: Option<&camcraft_app::tools::Tool>) {
    if pattern != camcraft_app::finishing3d::FinishPattern::Waterline {
        return;
    }
    let own = tool.and_then(camcraft_app::operation::tool_seed::finish_stepdown);
    auto_opt(ui, "Stepdown", "Auto", stepdown, "scallop law (ball-nose)", own.unwrap_or(SEED_MM), |ui, s| num(ui, u, s));
    hint(ui, STEPDOWN_HINT);
    // Where the number comes from, while it still is the tool's.
    if stepdown.is_some() && *stepdown == own {
        super::layout::grammar::result_as(ui, "from the tool: 5 % of its diameter", "from the tool");
    }
}
