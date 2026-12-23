//! What the row of a setup shows beside its name (flow v2 4.1): the icon of
//! its machine kind, and while it is folded the worst state of its operations,
//! so that a refused operation never hides in a folded setup.
//! Provenance: our own tree design; the glyphs are CamCraft's own tool and
//! operation glyphs.

use camcraft_app::machine::Kind;
use camcraft_app::world::Entity;
use camcraft_app::{model, program_entry};

use super::super::icons::Icon;
use super::super::tree_state::{RowState, row_state};
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// The glyph of a machine kind: the tool that the machine is known by.
pub(crate) fn kind_icon(kind: Kind) -> Icon {
    match kind {
        Kind::Mill => Icon::ToolEndMill,
        Kind::Lathe | Kind::MillTurn => Icon::ToolTurningInsert,
        Kind::Plasma => Icon::ToolTorch,
        Kind::Waterjet => Icon::ToolWaterjet,
        Kind::Laser => Icon::ToolLaser,
        Kind::WireEdm => Icon::WireContour,
        Kind::SinkerEdm => Icon::ToolElectrode,
    }
}

/// How much a state asks of the user; a suppressed operation asks nothing.
fn weight(word: Word) -> u8 {
    match word {
        Word::Suppressed => 0,
        Word::UpToDate => 1,
        Word::Never => 2,
        Word::Review | Word::CheckAgain => 3,
        Word::Incomplete => 4,
        Word::Waiting => 5,
        Word::Stale => 6,
        Word::PostRefused => 7,
        Word::Failed => 8,
        Word::Blocked => 9,
    }
}

/// Compare the visible marks first, then the words. A current path can
/// still carry a warning or be held by the simulation.
pub(super) fn folded(state: &State, ops: &[(String, Entity)], held: Option<&str>) -> Option<RowState> {
    let mut best = 0;
    let mut found = None;
    for (name, e) in ops.iter().filter(|(_, e)| !program_entry::is_entry(&state.world, e)) {
        let op = OperationState::read(state, e);
        if op.word == Word::Suppressed {
            continue;
        }
        let warn = op.warnings > 0 || held == Some(name.as_str()) || !model::operation_meta_of(&state.world, e).needs_review.is_empty();
        let rank = if warn { weight(op.word).max(weight(Word::Review)) } else { weight(op.word) };
        if rank > best {
            best = rank;
            let label = model::operation_label(&state.world, name, e);
            let mut mark = row_state(op.word, &label);
            if warn && mark.tone == super::Tone::Quiet {
                mark = super::children::warning("Review", &label);
            }
            found = Some(mark);
        }
    }
    found
}

/// The name of the first operation of the setup that is refused: the Issues
/// row that "Show in Issues" of a folded setup opens.
pub(crate) fn refused_op(state: &State, setup: &str) -> Option<String> {
    let ops = super::setup_ops(state, Some(setup).filter(|n| !n.is_empty()));
    let refused = |e: &Entity| matches!(OperationState::read(state, e).word, Word::Blocked | Word::Failed | Word::PostRefused);
    ops.ops.iter().find(|(_, e)| !program_entry::is_entry(&state.world, e) && refused(e)).map(|(n, _)| n.clone())
}
