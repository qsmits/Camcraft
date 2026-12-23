//! The passes of a Wire Contour's program stream (#538, #539): each
//! skim's condition announced before its first move, and a tabbed cut's
//! sections in cut order.
//!
//! A tabbed cut posts as sections the control stops between (#539): the
//! main cut, which leaves the tabs and ends at a program stop (the
//! operator secures the slug), then the tab cut-off with its own
//! condition. A die with skims (flow slice 53b) stops a second time
//! after the cut-off - the slug is taken out (provisional owner answer
//! Q5) - and then cuts its skims as full laps in a section of their own
//! (`PARAM WireSkimSection`: it opens on skim 1), each with its own
//! condition before its first move. A tabbed punch with skims is not
//! posted: each skim stretch would return over its finished surface
//! with the wire cutting (refused by name; the command door refuses it
//! first).
//! Provenance: our own design over the stream contract
//! (docs/CNC-INTERMEDIATE.md) and #290's decisions D2, D5 and D10; the
//! cut order is public wire EDM practice (tabs hold the piece that
//! stays until a separate cut-off, skims follow at decreasing offsets).

use crate::operation::{WireContourOp, WireSide, WireSkim, WireTabs};
use crate::post::{cnc, AfterOperation, Dump};
use crate::wire_edm::PlanSplit;
use serde_json::json;

/// One wire section: the moves, the dump and the condition it opens with.
type Section<'s> = &'s dyn Fn(&crate::cl::Toolpath, &Dump<'_>, &str) -> Result<Vec<cnc::Record>, String>;

/// A tabbed cut's sections in cut order (module head), read from the
/// passes `plan` that `wire_verify::cutoff_from` found in `path`.
pub(super) fn tabbed(
    path: &crate::cl::Toolpath,
    plan: &PlanSplit,
    p: &WireContourOp,
    t: &WireTabs,
    (name, d): (&str, &Dump<'_>),
    section: Section<'_>,
) -> Result<Vec<cnc::Record>, String> {
    if !p.skims.is_empty() && p.side != WireSide::Die {
        return Err(format!(
            "{name}: a tabbed {} cannot be skimmed yet - each skim stretch would return over its finished surface with the wire cutting; remove the tabs or the skims",
            p.side.word()
        ));
    }
    let moves = |r: std::ops::Range<usize>| {
        path.moves
            .get(r)
            .map(|m| crate::cl::Toolpath { moves: m.to_vec(), ..crate::cl::Toolpath::default() })
            .ok_or_else(|| format!("{name}: the tab cut-off or a skim lies past the path - regenerate it"))
    };
    let mut records = section(&moves(0..plan.cutoff.start)?, &Dump { after: AfterOperation::ProgramStop, ..d.clone() }, &p.condition)?;
    // Q5: a die with skims stops after the cut-off too - the slug out.
    let after = if p.skims.is_empty() { d.after } else { AfterOperation::ProgramStop };
    let off_name = format!("{} tab cut-off", d.op_name);
    let off = Dump { op_name: &off_name, warnings: Vec::new(), after, ..d.clone() };
    records.extend(section(&moves(plan.cutoff.clone())?, &off, &t.cutoff_condition)?);
    let (Some(first), Some(last), Some(s1)) = (plan.skims.first(), plan.skims.last(), p.skims.first()) else {
        return Ok(records);
    };
    let laps = moves(first.start..last.end)?;
    let skim_name = format!("{} skims, the slug out", d.op_name);
    let mut skims = section(&laps, &Dump { op_name: &skim_name, warnings: Vec::new(), ..d.clone() }, &s1.condition)?;
    // The section opens on skim 1, not on a rough pass: the post numbers
    // it and gives it a skim's flushing and condition (`WireSkimSection`,
    // the count of skims cut before it); a post that cannot refuses it.
    let at = skims
        .iter()
        .position(|r| matches!(r, cnc::Record::Section { begin: true }))
        .ok_or_else(|| format!("{name}: the skims section has no start"))?;
    skims.insert(at, cnc::Record::Param { name: "WireSkimSection".into(), value: json!(0) });
    announce_skims(&mut skims, &laps, p.skims.get(1..).unwrap_or_default(), false, name)?;
    records.extend(skims);
    Ok(records)
}

/// #538: every pass of a closed cut starts and ends at the threading
/// point (#532), so each return to it closes a pass; the skim that
/// follows is announced by its own `PARAM EdmCondition` before its
/// first move - the post selects that condition there, with the wire
/// still threaded. A path that does not return once per pass is
/// refused, never posted with the wrong condition on a pass.
/// #3216: an open run's passes are threaded anew in the air - the
/// travel move between them is the boundary, so each skim is
/// announced after the travel that closes the pass before it.
/// `path` is the section's own moves, `skims` the passes after its
/// first one.
pub(super) fn announce_skims(records: &mut Vec<cnc::Record>, path: &crate::cl::Toolpath, skims: &[WireSkim], open: bool, name: &str) -> Result<(), String> {
    use crate::cl::MoveKind;
    let Some(start) = path.moves.first().map(|m| m.from) else {
        return Err(format!("{name}: the wire path is empty - regenerate it"));
    };
    let at_start = |m: &cnc::MoveRec| (m.x - start.x).abs() < 1e-6 && (m.y - start.y).abs() < 1e-6;
    let mut out = Vec::with_capacity(records.len() + skims.len());
    // Boundaries seen: a closed cut's passes each END back at the
    // threading point (a return per pass, the last skim's included); an
    // open run's rough pass is already open, and each later pass OPENS
    // at a travel move.
    let mut back = 0usize;
    // The skim whose condition waits for its first move, by index.
    let mut pending: Option<usize> = None;
    for r in records.drain(..) {
        match &r {
            // #3216: the travel move carries no wire - it closes the
            // pass before it and opens the skim's own thread-in.
            cnc::Record::Move(m) if open && m.kind == MoveKind::Rapid => {
                back += 1;
                pending = Some(back - 1);
            }
            cnc::Record::Move(m) if m.kind != MoveKind::Rapid => {
                if let Some(i) = pending.take()
                    && let Some(s) = skims.get(i)
                {
                    out.push(cnc::Record::Param { name: "EdmCondition".into(), value: json!(s.condition) });
                }
                if !open && at_start(m) {
                    back += 1;
                    pending = Some(back - 1);
                }
            }
            _ => {}
        }
        out.push(r);
    }
    *records = out;
    // A closed cut returns once per pass (the first's and every skim's);
    // an open run carries one travel per skim, none for the rough.
    let want = skims.len() + usize::from(!open);
    if back != want {
        return Err(format!(
            "{name}: the wire path carries {back} {}, not one per pass ({} passes) - regenerate it",
            if open { "pass boundary travel move(s)" } else { "return(s) to its threading point" },
            skims.len() + 1
        ));
    }
    Ok(())
}

/// One untabbed section, with its skims announced (#538).
pub(super) fn single(mut records: Vec<cnc::Record>, path: &crate::cl::Toolpath, skims: &[WireSkim], open: bool, name: &str) -> Result<Vec<cnc::Record>, String> {
    if !skims.is_empty() {
        announce_skims(&mut records, path, skims, open, name)?;
    }
    Ok(records)
}

/// S11 of the final review: a closed cut threaded outside the stock (a
/// punch's start from the stock's edge) says so before each section it
/// opens (`WireThreadOutside`), so the M00 names the real place.
pub(super) fn outside(world: &flecs_ecs::prelude::World, op: &crate::schema::Operation, p: &WireContourOp, path: &crate::cl::Toolpath, records: Vec<cnc::Record>) -> Vec<cnc::Record> {
    // Second read 3d: outside only when the whole wire with the margin is.
    let out = !p.side.is_open_side() && path.moves.first().is_some_and(|m| crate::operation::wire_verify::threads_outside(world, op, [m.from.x, m.from.y]));
    if !out {
        return records;
    }
    let mut all = Vec::with_capacity(records.len() + 2);
    for r in records {
        if matches!(r, cnc::Record::Section { begin: true }) {
            all.push(cnc::Record::Param { name: "WireThreadOutside".into(), value: serde_json::json!(true) });
        }
        all.push(r);
    }
    all
}
