//! Where the numbers of an operation come from: typed by the user, or given
//! by its tool. The operation remembers it (`Operation::origins`), and the
//! number itself is never asked: 1200 mm/min can be both.
//!
//! The law: a typed number stays; one that
//! nobody typed follows the tool, the material and the machine; a speed and
//! its feed come from one row of the tool.
//!
//! A project of before has no such memory. There a number that is exactly
//! what the earlier tool and material gave follows; each other one stays. One
//! that could be the start value of an operation without a tool stays too,
//! and the command says so.
//!
//! Provenance: our own law over our own seeds.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

use super::OpParams;
use super::tool_seed;
use super::feed_hold::FeedHold;
use crate::machining2d::Lead;
use crate::tools::{Tool, WorkMaterial};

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// A project of before: not remembered.
    #[default]
    Unknown,
    Typed,
    /// The tool's, for the material, or the kind's own start value.
    Given,
}

/// The origin of each number of one operation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BTreeMap<String, Vec<String>>", into = "BTreeMap<String, Vec<String>>")]
pub struct NumberOrigins([Origin; NUMBERS.len()]);

/// In the file: the names under the word, `{"tool": ["feed"], "typed": ["stepdown"]}`.
impl From<NumberOrigins> for BTreeMap<String, Vec<String>> {
    fn from(o: NumberOrigins) -> Self {
        let mut out = Self::new();
        for (n, name) in NUMBERS {
            let word = match o.of(n) {
                Origin::Unknown => continue,
                Origin::Typed => "typed",
                Origin::Given => "tool",
            };
            out.entry(word.to_owned()).or_default().push(name.to_owned());
        }
        out
    }
}

/// A name or a word that this build does not know is not remembered. A name
/// under both words is typed: it stays.
impl From<BTreeMap<String, Vec<String>>> for NumberOrigins {
    fn from(map: BTreeMap<String, Vec<String>>) -> Self {
        let mut out = Self::default();
        for (word, origin) in [("tool", Origin::Given), ("typed", Origin::Typed)] {
            for (n, name) in NUMBERS {
                if map.get(word).is_some_and(|names| names.iter().any(|x| x == name)) {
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
        self.0.get(n as usize).copied().unwrap_or_default()
    }

    pub(crate) fn set(&mut self, n: Number, origin: Origin) {
        if let Some(o) = self.0.get_mut(n as usize) {
            *o = origin;
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The origins of a new operation: a number that its tool or its kind
    /// starts with is given, each other one was stated.
    #[must_use]
    pub fn of_new(world: &World, params: &OpParams, tool: Option<&Tool>, setup: Option<&str>) -> Self {
        let (material, document) = (crate::stock_material::in_force(world, setup), crate::cutting::material_of(world));
        let mut from = vec![super::seed_params(params.kind().ordinal())];
        if let Some(t) = tool {
            from.push(given(params, t, material, document, FeedHold::of(world, setup)));
            from.extend(super::tool_seeded(params, t, material));
        }
        let mut out = Self::default();
        for n in read(params).numbers() {
            let seeded = from.iter().any(|p| same(read(p).of(n), read(params).of(n)));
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
        }
        self
    }

    /// After a change of kind: a number that came along keeps its origin, a
    /// new one is the kind's start value or came with the tool.
    #[must_use]
    pub(crate) fn retyped(self, before: &OpParams, after: &OpParams) -> Self {
        let (a, b) = (read(before), read(after));
        let mut out = Self::default();
        for n in b.numbers() {
            out.set(n, if same(a.of(n), b.of(n)) { self.of(n) } else { Origin::Given });
        }
        out
    }

    /// The numbers that a params patch names were stated, also with the value
    /// that they had.
    pub(crate) fn name(&mut self, patch: &serde_json::Value) {
        for (n, name) in NUMBERS {
            if patch.get(name).is_some_and(|v| !v.is_null()) {
                self.set(n, Origin::Typed);
            }
        }
    }
}

/// One number as it stands; a lead with its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Plain(Option<f64>),
    Shape(Lead),
}

enum Slot<'a> {
    Plain(&'a mut f64),
    Maybe(&'a mut Option<f64>),
    Shape(&'a mut Lead),
}

struct Values([Option<Value>; NUMBERS.len()]);

impl Values {
    fn of(&self, n: Number) -> Option<Value> {
        self.0.get(n as usize).copied().flatten()
    }

    fn numbers(&self) -> impl Iterator<Item = Number> + '_ {
        NUMBERS.iter().map(|(n, _)| *n).filter(|n| self.of(*n).is_some())
    }
}

fn close(a: f64, b: f64) -> bool {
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
        OpParams::MultiAxisRough { feed, plunge_feed, stepover, stepdown, .. } => {
            [Some(Plain(feed)), Some(Plain(plunge_feed)), Some(Plain(stepover)), Some(Plain(stepdown)), None, None, None]
        }
        OpParams::Finish3D { pattern: crate::finishing3d::FinishPattern::Waterline, feed, plunge_feed, stepdown, .. } => {
            [Some(Plain(feed)), Some(Plain(plunge_feed)), None, Some(Maybe(stepdown)), None, None, None]
        }
        other => {
            let f = tool_seed::fields(other);
            [f.feed.map(Plain), f.plunge.map(Plain), f.stepover.map(Plain), f.stepdown.map(Plain), f.helix.map(Plain), f.lead.map(Shape), f.peck.map(Plain)]
        }
    }
}

fn read(p: &OpParams) -> Values {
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

/// Take the number `n` out of `p`: what then stands there, a tool gave.
pub(crate) fn zero(p: &mut OpParams, n: Number) {
    write(p, n, Some(Value::Plain(Some(0.0))));
}

/// The number `n` of `p`, where the kind has one that is set.
#[must_use]
pub(crate) fn number(p: &OpParams, n: Number) -> Option<f64> {
    match read(p).of(n)? {
        Value::Plain(v) => v,
        Value::Shape(_) => None,
    }
}

/// `params` with every number that `tool` gives for `material` (`document` is
/// the document's material, which the tool's running feed follows, #2724).
/// The one chain of a new operation, held to the machine (`hold`); a Face in one level and a lead that is
/// no arc stay so.
#[must_use]
pub(crate) fn given(params: &OpParams, tool: &Tool, material: Option<WorkMaterial>, document: Option<WorkMaterial>, hold: FeedHold) -> OpParams {
    let tool = &*hold.tool(tool);
    let mut q = params.clone();
    tool_seed::seed_from_tool(&mut q, tool, material);
    crate::cutting_rows::seed_into(&mut q, tool, material);
    super::feed_rating::seed_into(&mut q, tool, material, document);
    if matches!(params, OpParams::Face { stepdown: None, .. }) {
        put(&mut q, Number::Stepdown, params);
    }
    if !matches!(read(params).of(Number::Lead), Some(Value::Shape(Lead::Arc { .. }))) {
        put(&mut q, Number::Lead, params);
    }
    hold.axes(&mut q);
    q
}

/// An operation's numbers after another tool or another material.
pub(crate) struct Followed {
    pub params: OpParams,
    pub origins: NumberOrigins,
    /// Not remembered, and maybe a start value: kept, with the tool's number.
    pub unclear: Vec<(Number, f64, f64)>,
}

/// A typed speed under the feeds of a tool's row: the row's feed per tooth at
/// that speed. Each factor is the typed speed over the row's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TypedSpeed {
    pub before: f64,
    pub now: f64,
}

pub(super) fn scale_feeds(p: &mut OpParams, k: f64) {
    for n in [Number::Feed, Number::Plunge] {
        if let Some(v) = number(p, n) {
            write(p, n, Some(Value::Plain(Some((v * k).round().max(1.0)))));
        }
    }
}

/// The numbers that nobody typed become those of `tool` for `material`; the
/// typed ones stay. `old` is the tool and the material that they were made for.
/// With a typed `speed` the feeds are the row's per tooth, not per minute.
pub(crate) fn follow(
    params: &OpParams,
    mut origins: NumberOrigins,
    old: Option<(&Tool, Option<WorkMaterial>)>,
    (tool, material): (&Tool, Option<WorkMaterial>),
    document: Option<WorkMaterial>,
    speed: Option<TypedSpeed>,
    hold: FeedHold,
) -> Followed {
    // Under a typed speed the machine holds the feed of that speed, below.
    let first = if speed.is_some() { FeedHold::default() } else { hold };
    let mut to = given(params, tool, material, document, first);
    let mut before = Vec::new();
    if let Some((t, m)) = old {
        before.extend([given(params, t, m, document, first), given(params, t, m, m, first)]);
        before.extend(super::tool_seeded(params, t, m));
    }
    // What the tool gave: where it gives the same now, nothing follows.
    let mut gave = before.first().cloned();
    if let Some(s) = speed {
        scale_feeds(&mut to, s.now);
        hold.axes(&mut to);
        if let Some(p) = &mut gave {
            scale_feeds(p, s.before);
            hold.axes(p);
        }
        // The feeds of an earlier change under this speed are the tool's too.
        before.extend(gave.clone());
    }
    let start = super::seed_params(params.kind().ordinal());
    let mut next = params.clone();
    let mut unclear = Vec::new();
    for n in read(params).numbers() {
        let now = read(params).of(n);
        if gave.as_ref().is_some_and(|p| same(read(p).of(n), read(&to).of(n))) {
            continue;
        }
        if origins.of(n) == Origin::Unknown && before.iter().any(|p| same(read(p).of(n), now)) {
            origins.set(n, Origin::Given);
        }
        match origins.of(n) {
            Origin::Given => put(&mut next, n, &to),
            Origin::Unknown if same(read(&start).of(n), now) => {
                if let (Some(now), Some(new)) = (number(params, n), number(&to, n))
                    && !close(now, new)
                {
                    unclear.push((n, now, new));
                }
            }
            _ => {}
        }
    }
    Followed { params: next, origins, unclear }
}

/// "F1200 kept, the file does not say if it was typed (the tool: F2400)".
#[must_use]
pub(crate) fn unclear_line(unclear: &[(Number, f64, f64)], u: crate::units::Unit) -> Option<String> {
    let word = |n: Number, v: f64| match n {
        Number::Feed => format!("F{}", crate::units::feed(v, u)),
        Number::Plunge => format!("plunge F{}", crate::units::feed(v, u)),
        _ => format!("{} {} {}", NUMBERS.iter().find(|(m, _)| *m == n).map_or("", |(_, name)| name).replace('_', " "), crate::units::len(v, u, 3), u.suffix()),
    };
    let list = |pick: fn(&(Number, f64, f64)) -> f64| unclear.iter().map(|x| word(x.0, pick(x))).collect::<Vec<_>>().join(", ");
    (!unclear.is_empty()).then(|| format!("{} kept, the file does not say if it was typed (the tool: {})", list(|x| x.1), list(|x| x.2)))
}
