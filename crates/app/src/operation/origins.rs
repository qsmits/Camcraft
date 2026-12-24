//! Where the numbers of an operation come from: typed by the user, or given
//! by its tool. The operation remembers it (`Operation::origins`), and the
//! number itself is never asked: 1200 mm/min can be both.
//!
//! The law (owner and last review, 23 Dec): a typed number stays; one that
//! nobody typed follows the tool, the material and the machine; a speed and
//! its feed come from one row of the tool.
//!
//! Legacy holes always stay. Legacy numbers follow an unambiguous tool default.
//! Provenance: our own law over our own seeds.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

use super::OpParams;
use super::tool_seed;
use crate::machining2d::Lead;
use crate::tools::{Tool, WorkMaterial};

/// A number that a tool gives to an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    Feed, Plunge, Stepover, Stepdown, Helix, Lead, Peck,
    /// The entry feeds that a suggestion raised for a thin chip states: at full
    /// engagement no raise is allowed (`suggestion_feeds`).
    Ramp,
    LeadPct,
    Holes,
}

const NUMBERS: [(Number, &str); 10] = [
    (Number::Feed, "feed"),
    (Number::Plunge, "plunge_feed"),
    (Number::Stepover, "stepover"),
    (Number::Stepdown, "stepdown"),
    (Number::Helix, "helix_radius"),
    (Number::Lead, "lead"),
    (Number::Peck, "peck"),
    (Number::Ramp, "ramp_feed"),
    (Number::LeadPct, "lead_feed_pct"),
    (Number::Holes, "holes"),
];
const SPEED: &str = "spindle_rpm";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// A project of before: not remembered.
    #[default]
    Unknown,
    Typed,
    /// The tool's, for the material, or the kind's own start value.
    Given,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BTreeMap<String, Vec<String>>", into = "BTreeMap<String, Vec<String>>")]
pub struct NumberOrigins {
    numbers: [Origin; NUMBERS.len()],
    /// `Operation::spindle_rpm` is from the suggestion, nobody typed it.
    speed_given: bool,
}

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
        if o.speed_given {
            out.entry("tool".to_owned()).or_default().push(SPEED.to_owned());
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
        out.speed_given = map.get("tool").is_some_and(|names| names.iter().any(|x| x == SPEED));
        out
    }
}

impl NumberOrigins {
    #[must_use]
    pub fn of(&self, n: Number) -> Origin {
        self.numbers.get(n as usize).copied().unwrap_or_default()
    }

    pub(crate) fn set(&mut self, n: Number, origin: Origin) {
        if let Some(o) = self.numbers.get_mut(n as usize) {
            *o = origin;
        }
    }

    /// Explicit size picks own even an unchanged list.
    pub fn own_holes(&mut self) {
        self.set(Number::Holes, Origin::Typed);
    }

    /// `mine`, with the speed's origin of `other`.
    #[must_use]
    pub(crate) fn with_speed_of(mine: Self, other: Self) -> Self {
        Self { speed_given: other.speed_given, ..mine }
    }

    /// Is the operation's own speed from the suggestion, not typed?
    #[must_use]
    pub fn speed_given(&self) -> bool {
        self.speed_given
    }

    pub fn set_speed_given(&mut self, given: bool) {
        self.speed_given = given;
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
            from.push(given(params, t, material, document));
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
        let mut out = self.moved(before, after, Origin::Typed);
        if super::hole_proposal::changed(before, after) {
            out.set(Number::Holes, Origin::Typed);
        }
        out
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

    /// The typed numbers as they are in `from`.
    pub(crate) fn restore_typed(self, params: &mut OpParams, from: &OpParams) {
        for (n, _) in NUMBERS {
            if self.of(n) == Origin::Typed {
                put(params, n, from);
            }
        }
    }

    /// Every number was stated: a saved recipe, or a suggestion that is the
    /// operation's own.
    #[must_use]
    pub fn all_typed(params: &OpParams) -> Self {
        let mut out = Self::default();
        for n in numbers(params) {
            out.set(n, Origin::Typed);
        }
        out
    }

    /// The feeds are the user's own (a suggestion taken for one operation).
    pub fn own_feeds(&mut self) {
        for n in [Number::Feed, Number::Plunge, Number::Ramp, Number::LeadPct] {
            self.set(n, Origin::Typed);
        }
    }

    /// The numbers that a params patch names were stated, also with the value
    /// that they had.
    pub(crate) fn name(&mut self, patch: &serde_json::Value) {
        if patch.get("cross").is_some() { self.set(Number::Holes, Origin::Typed); }
        let entry = patch.get("links").and_then(|l| l.get("approach"));
        for (n, name) in NUMBERS {
            let at = if matches!(n, Number::Ramp | Number::LeadPct) { entry.or_else(|| patch.get("approach")) } else { Some(patch) };
            if at.and_then(|p| p.get(name)).is_some_and(|v| !v.is_null()) {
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
fn slots(p: &mut OpParams) -> [Option<Slot<'_>>; 7] {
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

/// The entry feeds of the kinds that cut under an adaptive load.
fn entry(p: &mut OpParams, n: Number) -> Option<&mut f64> {
    crate::cutting::adaptive_load(p)?;
    let a = &mut p.links_mut()?.approach;
    match n {
        Number::Ramp => Some(&mut a.ramp_feed),
        Number::LeadPct => Some(&mut a.lead_feed_pct),
        _ => None,
    }
}

fn read(p: &OpParams) -> Values {
    let mut p = p.clone();
    let mut out = Values([None; NUMBERS.len()]);
    for (to, s) in out.0.iter_mut().zip(slots(&mut p)) {
        *to = s.map(|s| match s {
            Slot::Plain(v) => Value::Plain(Some(*v)),
            Slot::Maybe(v) => Value::Plain(*v),
            Slot::Shape(l) => Value::Shape(*l),
        });
    }
    for n in [Number::Ramp, Number::LeadPct] {
        if let (Some(v), Some(to)) = (entry(&mut p, n).copied(), out.0.get_mut(n as usize)) {
            *to = Some(Value::Plain(Some(v)));
        }
    }
    out
}

fn write(p: &mut OpParams, n: Number, value: Option<Value>) {
    if matches!(n, Number::Ramp | Number::LeadPct) {
        if let (Some(f), Some(Value::Plain(Some(v)))) = (entry(p, n), value) {
            *f = v;
        }
        return;
    }
    let slot = slots(p).into_iter().nth(n as usize).flatten();
    match (slot, value) {
        (Some(Slot::Plain(f)), Some(Value::Plain(Some(v)))) => *f = v,
        (Some(Slot::Maybe(f)), Some(Value::Plain(v))) => *f = v,
        (Some(Slot::Shape(f)), Some(Value::Shape(l))) => *f = l,
        _ => {}
    }
}

/// Put `v` in the number `n` of `p`.
pub(crate) fn set_number(p: &mut OpParams, n: Number, v: f64) {
    write(p, n, Some(Value::Plain(Some(v))));
}

/// Put the number `n` of `from` in `p`.
pub(crate) fn put(p: &mut OpParams, n: Number, from: &OpParams) {
    write(p, n, read(from).of(n));
}

/// The number `n` of `p`, where the kind has one that is set.
#[must_use]
pub(crate) fn number(p: &OpParams, n: Number) -> Option<f64> {
    match read(p).of(n)? {
        Value::Plain(v) => v,
        Value::Shape(_) => None,
    }
}

/// The numbers that a tool gives to the kind of `p`.
pub(crate) fn numbers(p: &OpParams) -> Vec<Number> {
    read(p).numbers().collect()
}

pub(crate) fn same_number(a: &OpParams, b: &OpParams, n: Number) -> bool {
    same(read(a).of(n), read(b).of(n))
}

pub(crate) fn scale_feeds(p: &mut OpParams, k: f64) {
    for n in [Number::Feed, Number::Plunge, Number::Ramp] {
        // A ramp feed of 0 is "Auto".
        if let Some(v) = number(p, n).filter(|v| *v > 0.0) {
            write(p, n, Some(Value::Plain(Some((v * k).round().max(1.0)))));
        }
    }
}

/// `params` with every number that `tool` gives for `material` (`document` is
/// the document's material, which the tool's running feed follows, #2724), at
/// the row's own speed. The one chain of a new operation, from the start values
/// of the kind, so that what stands in a number now does not count. A Face in
/// one level and a lead that is no arc stay so.
#[must_use]
pub(crate) fn given(params: &OpParams, tool: &Tool, material: Option<WorkMaterial>, document: Option<WorkMaterial>) -> OpParams {
    let start = super::seed_params(params.kind().ordinal());
    let mut q = params.clone();
    for n in read(params).numbers() {
        put(&mut q, n, &start);
    }
    // The entry feeds are "Auto", also where the start of the kind has no load.
    set_number(&mut q, Number::Ramp, crate::links::Approach::DEFAULT.ramp_feed);
    set_number(&mut q, Number::LeadPct, crate::links::Approach::DEFAULT.lead_feed_pct);
    super::seed::seed_face_for_tool(&mut q, tool);
    super::seed_helix_for_tool(&mut q, tool.diameter);
    tool_seed::seed_from_tool(&mut q, tool, material);
    crate::cutting_rows::seed_into(&mut q, tool, material);
    super::feed_rating::seed_into(&mut q, tool, material, document);
    if matches!(params, OpParams::Face { stepdown: None, .. }) {
        put(&mut q, Number::Stepdown, params);
    }
    if !matches!(read(params).of(Number::Lead), Some(Value::Shape(Lead::Arc { .. }))) {
        put(&mut q, Number::Lead, params);
    }
    q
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
