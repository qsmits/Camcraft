//! Where the numbers of an operation come from: typed by the user, or given
//! by its tool. The operation remembers it (`Operation::origins`), and the
//! number itself is never asked: 1200 mm/min can be both.
//!
//! The law: a typed number stays; one that nobody typed follows the tool, the
//! material and the machine (`operation::numbers`). A number without a mark, or with
//! two, counts as typed.
//!
//! A mark proves nothing by itself: it counts where the number is the one that its source
//! gives (`landing::proven`). What a typed number was typed for stands beside it ([`Chip`]).
//!
//! Provenance: our own law over our own seeds.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;

use super::OpParams;
use super::cut_feeds::feeds;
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
    /// The return feed of a Trochoidal slot.
    Return,
}

/// Each number with its name in the project file (its parameter's name).
pub(super) const NUMBERS: [(Number, &str); 8] = [
    (Number::Feed, "feed"),
    (Number::Plunge, "plunge_feed"),
    (Number::Stepover, "stepover"),
    (Number::Stepdown, "stepdown"),
    (Number::Helix, "helix_radius"),
    (Number::Lead, "lead"),
    (Number::Peck, "peck"),
    (Number::Return, "return_feed"),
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

/// What the user meant with a feed or a speed that he typed: written when the number first
/// gives way to another tool, material or speed, and read from then on instead of the lowered
/// number. It never raises a number, and it counts only beside the number that it stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Chip {
    /// The number that stands now.
    pub stands: f64,
    /// The feed for each turn (mm); of the speed: rpm x diameter.
    pub per: f64,
    /// The teeth that shared the feed; `None`: a drill, or a tool that does not say.
    pub teeth: Option<f64>,
}

/// The origin of each number of one operation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NumberOrigins {
    marks: [Origin; NUMBERS.len()],
    /// The operation's own speed is that of a suggestion, and nobody typed it: it follows the
    /// tool, the material and the machine.
    pub(crate) held_speed: bool,
    /// What each typed number was typed for, by its name in the file.
    pub(crate) chips: BTreeMap<String, Chip>,
}

impl NumberOrigins {
    #[must_use]
    pub fn of(&self, n: Number) -> Origin {
        self.marks.get(n as usize).copied().unwrap_or_default()
    }

    pub fn set(&mut self, n: Number, origin: Origin) {
        if let Some(o) = self.marks.get_mut(n as usize) {
            *o = origin;
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The origins of a new operation at its own speed `rpm`: a number that its
    /// tool gives there is given, each other one was stated.
    #[must_use]
    pub fn of_new(world: &World, params: &OpParams, tool: Option<(&str, &Tool)>, setup: Option<&str>, rpm: Option<f64>) -> Self {
        let own = tool.map(|(name, t)| super::numbers::own(params, rpm, &super::numbers::Cut::of(world, setup, name, t)));
        // What is made from the cutting feed goes with the one that stands.
        let its = own.clone().map(|mut p| {
            put(&mut p, Number::Feed, params);
            super::cut_feeds::hold_to_share(&mut p, |_| true);
            p
        });
        let mut out = Self::default();
        for n in read(params).numbers() {
            let its = if n == Number::Feed { own.as_ref() } else { its.as_ref() };
            let seeded = its.is_some_and(|p| same(read(p).of(n), read(params).of(n)));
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
        let mut out = Self { marks: Default::default(), ..self.clone() };
        for n in b.numbers() {
            out.set(n, if same(a.of(n), b.of(n)) { self.of(n) } else { Origin::Given });
        }
        out
    }

    /// Is the number `what` (its name in the file) one that the tool gave?
    #[must_use]
    pub fn gives(&self, what: &str) -> bool {
        NUMBERS.iter().any(|(n, name)| *name == what && self.of(*n) == Origin::Given)
    }

    /// The user gave the number `what` (its name in the file).
    pub fn state(&mut self, what: &str) {
        if let Some((n, _)) = NUMBERS.iter().find(|(_, name)| *name == what) {
            self.set(*n, Origin::Typed);
        }
        self.held_speed &= what != super::numbers::SPEED;
        // It is typed for what runs now.
        self.chips.remove(what);
    }

    /// Keep `chip` for the number `what`, where the number itself does not say it: `plain` is
    /// what it would be typed for beside the tool and the speed of now.
    pub(crate) fn keep(&mut self, what: String, chip: Chip, plain: Option<Chip>) {
        if plain.is_some_and(|p| p.teeth == chip.teeth && (p.per - chip.per).abs() <= 1e-9 * chip.per) {
            self.chips.remove(&what);
        } else {
            self.chips.insert(what, chip);
        }
    }

    /// What the number `what` was typed for, where it is still the one that `stands`.
    pub(crate) fn chip(&self, what: &str, stands: f64) -> Option<Chip> {
        self.chips.get(what).copied().filter(|c| close(c.stands, stands))
    }
}

/// The numbers that a params patch names, by their names in the file: they were given,
/// also with the value of before.
pub(crate) fn named(patch: &serde_json::Value) -> Vec<String> {
    let is = |v: Option<&serde_json::Value>| v.is_some_and(|v| !v.is_null());
    let own = NUMBERS.iter().map(|(_, name)| *name).chain(["finish_feed", "boundary_feed"]).filter(|name| is(patch.get(name)));
    // Those of the links are named inside a group.
    let links = [("ramp_entry_feed", "ramp_feed"), ("entry_plunge_feed", "plunge_feed")];
    own.chain(links.into_iter().filter(|(_, field)| is(patch.pointer(&format!("/links/approach/{field}")))).map(|(what, _)| what)).map(str::to_owned).collect()
}

/// A new operation from the numbers of its tool with a patch over them that names `given`:
/// a feed that is made from the cutting feed goes down with the one of the patch.
pub(crate) fn hold_new(p: &mut OpParams, given: &[String]) {
    super::cut_feeds::hold_to_share(p, |n| !given.iter().any(|w| w == n.name()));
}

/// The names of the numbers and feeds that differ between `a` and `b`.
#[must_use]
pub fn differing(a: &OpParams, b: &OpParams) -> Vec<String> {
    let (x, y) = (read(a), read(b));
    let mut out: Vec<String> = y.numbers().filter(|n| !same(x.of(*n), y.of(*n))).map(|n| n.name().to_owned()).collect();
    let was = feeds(a);
    for (what, v) in feeds(b) {
        let what_key = super::numbers::key(what);
        if !out.contains(&what_key) && !was.iter().any(|(w, old)| *w == what && close(*old, v)) {
            out.push(what_key);
        }
    }
    out
}

/// Set the feed `what` (its name in the file) of `p`; the one feed of a drill is written to
/// both of its numbers.
pub fn set_feed(p: &mut OpParams, what: &str, feed: f64) {
    let drill = matches!(p, OpParams::Drill { .. });
    super::cut_feeds::each_feed(p, |row, f| {
        if drill || super::numbers::key(row) == what {
            *f = feed;
        }
    });
}

/// The number of `p` that stands at the address `at`, by its name in the file: for a field
/// that took a typed number and knows the place that it writes, and no name.
#[must_use]
pub fn name_at(p: &mut OpParams, at: usize) -> Option<String> {
    let here = |v: &f64| std::ptr::from_ref(v).addr() == at;
    let slot = slots(p).into_iter().zip(NUMBERS).find_map(|(slot, (_, name))| {
        let hit = match slot? {
            Slot::Plain(v) => here(v),
            Slot::Maybe(v) => v.as_ref().is_some_and(here),
            Slot::Shape(Lead::Arc { radius: v } | Lead::Tangential { radius: v } | Lead::Linear { length: v } | Lead::Perpendicular { length: v }) => here(v),
            Slot::Shape(Lead::None) => false,
        };
        hit.then(|| name.to_owned())
    });
    let mut found = slot;
    super::cut_feeds::each_feed(p, |what, v| {
        if found.is_none() && here(v) {
            found = Some(super::numbers::key(what));
        }
    });
    found
}

/// Put the numbers `keys` (names in the file) of `from` in `p`; `None`: each one.
pub fn copy(p: &mut OpParams, from: &OpParams, keys: Option<&[String]>) {
    let wanted = |name: &str| keys.is_none_or(|k| k.iter().any(|k| k == name));
    for (n, _) in NUMBERS.iter().filter(|(_, name)| wanted(name)) {
        put(p, *n, from);
    }
    let its = feeds(from);
    super::cut_feeds::each_feed(p, |what, f| {
        if let Some((_, v)) = its.iter().find(|(w, _)| *w == what && wanted(&super::numbers::key(what))) {
            *f = *v;
        }
    });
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

pub(super) fn same(a: Option<Value>, b: Option<Value>) -> bool {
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
        OpParams::Face { feed, plunge_feed, stepover, stepdown, .. } => [Some(Plain(feed)), Some(Plain(plunge_feed)), Some(Plain(stepover)), Some(Maybe(stepdown)), None, None, None, None],
        OpParams::Drill { feed, plunge_feed, peck, .. } => [Some(Plain(feed)), Some(Plain(plunge_feed)), None, None, None, None, Some(Plain(peck)), None],
        OpParams::Thread { feed, plunge_feed, .. } => [Some(Plain(feed)), Some(Plain(plunge_feed)), None, None, None, None, None, None],
        OpParams::Finish3D { pattern: crate::finishing3d::FinishPattern::Waterline, feed, plunge_feed, stepdown, .. } => {
            [Some(Plain(feed)), Some(Plain(plunge_feed)), None, Some(Maybe(stepdown)), None, None, None, None]
        }
        other => {
            let f = tool_seed::fields(other);
            [f.feed.map(Plain), f.plunge.map(Plain), f.stepover.map(Plain), f.stepdown.map(Plain), f.helix.map(Plain), f.lead.map(Shape), f.peck.map(Plain), f.back.map(Plain)]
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
