//! The feeds that a tool gives to an operation, held to the machine of its
//! setup: a number that nobody typed is never one that the post refuses.
//!
//! - A speed of the tool above the spindle maximum gives the feed that keeps
//!   the chip load at the maximum, as a catalog tool that is added to the
//!   document (`AddTool::clamp_to_spindle`, #6537). The speed itself is the
//!   tool's: the machine check of the post still names one that is too high.
//! - A cutting feed is held to X and Y, or to the slowest of X, Y and Z where
//!   the cut can drive Z (#6981, #8535); a plunge feed is held to Z.
//! - A hole cycle feeds down, so both of its feeds are held to Z.
//!
//! A limit that the machine does not state holds nothing. A typed number is
//! held at a change of the tool, the material or the machine, not when it is
//! typed: the post names that one. [`words`] says what was held, for the operation page, and
//! [`above_tool`] says a feed per tooth over the one that the tool states.
//!
//! Provenance: our own law; F = fz z n of any machining handbook.

use std::borrow::Cow;

use flecs_ecs::prelude::World;

use super::OpParams;
use super::numbers::{self, Cut};
use super::origins::{self, Number, Origin};
use crate::cutting_limits::{follows_slopes, is_tilted, judged_machine};
use crate::schema::Operation;
use crate::tools::Tool;
use crate::units::{self, Unit};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FeedHold {
    /// The largest and the smallest speed of the spindle.
    pub(super) spindle: Option<f64>,
    pub(super) slowest: Option<f64>,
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
            slowest: m.spindle_min.filter(|v| v.is_finite() && *v > 0.0).map(f64::ceil),
            plane: whole(m.feed_ceiling([1.0, 1.0, 0.0])),
            driven: whole(m.feed_ceiling([1.0, 1.0, 1.0])),
            down: whole(m.feed_ceiling([0.0, 0.0, 1.0])),
        })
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
            let slower = crate::commands::tool::clamp::held_feed((*rpm, *feed), top);
            if over(*rpm) && slower.is_finite() && slower > 0.0 {
                (*rpm, *feed) = (top, slower);
            }
        }
        Cow::Owned(held)
    }

    /// The largest feed of `p` across and down.
    pub(super) fn tops(self, p: &OpParams) -> (Option<f64>, Option<f64>) {
        let across = match p {
            OpParams::Drill { .. } if !is_tilted(p) => self.down,
            _ if is_tilted(p) || follows_slopes(p) => self.driven,
            _ => self.plane,
        };
        (across, if is_tilted(p) { self.driven } else { self.down })
    }

    /// The largest feed of `p` by the name of its row.
    pub(super) fn top_of(self, p: &OpParams, what: &str) -> Option<f64> {
        let (across, down) = self.tops(p);
        match what {
            "plunge feed" | "entry plunge feed" => down,
            // A ramp goes across and down.
            "ramp entry feed" => across.into_iter().chain(down).reduce(f64::min),
            _ => across,
        }
    }

    /// Hold the cutting and the plunge feed to the axes that they drive.
    pub(crate) fn axes(self, p: &mut OpParams) {
        let (across, down) = self.tops(p);
        for (n, top) in [(Number::Feed, across), (Number::Plunge, down)] {
            if let (Some(v), Some(top)) = (origins::number(p, n), top)
                && v > top
            {
                origins::set(p, n, top);
            }
        }
    }
}

/// What the machine held of the feeds that `tool` gives to `op`, while those
/// numbers stand and nobody typed them: "tool feed 3000 mm/min held to the
/// machine's 2000"; and each typed number that a change took down: "typed feed 500,
/// held at 258 mm/min since ...". `None` where nothing was held.
#[must_use]
pub fn words(world: &World, op: &Operation, tool: &Tool) -> Option<String> {
    let setup = op.setup.as_deref();
    let cut = Cut::of(world, setup, &op.tool, tool);
    let with = |hold: FeedHold| numbers::own(&op.params, op.spindle_rpm, &Cut { hold, ..cut });
    let hold = if op.spindle_rpm.is_some() { FeedHold { spindle: None, ..cut.hold } } else { cut.hold };
    let whose = if cut.states_a_feed(&op.params) { "tool " } else { "start " };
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
    // A typed number that a change took down: it does not come back by itself.
    let held = |what: &str, was: String, now: String| format!("typed {what} {was}, held at {now} since the tool, the material or a limit changed: type it again to raise it");
    if let (Some(i), Some(now)) = (op.origins.intent(super::intents::SPEED), op.spindle_rpm)
        && now < i.typed - 0.5
    {
        said.push(held("speed", format!("{:.0}", i.typed), format!("{now:.0} rpm")));
    }
    for (what, now) in super::intents::typed_feeds(op, &cut) {
        if let Some(i) = op.origins.intent(&numbers::key(what)).filter(|i| now < i.typed - 1e-6) {
            said.push(held(what, f(i.typed), format!("{} {unit}", f(now))));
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
    let cut = Cut { hold: FeedHold::default(), ..Cut::of(world, setup, &op.tool, tool) };
    if !cut.states_a_feed(&op.params) {
        return None;
    }
    let own = main(&numbers::own(&op.params, None, &cut))?;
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
