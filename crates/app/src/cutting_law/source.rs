//! Where the speed and the feed of an operation come from, in words: the one
//! answer for the page, the Issues rows, the post's lines and MCP. It reads
//! what the law (`super`) wrote (the origins and the numbers of the operation)
//! and never guesses from the tool alone what a new operation would get.
//! Provenance: our own words over our own law.

use super::{At, automatic, same_number, typed_rpm};
use crate::cutting_rows;
use crate::operation::OpParams;
use crate::operation::origins::{Number, Origin};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Typed,
    /// The tool's own row for the material.
    Row(WorkMaterial),
    Suggestion(WorkMaterial),
    /// The tool's general values.
    General,
    /// From before: a number that no source gives now and nobody remembers.
    Earlier,
}

impl Source {
    /// "the suggestion for mild steel".
    #[must_use]
    pub fn words(self) -> String {
        match self {
            Source::Typed => "typed".to_owned(),
            Source::Row(m) => format!("the tool's values for {}", m.label().to_lowercase()),
            Source::Suggestion(m) => format!("the suggestion for {}", m.label().to_lowercase()),
            Source::General => "the tool's general values".to_owned(),
            Source::Earlier => "set earlier".to_owned(),
        }
    }
}

/// The sources of the two numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sources {
    pub speed: Source,
    pub feed: Source,
}

impl Sources {
    /// Of `op`, which runs under `at`.
    #[must_use]
    pub fn of(op: &Operation, at: &At) -> Self {
        let row = cutting_rows::row_in(&at.tool, at.material);
        let of_row = row.and_then(|r| r.material).map_or(Source::General, Source::Row);
        let given = op.origins.speed_given().then_some(at.material).flatten().map(Source::Suggestion);
        let speed = if typed_rpm(op).is_some() { Source::Typed } else { given.unwrap_or(of_row) };
        let main = if matches!(op.params, OpParams::Drill { .. }) { Number::Plunge } else { Number::Feed };
        // The feed under the source that the speed has, or that a typed speed
        // leaves: only where the number is really that one.
        let is = |at: &At| same_number(&automatic(&op.params, at), &op.params, main);
        let feed = if op.origins.of(main) == Origin::Typed {
            Source::Typed
        } else if (given.is_some() || typed_rpm(op).is_some()) && at.suggested.is_some() && is(at) {
            at.material.map_or(Source::Earlier, Source::Suggestion)
        } else if is(&At { suggested: None, raised: None, ..at.clone() }) || at.suggested.is_none() && is(at) {
            of_row
        } else {
            Source::Earlier
        };
        Self { speed, feed }
    }

    /// Both in one phrase, `words` for each: "the suggestion for mild steel",
    /// or "speed typed, feed the suggestion for mild steel".
    #[must_use]
    pub fn phrase(self, words: impl Fn(Source) -> String) -> String {
        if self.speed == self.feed { words(self.speed) } else { format!("speed {}, feed {}", words(self.speed), words(self.feed)) }
    }

    #[must_use]
    pub fn has_suggestion(self) -> bool {
        [self.speed, self.feed].iter().any(|s| matches!(s, Source::Suggestion(_)))
    }
}

/// Where the speed that `op` posts comes from, for a line of its own.
#[must_use]
pub fn speed_from(op: &Operation, tool: &Tool, material: Option<WorkMaterial>) -> String {
    if typed_rpm(op).is_some() {
        return "the operation's own number".to_owned();
    }
    match material.filter(|_| op.origins.speed_given()) {
        Some(m) => super::suggestion_words(m).trim_start_matches("from ").to_owned(),
        None => cutting_rows::speed_source(tool, material),
    }
}
