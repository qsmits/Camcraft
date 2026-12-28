//! The origins of the numbers in the project file: under `tool` the names of the numbers
//! that the tool gave (`speed`: the operation's own speed is one that a tool gave), under
//! `typed` those of the typed ones. A name under both words is
//! typed, and one that the file does not name counts as typed. A mark counts only where its
//! number is the one that the tool gives (`landing::proven`). `typed_for`: what a typed
//! number was typed for (`origins::Chip`).
//!
//! Provenance: our own file format.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::numbers::SPEED;
use super::origins::{Chip, NUMBERS, NumberOrigins, Origin};

/// `origins::Chip`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct ChipDto {
    stands: f64,
    per: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    teeth: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OriginsDto {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tool: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    typed: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    typed_for: BTreeMap<String, ChipDto>,
}

impl OriginsDto {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// A name that this build does not know is not remembered.
    #[must_use]
    pub fn read(&self) -> NumberOrigins {
        let speed = |list: &[String]| list.iter().any(|t| t == SPEED);
        let mut out = NumberOrigins::default();
        out.held_speed = speed(&self.tool) && !speed(&self.typed);
        let sane = |c: &ChipDto| [c.stands, c.per, c.teeth.unwrap_or(1.0)].iter().all(|v| v.is_finite() && *v > 0.0);
        out.chips = self.typed_for.iter().filter(|(_, c)| sane(c)).map(|(what, c)| (what.clone(), Chip { stands: c.stands, per: c.per, teeth: c.teeth })).collect();
        for (n, name) in NUMBERS {
            let under = |list: &[String]| list.iter().any(|t| t == name);
            if under(&self.typed) {
                out.set(n, Origin::Typed);
            } else if under(&self.tool) {
                out.set(n, Origin::Given);
            }
        }
        out
    }
}

impl NumberOrigins {
    /// For the file, beside the numbers of the operation.
    #[must_use]
    pub fn to_file(&self) -> OriginsDto {
        let of = |origin| NUMBERS.iter().filter(move |(n, _)| self.of(*n) == origin).map(|(_, name)| (*name).to_owned());
        OriginsDto { tool: of(Origin::Given).chain(self.held_speed.then(|| SPEED.to_owned())).collect(), typed: of(Origin::Typed).collect(), typed_for: self.chips.iter().map(|(what, c)| (what.clone(), ChipDto { stands: c.stands, per: c.per, teeth: c.teeth })).collect() }
    }
}
