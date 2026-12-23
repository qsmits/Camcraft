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

/// The operation of `ops` whose state asks the most: the first one of them.
fn worst(state: &State, ops: &[(String, Entity)]) -> Option<(String, Word)> {
    let mut found: Option<(String, Word)> = None;
    for (name, e) in ops.iter().filter(|(_, e)| !program_entry::is_entry(&state.world, e)) {
        let word = OperationState::read(state, e).word;
        if word != Word::Suppressed && found.as_ref().is_none_or(|(_, w)| weight(word) > weight(*w)) {
            found = Some((model::operation_label(&state.world, name, e), word));
        }
    }
    found
}

/// The state of a folded setup row: the word of its worst operation, and its
/// name in the tooltip. `None` without an operation in the program.
pub(super) fn folded(state: &State, ops: &[(String, Entity)]) -> Option<RowState> {
    worst(state, ops).map(|(name, word)| row_state(word, &name))
}

/// The name of the first operation of the setup that is refused: the Issues
/// row that "Show in Issues" of a folded setup opens.
pub(crate) fn refused_op(state: &State, setup: &str) -> Option<String> {
    let ops = super::setup_ops(state, Some(setup).filter(|n| !n.is_empty()));
    let refused = |e: &Entity| matches!(OperationState::read(state, e).word, Word::Blocked | Word::Failed | Word::PostRefused);
    ops.ops.iter().find(|(_, e)| !program_entry::is_entry(&state.world, e) && refused(e)).map(|(n, _)| n.clone())
}
