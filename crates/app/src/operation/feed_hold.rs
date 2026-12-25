//! The feeds that a tool gives to an operation, held to the machine of its
//! setup: a number that nobody typed is never one that the post refuses.
//!
//! - A speed of the tool above the spindle maximum gives the feed that keeps
//!   the chip load at the maximum, as a catalog tool that is added to the
//!   document (`AddTool::clamp_to_spindle`, #6537). The speed itself is the
//!   tool's: the machine check of the post still names one that is too high.
//! - A cutting feed is held to X and Y, or to the slowest of X, Y and Z where
//!   the cut can drive Z (#6981, #8535); a plunge feed is held to Z.
//! - A hole cycle and a thread are not held to the axes: their feed belongs to
//!   the speed.
//!
//! A limit that the machine does not state holds nothing. A typed number is
//! not touched. [`words`] says what was held, for the operation page, and
//! [`above_tool`] says a feed per tooth over the one that the tool states.
//!
//! Provenance: our own law; F = fz z n of any machining handbook.

use std::borrow::Cow;

use flecs_ecs::prelude::World;

use super::OpParams;
use super::origins::{self, Number, Origin};
use crate::cutting_limits::{follows_slopes, is_tilted, judged_machine};
use crate::schema::Operation;
use crate::tools::Tool;
use crate::units::{self, Unit};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FeedHold {
    spindle: Option<f64>,
    plane: Option<f64>,
    driven: Option<f64>,
    down: Option<f64>,
}

impl FeedHold {
    #[must_use]
    pub fn of(world: &World, setup: Option<&str>) -> Self {
        let whole = |v: Option<f64>| v.filter(|v| v.is_finite() && *v >= 1.0).map(f64::floor);
        judged_machine(world, setup).0.map_or_else(Self::default, |m| Self {
            spindle: whole(m.spindle_max),
            plane: whole(m.feed_ceiling([1.0, 1.0, 0.0])),
            driven: whole(m.feed_ceiling([1.0, 1.0, 1.0])),
            down: whole(m.feed_ceiling([0.0, 0.0, 1.0])),
        })
    }

    /// The same for an operation that states its own speed: its feeds are made
    /// for that speed.
    pub(crate) fn at_a_stated_speed(self) -> Self {
        Self { spindle: None, ..self }
    }

    fn speed_only(self) -> Self {
        Self { spindle: self.spindle, ..Self::default() }
    }

    /// `tool` with the feeds that keep its chip load where one of its speeds is
    /// above the spindle.
    pub(crate) fn tool(self, tool: &Tool) -> Cow<'_, Tool> {
        let Some(top) = self.spindle.filter(|_| tool.turning.is_none() && crate::posting::spins_spindle(tool.kind)) else {
            return Cow::Borrowed(tool);
        };
        let over = |rpm: f64| rpm.is_finite() && rpm > top;
        if !over(tool.rpm) && !tool.cutting.iter().any(|r| over(r.rpm)) {
            return Cow::Borrowed(tool);
        }
        let mut held = tool.clone();
        let rows = held.cutting.iter_mut().filter(|r| !r.is_recipe()).map(|r| (&mut r.rpm, &mut r.feed));
        for (rpm, feed) in rows.chain([(&mut held.rpm, &mut held.feed)]) {
            let slower = (*feed * top / *rpm).round();
            if over(*rpm) && slower.is_finite() && slower >= 1.0 {
                (*rpm, *feed) = (top, slower);
            }
        }
        Cow::Owned(held)
    }

    /// Hold the cutting and the plunge feed to the axes that they drive.
    pub(crate) fn axes(self, p: &mut OpParams) {
        if matches!(p, OpParams::Drill { .. } | OpParams::Thread { .. }) {
            return;
        }
        let top = if is_tilted(p) || follows_slopes(p) { self.driven } else { self.plane };
        let put = |f: &mut f64, top: Option<f64>| {
            if let Some(top) = top.filter(|t| *f > *t) {
                *f = top;
            }
        };
        if let Some(f) = crate::cutting::feed_mut(p) {
            put(f, top);
        }
        if let Some(f) = crate::plunge_feed::plunge_mut(p) {
            put(f, self.down);
        }
    }
}

/// What the machine held of the feeds that `tool` gives to `op`, while those
/// numbers stand and nobody typed them: "tool feed 3000 mm/min held to the
/// machine's 2000". `None` where nothing was held.
#[must_use]
pub fn words(world: &World, op: &Operation, tool: &Tool) -> Option<String> {
    let setup = op.setup.as_deref();
    let mut hold = FeedHold::of(world, setup);
    if op.spindle_rpm.is_some() {
        hold = hold.at_a_stated_speed();
    }
    let (material, document) = (crate::stock_material::in_force(world, setup), crate::cutting::material_of(world));
    // From the start values of the kind: what the tool does not give stays one.
    let start = super::seed_params(op.params.kind().ordinal());
    let mut base = op.params.clone();
    for n in [Number::Feed, Number::Plunge] {
        origins::put(&mut base, n, &start);
    }
    // At a stated speed: the feed per tooth of the tool at that speed.
    let ratio = op.spindle_rpm.map(|s| s / crate::cutting_rows::rpm_in(world, setup, tool)).filter(|k| k.is_finite() && *k > 0.0);
    let with = |h: FeedHold| {
        let mut q = origins::given(&base, tool, material, document, if ratio.is_some() { FeedHold::default() } else { h });
        if let Some(k) = ratio {
            origins::scale_feeds(&mut q, k);
            h.axes(&mut q);
        }
        q
    };
    let mut none = base.clone();
    if let Some(f) = crate::cutting::feed_mut(&mut none) {
        *f = 0.0;
    }
    let none = origins::given(&none, tool, material, document, FeedHold::default());
    let whose = if origins::number(&none, Number::Feed) == Some(0.0) { "start " } else { "tool " };
    let (free, slower, held) = (with(FeedHold::default()), with(hold.speed_only()), with(hold));
    let u = units::of(world);
    let unit = match u {
        Unit::Millimeters => "mm/min",
        Unit::Inches => "in/min",
    };
    let f = |v: f64| units::feed(v, u);
    let differ = |a: f64, b: f64| (a - b).abs() > 1e-6;
    let mut said = Vec::new();
    for (n, name) in [(Number::Feed, "feed"), (Number::Plunge, "plunge feed")] {
        if n == Number::Plunge && matches!(op.params, OpParams::Drill { .. } | OpParams::Thread { .. }) {
            continue;
        }
        let of = |p: &OpParams| origins::number(p, n);
        let (Some(now), Some(free), Some(slower), Some(held)) = (of(&op.params), of(&free), of(&slower), of(&held)) else { continue };
        if differ(now, held) || op.origins.of(n) != Origin::Given {
            continue;
        }
        if differ(free, slower) {
            if n == Number::Feed
                && let Some(top) = hold.spindle
            {
                let rpm = crate::cutting_rows::rpm_in(world, setup, tool);
                said.push(format!("tool speed {rpm:.0} rpm is above the machine's {top:.0}"));
            }
            said.push(format!("{name} {} -> {} {unit} (chip load kept)", f(free), f(slower)));
        }
        if differ(slower, held) {
            said.push(format!("{whose}{name} {} {unit} held to the machine's {}", f(slower), f(held)));
        }
    }
    (!said.is_empty()).then(|| said.join("; "))
}

/// A feed of `op` that is more per tooth than `tool` states for this material:
/// "0.188 mm/tooth, EM-0600-4FL states 0.047". A note: a typed feed keeps its
/// feed per tooth with another tool, and only a chip table judges it, which
/// needs a stated material. `None` where the tool states no feed or speed.
#[must_use]
pub fn above_tool(world: &World, op: &Operation, tool: &Tool) -> Option<String> {
    use crate::posting::{feed_depends_on_spindle, posted_rpm_in, spins_spindle};
    if !spins_spindle(tool.kind) || tool.turning.is_some() || feed_depends_on_spindle(&op.params, Some(tool.kind)) {
        return None;
    }
    let setup = op.setup.as_deref();
    let usable = |v: f64| (v.is_finite() && v > 0.0).then_some(v);
    let drill = matches!(op.params, OpParams::Drill { .. });
    // The feed that the program runs: a drill feeds down.
    let main = |p: &OpParams| crate::cutting_hole::hole_feed(p).or_else(|| crate::cutting::feed_of(p)).and_then(usable);
    let mut bare = op.params.clone();
    for n in [Number::Feed, Number::Plunge] {
        origins::zero(&mut bare, n);
    }
    let (material, document) = (crate::stock_material::in_force(world, setup), crate::cutting::material_of(world));
    let own = main(&origins::given(&bare, tool, material, document, FeedHold::default()))?;
    let own_rpm = usable(crate::cutting_rows::rpm_in(world, setup, tool))?;
    let (now, rpm) = (main(&op.params)?, usable(posted_rpm_in(world, op, tool))?);
    let (edges, per) = match tool.flutes {
        Some(z) if z > 0 && !drill => (f64::from(z), "tooth"),
        _ => (1.0, "rev"),
    };
    let u = units::of(world);
    let words = |v: f64| units::len(v, u, 3);
    let (has, states) = (now / (rpm * edges), own / (own_rpm * edges));
    // What reads the same is the rounding of a whole feed.
    (has > states && words(has) != words(states)).then(|| format!("{} {}/{per}, {} states {}", words(has), u.suffix(), op.tool, words(states)))
}
