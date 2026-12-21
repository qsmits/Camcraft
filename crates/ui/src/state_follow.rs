//! What follows the document after the commands of a frame: things that no
//! command knows of, because they come from what the document says now.
//! Each one keeps what it saw last and does nothing while that stands.
//! Provenance: our own document law; no vendor material.

use crate::state::State;

#[path = "state_heights_follow.rs"]
mod heights;
#[path = "state_stock_follow.rs"]
mod stock;

/// What each follower saw at its last look.
#[derive(Default)]
pub(crate) struct Follow {
    /// The work zeros: a fixed height keeps its place in the part.
    zeros: heights::ZeroSeen,
    /// The proposed stocks: each is a block around the parts.
    proposals: stock::ProposalsSeen,
}

impl State {
    pub(crate) fn follow_the_document(&mut self) {
        self.follow_with_proposed_stock();
        self.note_moved_zero();
        self.say_applied_edits();
        self.start_waiting_mode();
    }
}
