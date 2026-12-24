//! The one law for the cutting numbers of an operation (coordinator and the
//! second read, 23 Dec).
//!
//! [`automatic`]: every number that a tool gives, fresh from ONE source, S and
//! F together (owner, 23 Dec):
//! 1. the tool's row for the material of the operation's setup;
//! 2. for a shipped tool without one, that states its own material: the
//!    suggestion (`cutting::compute`), inside the limits of the machine. It
//!    goes into the operation, the speed too (`origins.speed_given`), and
//!    never into the tool;
//! 3. the tool's general values, which the page warns of.
//!
//! A typed speed keeps the feed per tooth of that source. [`settle`] puts them in the numbers that nobody typed
//! (`operation::origins`) and leaves the typed ones. It compares with nothing:
//! what is stored in an automatic field does not count.
//!
//! [`execute`]: the gate of every door. `History::execute` looks at the tool,
//! the material and the speed of each operation before and after a command; an
//! operation for which one of them changed is settled in the same undo step.
//! A command can show its numbers beforehand with [`settle`]; it cannot
//! forget them. The list of doors is in
//! `docs/decisions/8143-typed-numbers-are-remembered.md`.
//!
//! Provenance: our own law; S and F of one row, F = fz z n of any machining
//! handbook.

use std::collections::HashMap;

use flecs_ecs::prelude::World;

use crate::cutting_rows;
use crate::operation::OpParams;
use crate::operation::origins::{self, Number, NumberOrigins, Origin};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::{cutting, model, stock_material};

mod gate;
pub(crate) use gate::execute;
mod source;
pub use source::{Source, Sources, speed_from};

/// The suggestion that stands in for the row that a shipped tool does not have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Suggested {
    pub rpm: f64,
    pub feed: f64,
}

/// A feed that is raised for a thin chip, from the suggestion or from a row
/// that it was saved in: what a cut at full engagement may run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raised {
    pub base: f64,
    pub thinning: f64,
}

/// What the automatic numbers of an operation depend on.
#[derive(Clone, Debug, PartialEq)]
pub struct At {
    pub tool: Tool,
    /// In force on the operation's setup.
    pub material: Option<WorkMaterial>,
    /// The document's: the running feed of a tool follows it (#2724).
    pub document: Option<WorkMaterial>,
    /// The speed that the user typed for the operation.
    pub typed_rpm: Option<f64>,
    pub suggested: Option<Suggested>,
    pub raised: Option<Raised>,
}

fn usable(v: f64) -> Option<f64> {
    (v.is_finite() && v > 0.0).then_some(v)
}

/// The speed that the user typed for `op`: not one of the suggestion.
#[must_use]
pub fn typed_rpm(op: &Operation) -> Option<f64> {
    op.spindle_rpm.filter(|_| !op.origins.speed_given())
}

/// Is `tool` one of the shipped tools as it was shipped? Its own material and
/// flutes, stated where the catalog states none, and rows added for a material
/// do not change what it is; another cutter, other general values or another
/// value in a shipped row make it the user's own. A speed that was only held
/// to the machine's `max` when the tool was added is not a change. The flute and
/// the free shank of a drill do not count: a saved drill has those of its older
/// row, and neither gives its speed or feed.
#[must_use]
pub fn shipped(tool: &Tool, max: Option<f64>) -> bool {
    static CATALOG: std::sync::OnceLock<Vec<Tool>> = std::sync::OnceLock::new();
    let drill = tool.kind == crate::tools::ToolKind::Drill;
    let general = |t: &Tool| cutting_rows::row_in(t, None).map_or((t.rpm, t.feed), |r| (r.rpm, r.feed));
    CATALOG.get_or_init(|| crate::tools::catalog().into_iter().map(|(_, t)| t).collect()).iter().filter(|c| c.kind == tool.kind && c.diameter == tool.diameter).any(|c| {
        let ((s, f), (s0, f0)) = (general(tool), general(c));
        let held = max.is_some_and(|m| s0 > m && (s - m.floor()).abs() < 1.0 && (f - f0 * s / s0).abs() <= 1.0);
        let stated = |own: bool, shipped: bool, same: bool| same || (own && !shipped);
        ((s, f) == (s0, f0) || held)
            && stated(tool.tool_material.is_some(), c.tool_material.is_some(), tool.tool_material == c.tool_material)
            && stated(tool.flutes.is_some(), c.flutes.is_some(), tool.flutes == c.flutes)
            && c.cutting.iter().filter(|r| !r.is_unknown()).all(|r| tool.cutting.contains(r))
            && (tool.corner_r, tool.tip_angle, tool.pitch, tool.width, tool.tip_diameter) == (c.corner_r, c.tip_angle, c.pitch, c.width, c.tip_diameter)
            && (drill || (tool.flute_len, tool.shank_len) == (c.flute_len, c.shank_len))
            && (tool.shank_d, tool.center_cutting) == (c.shank_d, c.center_cutting)
            && (&tool.outline, &tool.form, &tool.indexable) == (&c.outline, &c.form, &c.indexable)
    })
}

/// The document as the law reads it; it reads the machine of each setup once.
struct Reader<'w> {
    world: &'w World,
    machines: std::cell::RefCell<HashMap<Option<String>, Option<crate::machine::Machine>>>,
}

impl<'w> Reader<'w> {
    fn new(world: &'w World) -> Self {
        Self { world, machines: Default::default() }
    }

    fn at(&self, op: &Operation, tool: Tool, material: Option<WorkMaterial>, document: Option<WorkMaterial>) -> At {
        let (suggested, raised) = self.suggested(op, &tool, material).unwrap_or_default();
        At { tool, material, document, typed_rpm: typed_rpm(op), suggested, raised }
    }

    /// The suggestion where it is the source, and the raise in the feed of the
    /// source, where it has one.
    fn suggested(&self, op: &Operation, tool: &Tool, material: Option<WorkMaterial>) -> Option<(Option<Suggested>, Option<Raised>)> {
        let (material, tm) = (material?, tool.tool_material?);
        // A Drill can run with a chamfer mill too: then the milling table speaks.
        let hole = matches!(op.params, OpParams::Drill { .. });
        let drills = hole && crate::cutting_hole::tabulated(tool.kind);
        if !(drills || cutting::tabulated(tool.kind) && (hole || cutting::feed_of(&op.params).is_some())) || crate::posting::feed_depends_on_spindle(&op.params, Some(tool.kind)) {
            return None;
        }
        let mut machines = self.machines.borrow_mut();
        let machine = machines.entry(op.setup.clone()).or_insert_with(|| crate::cutting_limits::judged_machine(self.world, op.setup.as_deref()).0).as_ref();
        let mut s = if drills {
            crate::cutting_hole::compute(&op.tool, tool, tm, material, machine)
        } else {
            cutting::compute(&op.tool, tool, tool.flutes?, tm, material, cutting::adaptive_load(&op.params), machine)
        }
        .ok()?;
        if !drills {
            // #6981: a cut that follows a slope can drive Z at the whole feed.
            crate::cutting_limits::hold_to_driven_axes(&mut s, &op.params, machine);
        }
        let (rpm, feed, base) = (usable(s.rpm)?, usable(s.feed)?, usable(crate::suggestion_feeds::base_feed(&s))?);
        let raised = s.thinning.filter(|_| base < feed).map(|thinning| Raised { base, thinning });
        if let Some(row) = cutting_rows::row_in(tool, Some(material)).filter(|r| r.material.is_some()) {
            return Some((None, raised.filter(|_| (row.rpm, row.feed) == (rpm, feed)))); // the tool has a row for it
        }
        shipped(tool, machine.and_then(|m| m.spindle_max)).then_some((Some(Suggested { rpm, feed }), raised))
    }
}

impl At {
    /// For `op` in `world`; `None` when its tool is gone.
    #[must_use]
    pub fn of(world: &World, op: &Operation) -> Option<Self> {
        Self::read(&Reader::new(world), op)
    }

    fn read(reader: &Reader<'_>, op: &Operation) -> Option<Self> {
        let w = reader.world;
        let tool = model::find_by_name(w, &op.tool).and_then(|e| model::tool_of(w, &e))?;
        Some(reader.at(op, tool, stock_material::in_force(w, op.setup.as_deref()), cutting::material_of(w)))
    }

    /// The same with `tool` in place of the operation's.
    #[must_use]
    pub fn with(world: &World, op: &Operation, tool: Tool) -> Self {
        Self::under(world, op, tool, stock_material::in_force(world, op.setup.as_deref()), cutting::material_of(world))
    }

    /// The same under a material that a command is about to state.
    #[must_use]
    pub fn under(world: &World, op: &Operation, tool: Tool, material: Option<WorkMaterial>, document: Option<WorkMaterial>) -> Self {
        Reader::new(world).at(op, tool, material, document)
    }

    /// Is nothing changed between `self` and `other` that an automatic number
    /// depends on? The cutter's size and edges, the source row, the limit of a
    /// hole, the suggestion and the typed speed do; a holder, a shank or a
    /// corner does not. The running numbers of the tool follow the document's
    /// material (#890) and count only where they are the row's limit (#2724).
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        let of = |at: &Self| {
            let t = &at.tool;
            let row = cutting_rows::row_in(t, at.material).map(|r| (r.rpm, r.feed));
            let limit = (at.material == at.document).then_some(t.feed);
            let steps = camcraft_tools::cutting_rows::steps_in_tool(t, at.material);
            let cutter = (t.kind, t.diameter, t.flute_len, t.flutes, t.center_cutting, t.indexable.is_some());
            (cutter, row, limit, steps, at.typed_rpm, at.suggested, at.raised)
        };
        of(self) == of(other)
    }

    /// The speed of the source: the suggestion's, else that of the row in force.
    #[must_use]
    pub fn auto_rpm(&self) -> Option<f64> {
        self.suggested.map(|s| s.rpm).or_else(|| cutting_rows::row_in(&self.tool, self.material).and_then(|r| usable(r.rpm))).or_else(|| usable(self.tool.rpm))
    }

    /// "from the suggestion for Mild steel: the tool has no values for it".
    #[must_use]
    pub fn suggestion_words(&self) -> Option<String> {
        self.suggested.and(self.material).map(suggestion_words)
    }

    /// The typed speed over the source's: the factor of its feeds. 1 without
    /// one, and for a tap, whose feed is its pitch times the speed.
    fn factor(&self, p: &OpParams) -> f64 {
        if crate::posting::feed_depends_on_spindle(p, Some(self.tool.kind)) {
            return 1.0;
        }
        self.typed_rpm.and_then(usable).zip(self.auto_rpm()).map_or(1.0, |(s, auto)| s / auto)
    }
}

/// Where the numbers of a shipped tool without a row come from, in words.
#[must_use]
pub fn suggestion_words(m: WorkMaterial) -> String {
    format!("from the suggestion for {}: the tool has no values for it", m.label())
}

/// `params` with every number that the tool gives, whatever stands there now.
#[must_use]
pub fn automatic(params: &OpParams, at: &At) -> OpParams {
    let mut q = origins::given(params, &at.tool, at.material, at.document);
    if let Some(s) = at.suggested {
        origins::set_number(&mut q, Number::Feed, s.feed);
        origins::set_number(&mut q, Number::Plunge, if matches!(params, OpParams::Drill { .. }) { s.feed } else { crate::operation::tool_seed::plunge_of(s.feed) });
    }
    if let Some(r) = at.raised {
        let of = |q: &OpParams, n| origins::number(q, n);
        let plunge = of(&q, Number::Plunge).map_or(r.base, |v| v.min(r.base));
        origins::set_number(&mut q, Number::Plunge, plunge);
        origins::set_number(&mut q, Number::Ramp, r.base);
        let pct = of(&q, Number::LeadPct).unwrap_or(100.0);
        origins::set_number(&mut q, Number::LeadPct, pct.min((100.0 * r.thinning).floor()));
    }
    let k = at.factor(params);
    if (k - 1.0).abs() > 1e-12 {
        origins::scale_feeds(&mut q, k);
    }
    q
}

/// The numbers of an operation after its tool, material or speed changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Settled {
    pub params: OpParams,
    /// The operation's own speed: typed, or the suggestion's.
    pub spindle_rpm: Option<f64>,
    pub origins: NumberOrigins,
    /// Not remembered, and maybe a start value: kept, with the tool's number.
    pub unclear: Vec<(Number, f64, f64)>,
}

/// Is the number `n` the same in both?
#[must_use]
pub fn same_number(a: &OpParams, b: &OpParams, n: Number) -> bool {
    origins::same_number(a, b, n)
}

/// What a build of before gave under `at`, whose files do not say what was
/// typed: the row's own numbers, per minute, also under a typed speed. So a feed
/// that only a scaled row would give is no proof: it stays, with a line where it
/// is a start value.
fn of_before(params: &OpParams, at: &At) -> OpParams {
    automatic(params, &At { typed_rpm: None, suggested: None, raised: None, ..at.clone() })
}

/// Every number that nobody typed is [`automatic`]; the typed ones stay.
/// `was` is only for a file of before, which does not remember: a number that
/// is exactly what the tool gave then is the tool's.
#[must_use]
pub fn settle(params: &OpParams, mut origins: NumberOrigins, was: Option<&At>, at: &At) -> Settled {
    let to = automatic(params, at);
    let gave = was.map(|w| of_before(params, w));
    let start = crate::operation::seed_params(params.kind().ordinal());
    let mut next = params.clone();
    let mut unclear = Vec::new();
    for n in origins::numbers(params) {
        if origins.of(n) == Origin::Unknown && gave.as_ref().is_some_and(|p| origins::same_number(p, params, n)) {
            origins.set(n, Origin::Given);
        }
        match origins.of(n) {
            Origin::Given => origins::put(&mut next, n, &to),
            Origin::Unknown if origins::same_number(&start, params, n) => {
                if let (Some(now), Some(new)) = (origins::number(params, n), origins::number(&to, n))
                    && (now - new).abs() > 1e-6
                {
                    unclear.push((n, now, new));
                }
            }
            _ => {}
        }
    }
    // The speed goes with the feed: from the suggestion too, or from the row
    // (then the operation has none of its own).
    let auto = at.suggested.map(|s| s.rpm).filter(|_| at.typed_rpm.is_none());
    origins.set_speed_given(auto.is_some());
    Settled { params: next, spindle_rpm: at.typed_rpm.or(auto), origins, unclear }
}

/// `op` with its automatic numbers for the document as it is. The path is out
/// of date when a number moved.
#[must_use]
pub fn settled(world: &World, op: &Operation, was: Option<&At>) -> Operation {
    At::of(world, op).map_or_else(|| op.clone(), |at| settled_at(op, was, &at))
}

pub(crate) fn settled_at(op: &Operation, was: Option<&At>, at: &At) -> Operation {
    let s = settle(&op.params, op.origins, was, at);
    if s.params == op.params && s.spindle_rpm == op.spindle_rpm {
        return Operation { origins: NumberOrigins::with_speed_of(op.origins, s.origins), ..op.clone() };
    }
    let stamp = op.stamp.filter(|_| s.params == op.params);
    Operation { params: s.params, spindle_rpm: s.spindle_rpm, origins: s.origins, stamp, ..op.clone() }
}

/// Does `op` run another speed or other numbers when its tool becomes `next`?
#[must_use]
pub(crate) fn moves_with(world: &World, op: &Operation, next: &Tool) -> bool {
    let Some(was) = At::of(world, op) else { return false };
    let at = At::with(world, op, next.clone());
    if was.same_as(&at) {
        return false;
    }
    let after = settled_at(op, Some(&was), &at);
    let posted = |op: &Operation, at: &At| op.spindle_rpm.or_else(|| At { suggested: None, ..at.clone() }.auto_rpm());
    after.params != op.params || posted(op, &was) != posted(&after, &at)
}

/// A new operation that a shipped tool without a row for the material makes:
/// with the suggestion. So does a row that holds a raised suggestion, for its
/// entry feeds. From each other source its maker has the numbers.
#[must_use]
pub(crate) fn made(world: &World, op: Operation) -> Operation {
    match At::of(world, &op) {
        Some(at) if at.suggested.is_some() || at.raised.is_some() || at.typed_rpm.is_some() => settled_at(&op, None, &at),
        _ => op,
    }
}

/// `op` with the origins that a file of before does not have, as far as its
/// tool and material here tell them; for a copy that goes elsewhere.
#[must_use]
pub fn remembered(world: &World, op: &Operation) -> Operation {
    let Some(at) = At::of(world, op) else { return op.clone() };
    let mut out = op.clone();
    let gave = of_before(&op.params, &at);
    for n in origins::numbers(&op.params) {
        if op.origins.of(n) == Origin::Unknown && origins::same_number(&gave, &op.params, n) {
            out.origins.set(n, Origin::Given);
        }
    }
    out
}

/// Does `op` run the numbers `own` of a suggestion? A plunge feed that nobody
/// typed is the tool's quarter of F, under what the suggestion allows: it does.
#[must_use]
pub fn runs(op: &Operation, own: &OpParams) -> bool {
    let mut own = own.clone();
    let of = |p: &OpParams| origins::number(p, Number::Plunge);
    if op.origins.of(Number::Plunge) != Origin::Typed && of(&op.params).zip(of(&own)).is_some_and(|(now, top)| now <= top) {
        origins::put(&mut own, Number::Plunge, &op.params);
    }
    own == op.params
}
