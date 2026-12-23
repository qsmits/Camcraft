//! Present the findings that held the post, without re-running its gate.
//! Provenance: our own post engine findings and verify warnings (#5490, #5859).

use camcraft_app::{model, operation, posting::Refusal, verify::Warning};
use flecs_ecs::prelude::World;

use crate::egui_app::issues_card::causes::{self, Named};

#[derive(Clone, Debug)]
pub(super) struct Summary {
    pub(super) cause: Option<String>,
    /// The ways out of [`Self::cause`], the ones that the Issues row has.
    pub(super) ways_out: Option<String>,
    pub(super) findings: Vec<String>,
}

/// The summary of the findings that held the post (#5859): the findings are
/// data, and no text of the reason is read. `None` keeps the whole reason on
/// show: no finding names a move, or the reason already gives its warnings
/// in groups.
pub(super) fn from_refusal(world: &World, refusal: &Refusal) -> Option<Summary> {
    if refusal.lists_groups() {
        return None;
    }
    let mut rows = Vec::<Row<'_>>::new();
    let mut cause = None;
    let mut ways_out = None;
    let mut has_moves = false;
    for finding in &refusal.findings {
        let line = finding.text.as_str();
        let Some((operation, warning)) = operation::finding_of(finding) else {
            rows.push(Row::Raw(line));
            continue;
        };
        let Some((key, at)) = move_key(warning) else {
            rows.push(Row::Raw(line));
            continue;
        };
        has_moves = true;
        if cause.is_none()
            && matches!(
                key,
                Warning::ShankHit { .. }
                    | Warning::HolderHit { .. }
                    | Warning::SweepHit { .. }
                    | Warning::ShankEnclosure { .. }
            )
            && let Some(flute) = finding.flute
            && let Warning::FluteShort { at: first_short, .. } = flute
            && at >= first_short
            && let Some((_, entity)) = operations.iter().find(|(name, _)| name == finding.operation)
        {
            // The words of the Issues row: the contact is the cause, the
            // flutes are a fact beside it.
            let groups = causes::group(&[finding.warning, flute], &Named::of(world, entity), camcraft_app::units::of(world));
            if let Some((group, sentence)) = causes::lead(&groups) {
                cause = Some(format!("{}: {sentence}.", finding.operation));
                let mut out = group.remedy.chars();
                ways_out = out.next().map(|first| format!("{}{}.", first.to_uppercase(), out.as_str()));
            }
        }
        if let Some(moves) = rows.iter_mut().find_map(|row| match row {
            Row::Moves {
                operation: other_operation,
                key: other,
                moves,
                ..
            } if *other_operation == operation && *other == key => Some(moves),
            _ => None,
        }) {
            moves.push(at);
        } else {
            rows.push(Row::Moves {
                operation,
                key,
                first_line: line,
                moves: vec![at],
            });
        }
    }
    // Main: the refusal's hint follows the last finding.
    let mut findings: Vec<String> = rows.into_iter().map(Row::label).collect();
    if let Some(last) = findings.last_mut() {
        last.push_str(&refusal.hint);
    }
    has_moves.then(|| Summary { cause, ways_out, findings })
}

enum Row<'a> {
    Raw(&'a str),
    Moves {
        operation: &'a str,
        key: Warning,
        first_line: &'a str,
        moves: Vec<usize>,
    },
}

// Compare the complete typed diagnostic with only the move index removed.
// A crossing names a pair, and unjudged rest does not locate a move.
// #6716: a ShankHit's spot and shortfall also leave the key - they name
// where the first strike landed, measurements of the finding, not its
// identity; moves of one cause group together though each names its own
// spot (the rotary law convicts nearly every move of a flute-reach graze).
fn move_key(mut warning: Warning) -> Option<(Warning, usize)> {
    let at = match &mut warning {
        Warning::Gouge { at }
        | Warning::StockChamferGouge { at }
        | Warning::StockDeburrGouge { at }
        | Warning::ShankEnclosure { at, .. }
        | Warning::HolderHit { at, .. }
        | Warning::SweepHit { at, .. }
        | Warning::RapidInStock { at }
        | Warning::RapidNotJudged { at }
        | Warning::SectionUnjudged { at, .. }
        | Warning::RapidInPart { at }
        | Warning::FirstTraverseLow { at, .. }
        | Warning::FirstTraverseUnderTable { at, .. }
        | Warning::FixtureHit { at, .. }
        | Warning::NonFinite { at }
        | Warning::Envelope { at, .. }
        | Warning::AvoidHit { at, .. }
        | Warning::UndercutLift { at } => std::mem::take(at),
        Warning::ShankHit { at, point, short_mm, .. } => {
            *point = None;
            *short_mm = 0.0;
            std::mem::take(at)
        }
        _ => return None,
    };
    Some((warning, at))
}

impl Row<'_> {
    fn label(self) -> String {
        let (operation, key, first_line, mut moves) = match self {
            Self::Raw(line) => return line.to_owned(),
            Self::Moves {
                operation,
                key,
                first_line,
                moves,
            } => (operation, key, first_line, moves),
        };
        if moves.len() == 1 {
            return first_line.to_owned();
        }
        let findings = moves.len();
        moves.sort_unstable();
        moves.dedup();
        let count = moves.len();
        let ranges = move_ranges(&moves);
        let plural = if count == 1 { "move" } else { "moves" };
        let count = if findings == count {
            format!("{count} {plural}")
        } else {
            format!("{count} {plural}, {findings} findings")
        };
        let location = format!("{plural} {ranges}");
        if let Warning::ShankHit { part, .. } = key {
            let material = if part {
                "the part or an island"
            } else {
                "uncut stock"
            };
            format!("{operation}: shank/holder collides with {material} on {location} ({count})")
        } else {
            format!("{first_line} — {location} ({count})")
        }
    }
}

fn move_ranges(moves: &[usize]) -> String {
    let mut ranges = Vec::new();
    for run in moves.chunk_by(|a, b| a.checked_add(1) == Some(*b)) {
        let start = run[0];
        let end = run[run.len() - 1];
        ranges.push(if start == end {
            start.to_string()
        } else {
            format!("{start}-{end}")
        });
    }
    ranges.join(", ")
}

#[cfg(test)]
mod tests;
