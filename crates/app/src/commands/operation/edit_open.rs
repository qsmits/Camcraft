//! #9636: the marks of the feeds that nobody gave (`open_feeds`) in the commands that make
//! or edit an operation.
//!
//! Provenance: our own command rule.

use flecs_ecs::prelude::World;

use super::EditOperationParams;
use crate::commands::{Command, CommandError};
use crate::model;
use crate::open_feeds::{self, OpenFeeds, pair, put};
use crate::operation::OpParams;

/// The marks before and after an edit; `None`: they stay.
pub(super) type OpenEdit = Option<(OpenFeeds, OpenFeeds)>;

impl EditOperationParams {
    /// The parameters of a rule of the document (another material): they are the stored
    /// numbers, and nobody gave them. The marks stay.
    pub(crate) fn by_rule(world: &World, name: &str, params: OpParams) -> Result<Self, CommandError> {
        let mut cmd = Self::new(world, name, params.clone())?;
        (cmd.next.params, cmd.open) = (params, None);
        Ok(cmd)
    }

    /// `params` as they are to be stored, with the marks `open`.
    pub(super) fn stored(mut self, params: &OpParams, open: OpenFeeds) -> Self {
        if let Some(feeds) = pair(params) {
            put(&mut self.next.params, feeds);
        }
        self.open = self.open.map(|(was, _)| (was, open));
        self
    }

    /// The feeds `given` of `params` were given, also with the number that runs.
    pub(super) fn giving(mut self, params: &OpParams, given: OpenFeeds) -> Self {
        let (Some(new), Some(stored), Some((was, open))) = (pair(params), pair(&self.next.params), self.open) else { return self };
        put(&mut self.next.params, (if given.feed { new.0 } else { stored.0 }, if given.plunge_feed { new.1 } else { stored.1 }));
        self.open = Some((was, open.without(given)));
        self
    }
}

/// A command that makes the operation `name`, with its marks.
pub struct WithOpenFeeds<C> {
    command: C,
    name: String,
    open: OpenFeeds,
}

impl<C: Command> WithOpenFeeds<C> {
    #[must_use]
    pub fn new(command: C, name: &str, open: OpenFeeds) -> Self {
        Self { command, name: name.to_owned(), open }
    }
}

impl<C: Command> Command for WithOpenFeeds<C> {
    fn apply(&self, world: &World) {
        self.command.apply(world);
        if let Some(e) = model::find_by_name(world, &self.name) {
            open_feeds::set(world, &e, self.open);
        }
    }

    fn invert(&self, world: &World) {
        self.command.invert(world);
    }

    fn undo_refusal(&self) -> Option<&'static str> {
        self.command.undo_refusal()
    }

    fn settles_feeds(&self) -> bool {
        self.command.settles_feeds()
    }
}
