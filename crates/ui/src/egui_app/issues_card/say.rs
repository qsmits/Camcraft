//! What an Issues row says besides its cause (flow design 2.7).
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::Arc;

use super::causes::Group;
use crate::operation_state::Word;

/// What a row says besides its cause (flow design 2.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Say {
    /// The title: the operation and its first cause, one sentence in shop
    /// words. `None`: the cause is the title.
    pub(crate) title: Option<String>,
    /// The state word of the operation the row is about.
    pub(crate) state: Option<Word>,
    /// After the state word: how many moves, what to do.
    pub(crate) facts: String,
    /// The post is refused while this row stands.
    pub(crate) stops: bool,
    /// The setup that the row is about, when the document has more than one
    /// and the title does not name it (`of_setup`).
    pub(crate) setup: Option<String>,
    /// The row only reports: it stands in the list and does not count.
    pub(crate) quiet: bool,
    /// The findings grouped by cause, listed in the opened row.
    pub(crate) groups: Arc<Vec<Group>>,
}

impl Say {
    /// A row of the post's own refusal.
    pub(crate) fn stops() -> Self {
        Self { stops: true, state: Some(Word::PostRefused), ..Self::default() }
    }

    pub(super) fn state(word: Word, title: String, facts: String) -> Self {
        let stops = matches!(word, Word::Blocked | Word::PostRefused | Word::Failed | Word::Waiting | Word::Stale);
        Self { title: Some(title), state: Some(word), facts, stops, ..Self::default() }
    }
}
