//! The program stream of a punch held by one tab, its passes cut back
//! and forth (#538 x #539, flow slice 53c-2): ONE section, the wire
//! threaded once. The main cut opens it on the rough condition; each
//! skim's own `PARAM EdmCondition` stands before its first move (its
//! connector down from the edge the pass before ended at); before the
//! tab cut `PARAM WirePass "tab cut"` and the tab cut's condition. A post
//! that reads the mark (`wireTabCut`) stops there with the wire kept in,
//! for the operator to secure the punch, and prints the tab cut as the
//! tab cut, never as one more skim; the engine refuses every other post
//! by name. No stop, no wire cut and no rethreading between passes; the
//! program ends in the kerf at the tab, where the section's end cuts the
//! wire.
//!
//! The passes are the motion plan's own marks (`wire_verify::cutoff_from`
//! reads them); the k-th cutting move of the dumped section is the k-th
//! move of the path, or the post refuses ("regenerate"), so a condition
//! never lands on the wrong move.
//!
//! Provenance: our own design over the stream contract
//! (docs/CNC-INTERMEDIATE.md) and the owner's sketch of 22 Dec (passes
//! back and forth from one tab, the tab cut last); no vendor post read.

use crate::operation::{WireContourOp, WireTabs};
use crate::post::{cnc, Dump};
use crate::wire_edm::PlanSplit;
use serde_json::json;

use super::Section;

/// The stream parameter that marks the tab cut, and its one value.
pub const WIRE_PASS: &str = "WirePass";
pub const TAB_CUT: &str = "tab cut";

/// The one section of a punch cut back and forth from one tab (module
/// head): `plan` holds each skim's moves and the tab cut (one move,
/// last).
pub(super) fn shuttle(
    path: &crate::cl::Toolpath,
    plan: &PlanSplit,
    p: &WireContourOp,
    t: &WireTabs,
    (name, d): (&str, &Dump<'_>),
    section: Section<'_>,
) -> Result<Vec<cnc::Record>, String> {
    let mut records = section(path, d, &p.condition)?;
    // Each cutting move of the section, in order: the path's own moves.
    let cuts: Vec<usize> = records
        .iter()
        .enumerate()
        .filter(|(_, r)| matches!(r, cnc::Record::Move(m) if m.kind != crate::cl::MoveKind::Rapid))
        .map(|(i, _)| i)
        .collect();
    if cuts.len() != path.moves.len() {
        return Err(format!(
            "{name}: the wire path's {} moves and its program's {} do not agree - regenerate it",
            path.moves.len(),
            cuts.len()
        ));
    }
    if plan.skims.len() != p.skims.len() || plan.cutoff.len() != 1 {
        return Err(format!("{name}: the path does not hold the passes the cut states - regenerate it"));
    }
    // Where each insert goes (the record of the pass's first move), and
    // what: each skim's condition; before the tab cut its mark and its
    // condition.
    let at = |m: usize| cuts.get(m).copied().ok_or_else(|| format!("{name}: a pass lies past the path - regenerate it"));
    let mut inserts: Vec<(usize, Vec<cnc::Record>)> = Vec::with_capacity(p.skims.len() + 1);
    for (r, s) in plan.skims.iter().zip(&p.skims) {
        inserts.push((at(r.start)?, vec![cnc::Record::Param { name: "EdmCondition".into(), value: json!(s.condition) }]));
    }
    inserts.push((
        at(plan.cutoff.start)?,
        vec![
            cnc::Record::Param { name: WIRE_PASS.into(), value: json!(TAB_CUT) },
            cnc::Record::Param { name: "EdmCondition".into(), value: json!(t.cutoff_condition) },
        ],
    ));
    if inserts.windows(2).any(|w| w[0].0 >= w[1].0) {
        return Err(format!("{name}: the passes of the punch are out of order - regenerate it"));
    }
    for (i, r) in inserts.into_iter().rev() {
        records.splice(i..i, r);
    }
    Ok(records)
}

#[cfg(test)]
#[path = "posting_wire_shuttle_tests.rs"]
mod tests;
