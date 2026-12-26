//! Where the numbers of an operation come from: typed by the user, or given
//! by its tool. The operation remembers it (`Operation::origins`), and the
//! number itself is never asked: 1200 mm/min can be both.
//!
//! The law: a typed number stays; one that nobody typed follows the tool, the
//! material and the machine (`operation::numbers`, the one function). A number
//! without a mark, of a project of before, counts as typed.
//!
//! Beside each typed speed and feed stands what it means ([`Intent`], `intents`).
//!
//! Provenance: our own law over our own seeds.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

use super::OpParams;
use super::tool_seed;
use crate::machining2d::Lead;
use crate::tools::Tool;

/// A number that a tool gives to an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    Feed,
    Plunge,
    Stepover,
    Stepdown,
    Helix,
    Lead,
    Peck,
}

/// Each number with its name in the project file (its parameter's name).
const NUMBERS: [(Number, &str); 7] = [
    (Number::Feed, "feed"),
    (Number::Plunge, "plunge_feed"),
    (Number::Stepover, "stepover"),
    (Number::Stepdown, "stepdown"),
    (Number::Helix, "helix_radius"),
    (Number::Lead, "lead"),
    (Number::Peck, "peck"),
];

impl Number {
    /// Its name in the project file.
    pub(crate) fn name(self) -> &'static str {
        NUMBERS.iter().find(|(n, _)| *n == self).map_or("", |(_, name)| name)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// A project of before: not remembered. It counts as typed.
    #[default]
    Unknown,
    Typed,
    /// The tool's, for the material, or the kind's own start value.
    Given,
}

/// What a typed speed or feed means (`operation::intents`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Intent {
    /// The number as it was typed, rpm or mm/min.
    pub typed: f64,
    /// A feed: mm per revolution. A speed: rpm x diameter.
    pub per: f64,
    /// The teeth that shared the feed (0: not stated).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub teeth: u32,
    /// No change by itself gives a higher number.
    pub top: f64,
    /// The feed per revolution of the tool, where the chip table does not allow the
    /// typed one: it counts from the moment that the change lands.
    #[serde(skip)]
    pub fell: Option<f64>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's signature
fn is_zero(v: &u32) -> bool {
    *v == 0
}

impl Intent {
    fn usable(&self) -> bool {
        [self.typed, self.per, self.top].iter().all(|v| v.is_finite() && *v > 0.0)
    }
}

/// The origin of each number of one operation, and what was typed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "InFile", into = "InFile")]
pub struct NumberOrigins {
    marks: [Origin; NUMBERS.len()],
    intent: BTreeMap<String, Intent>,
}

/// In the file: the names under the word, `{"tool": ["feed"], "typed": ["stepdown"]}`,
/// and under `intent` what each typed speed and feed means.
#[derive(Default, Serialize, Deserialize)]
struct InFile {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tool: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    typed: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    intent: BTreeMap<String, Intent>,
}

impl From<NumberOrigins> for InFile {
    fn from(o: NumberOrigins) -> Self {
        let names = |origin| NUMBERS.iter().filter(|(n, _)| o.of(*n) == origin).map(|(_, name)| (*name).to_owned()).collect();
        Self { tool: names(Origin::Given), typed: names(Origin::Typed), intent: o.intent }
    }
}

/// A name that this build does not know is not remembered. A name under both
/// words is typed: it stays.
impl From<InFile> for NumberOrigins {
    fn from(file: InFile) -> Self {
        let mut out = Self { intent: file.intent, ..Self::default() };
        for (names, origin) in [(&file.tool, Origin::Given), (&file.typed, Origin::Typed)] {
            for (n, name) in NUMBERS {
                if names.iter().any(|x| x == name) {
                    out.set(n, origin);
                }
            }
        }
        out
    }
}

impl NumberOrigins {
    #[must_use]
    pub fn of(&self, n: Number) -> Origin {
        self.marks.get(n as usize).copied().unwrap_or_default()
    }

    pub(crate) fn set(&mut self, n: Number, origin: Origin) {
        if let Some(o) = self.marks.get_mut(n as usize) {
            *o = origin;
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// What the typed number `what` means.
    pub(crate) fn intent(&self, what: &str) -> Option<&Intent> {
        self.intent.get(what).filter(|i| i.usable())
    }

    pub(crate) fn intend(&mut self, what: &str, intent: Intent) {
        self.intent.insert(what.to_owned(), intent);
    }

    pub(crate) fn drop_intent(&mut self, what: &str) {
        self.intent.remove(what);
    }

    /// The number `what` has landed as `now`.
    pub(crate) fn land(&mut self, what: &str, now: f64) {
        if let Some(i) = self.intent.get_mut(what) {
            i.top = i.top.min(now);
            i.per = i.fell.take().unwrap_or(i.per);
        }
    }

    /// The origins of a new operation at its own speed `rpm`: a number that its
    /// tool gives there is given, each other one was stated.
    #[must_use]
    pub fn of_new(world: &World, params: &OpParams, tool: Option<(&str, &Tool)>, setup: Option<&str>, rpm: Option<f64>) -> Self {
        let its = tool.map(|(name, t)| super::numbers::own(params, rpm, &super::numbers::Cut::of(world, setup, name, t)));
        let mut out = Self::default();
        for n in read(params).numbers() {
            let seeded = its.as_ref().is_some_and(|p| same(read(p).of(n), read(params).of(n)));
            out.set(n, if seeded { Origin::Given } else { Origin::Typed });
        }
        out
    }

    /// After an edit from `before` to `after`: what changed was typed.
    #[must_use]
    pub fn edited(self, before: &OpParams, after: &OpParams) -> Self {
        self.moved(before, after, Origin::Typed)
    }

    /// The numbers that differ between `before` and `after` are from `origin`.
    #[must_use]
    pub(crate) fn moved(mut self, before: &OpParams, after: &OpParams, origin: Origin) -> Self {
        let (a, b) = (read(before), read(after));
        for n in b.numbers().filter(|n| !same(a.of(*n), b.of(*n))) {
            self.set(n, origin);
            self.intent.remove(n.name());
        }
        self
    }

    /// After a change of kind: a number that came along keeps its origin, a
    /// new one is the kind's start value or came with the tool.
    #[must_use]
    pub(crate) fn retyped(self, before: &OpParams, after: &OpParams) -> Self {
        let (a, b) = (read(before), read(after));
        let mut out = Self { intent: self.intent.clone(), ..Self::default() };
        for n in b.numbers() {
            out.set(n, if same(a.of(n), b.of(n)) { self.of(n) } else { Origin::Given });
        }
        out
    }

    /// The numbers that a params patch names were stated, also with the value
    /// that they had.
    pub(crate) fn name(&mut self, patch: &serde_json::Value) -> Vec<Number> {
        let named: Vec<Number> = NUMBERS.iter().filter(|(_, name)| patch.get(name).is_some_and(|v| !v.is_null())).map(|(n, _)| *n).collect();
        for n in &named {
            self.set(*n, Origin::Typed);
            self.intent.remove(n.name());
        }
        // The other feeds have no mark. Those of the links are named inside a group.
        let link = |field: &str| patch.pointer(&format!("/links/approach/{field}")).is_some_and(|v| !v.is_null());
        for (what, is) in [("ramp_entry_feed", link("ramp_feed")), ("entry_plunge_feed", link("plunge_feed"))] {
            if is {
                self.intent.remove(what);
            }
        }
        self.intent.retain(|what, _| patch.get(what).is_none_or(serde_json::Value::is_null));
        named
    }
}

/// One number as it stands; a lead with its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Value {
    Plain(Option<f64>),
    Shape(Lead),
}

enum Slot<'a> {
    Plain(&'a mut f64),
    Maybe(&'a mut Option<f64>),
    Shape(&'a mut Lead),
}

pub(crate) struct Values([Option<Value>; NUMBERS.len()]);

impl Values {
    pub(crate) fn of(&self, n: Number) -> Option<Value> {
        self.0.get(n as usize).copied().flatten()
    }

    pub(crate) fn numbers(&self) -> impl Iterator<Item = Number> + '_ {
        NUMBERS.iter().map(|(n, _)| *n).filter(|n| self.of(*n).is_some())
    }
}

pub(crate) fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6
}

fn same(a: Option<Value>, b: Option<Value>) -> bool {
    match (a, b) {
        (Some(Value::Plain(Some(a))), Some(Value::Plain(Some(b)))) => close(a, b),
        (Some(Value::Shape(Lead::Arc { radius: a })), Some(Value::Shape(Lead::Arc { radius: b }))) => close(a, b),
        (a, b) => a == b,
    }
}

/// The numbers that a tool gives to the kind of `p`, by [`Number`].
fn slots(p: &mut OpParams) -> [Option<Slot<'_>>; NUMBERS.len()] {
    use Slot::{Maybe, Plain, Shape};
    match p {
        OpParams::Face { feed, plunge_feed, stepover, stepdown, .. } => [Some(Plain(feed)), Some(Plain(plunge_feed)), Some(Plain(stepover)), Some(Maybe(stepdown)), None, None, None],
        OpParams::Drill { feed, plunge_feed, peck, .. } => [Some(Plain(feed)), Some(Plain(plunge_feed)), None, None, None, None, Some(Plain(peck))],
        OpParams::Thread { feed, plunge_feed, .. } => [Some(Plain(feed)), Some(Plain(plunge_feed)), None, None, None, None, None],
        OpParams::Finish3D { pattern: crate::finishing3d::FinishPattern::Waterline, feed, plunge_feed, stepdown, .. } => {
            [Some(Plain(feed)), Some(Plain(plunge_feed)), None, Some(Maybe(stepdown)), None, None, None]
        }
        other => {
            let f = tool_seed::fields(other);
            [f.feed.map(Plain), f.plunge.map(Plain), f.stepover.map(Plain), f.stepdown.map(Plain), f.helix.map(Plain), f.lead.map(Shape), f.peck.map(Plain)]
        }
    }
}

pub(crate) fn read(p: &OpParams) -> Values {
    let mut p = p.clone();
    Values(slots(&mut p).map(|s| {
        s.map(|s| match s {
            Slot::Plain(v) => Value::Plain(Some(*v)),
            Slot::Maybe(v) => Value::Plain(*v),
            Slot::Shape(l) => Value::Shape(*l),
        })
    }))
}

fn write(p: &mut OpParams, n: Number, value: Option<Value>) {
    let slot = slots(p).into_iter().nth(n as usize).flatten();
    match (slot, value) {
        (Some(Slot::Plain(f)), Some(Value::Plain(Some(v)))) => *f = v,
        (Some(Slot::Maybe(f)), Some(Value::Plain(v))) => *f = v,
        (Some(Slot::Shape(f)), Some(Value::Shape(l))) => *f = l,
        _ => {}
    }
}

/// Put the number `n` of `from` in `p`.
pub(crate) fn put(p: &mut OpParams, n: Number, from: &OpParams) {
    write(p, n, read(from).of(n));
}

/// Set the plain number `n` of `p`, where the kind has it.
pub(crate) fn set(p: &mut OpParams, n: Number, v: f64) {
    write(p, n, Some(Value::Plain(Some(v))));
}

/// The number `n` of `p`, where the kind has one that is set.
#[must_use]
pub(crate) fn number(p: &OpParams, n: Number) -> Option<f64> {
    match read(p).of(n)? {
        Value::Plain(v) => v,
        Value::Shape(_) => None,
    }
}
