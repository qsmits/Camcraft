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
    /// The largest speed of the spindle.
    pub(crate) spindle: Option<f64>,
    /// The lowest speed of the spindle.
    pub(crate) least: Option<f64>,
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
            least: m.spindle_min.filter(|v| v.is_finite() && *v > 0.0).map(f64::ceil),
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
        let Some(top) = self.spindle.filter(|_| !super::chip_limit::of_a_lathe(tool.kind) && crate::posting::spins_spindle(tool.kind)) else {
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
    pub(crate) fn top_of(self, p: &OpParams, what: &str) -> Option<f64> {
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
        for (n, top) in [(Number::Feed, across), (Number::Plunge, down), (Number::Return, across)] {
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
/// machine's 2000"; and what the tool gives more ([`gives_more`]).
#[must_use]
pub fn words(world: &World, op: &Operation, tool: &Tool) -> Option<String> {
    let setup = op.setup.as_deref();
    let cut = Cut::of_op(world, op, &op.tool, tool);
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
        if op.origins.of(n) != Origin::Given {
            continue;
        }
        // It is not the one that the tool gives here: no change by itself raises it.
        if differ(now, held) {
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
        // A plunge feed that only went down with the cutting feed is not the machine's.
        if differ(slower, held) && (n == Number::Feed || cut.hold.tops(&op.params).1.is_some_and(|top| !differ(held, top))) {
            said.push(format!("{whose}{name} {} {unit} held to the machine's {}", f(slower), f(held)));
        }
    }
    said.extend(gives_more(world, op, &cut, u));
    (!said.is_empty()).then(|| said.join("; "))
}

/// How the words of [`gives_more`] start.
pub(crate) const MORE: &str = "the tool gives ";

/// The speed and the feeds that the tool of `cut` gives there and that are higher than those
/// of `op`: no change by itself raises them. "the tool gives 5800 rpm, feed 3000 mm/min (type
/// it or use the suggestion)"; without the suggestion where that raises none of them. `None`
/// where the operation has them.
#[must_use]
pub(crate) fn gives_more(world: &World, op: &Operation, cut: &Cut<'_>, u: Unit) -> Option<String> {
    if !crate::posting::spins_spindle(cut.tool.kind) || crate::posting::feed_depends_on_spindle(&op.params, Some(cut.tool.kind)) {
        return None;
    }
    // The general speed of a shipped tool is none for a material that it has no values for.
    let suggested_start = op.spindle_rpm.is_some() && super::shipped_start::row_for(&op.params, cut).is_some();
    let faster = cut.speed(None).filter(|_| !suggested_start).filter(|its| op.spindle_rpm.is_some_and(|now| *its >= now + 1.0));
    let mut list: Vec<String> = faster.iter().map(|its| format!("{its:.0} rpm")).collect();
    // A speed and the feeds beside it are one pair: those of the tool at that speed.
    let its = numbers::own(&op.params, op.spindle_rpm.filter(|_| faster.is_none()), cut);
    let holes = matches!(op.params, OpParams::Drill { .. } | OpParams::Thread { .. });
    let mut slower = None;
    for (n, name) in [(Number::Feed, "feed"), (Number::Plunge, "plunge feed")] {
        let (Some(now), Some(its)) = (origins::number(&op.params, n), origins::number(&its, n)) else { continue };
        if its >= now + 1.0 && !(holes && n == Number::Plunge) && cut.states_a_feed(&op.params) {
            slower = slower.or((n == Number::Feed).then_some(now));
            list.push(format!("{name} {}", units::feed(its, u)));
        }
    }
    if list.is_empty() {
        return None;
    }
    // Only the material of the suggestion is needed here, so a change that is not made yet
    // reads it for the material that it brings.
    let suggested = cut.material.and_then(|m| crate::cutting::suggest_for(world, op, cut.tool, m).ok()).map(|s| crate::cutting_hole::held_to_tool(world, op, cut.tool, s));
    let raises = suggested.is_some_and(|s| {
        slower.is_some_and(|now| s.feed >= now + 1.0) || faster.is_some() && op.spindle_rpm.is_some_and(|now| s.rpm >= now + 1.0)
    });
    let how = if raises { "type it or use the suggestion" } else { "type it" };
    let unit = if list.last().is_some_and(|w| w.ends_with("rpm")) { String::new() } else { format!(" {}", u.feed_suffix()) };
    Some(format!("{MORE}{}{unit} ({how})", list.join(", ")))
}

/// [`gives_more`] of each operation that `asked` picks by its name and itself, for the answer
/// to an agent: "Op: the tool gives ...".
#[must_use]
pub(crate) fn left_behind(world: &World, asked: impl Fn(&str, &Operation) -> bool) -> Vec<String> {
    let of = |(name, e): (String, _)| {
        let op = crate::model::operation_of(world, &e).filter(|op| asked(&name, op))?;
        let tool = crate::tool_change::tool_named(world, &op.tool)?;
        Some(format!("{name}: {}", gives_more(world, &op, &Cut::of_op(world, &op, &op.tool, &tool), units::of(world))?))
    };
    crate::model::named_entities(world).into_iter().filter_map(of).collect()
}

/// A feed of `op` that is more per tooth than `tool` states for this material:
/// "0.188 mm/tooth, EM-0600-4FL states 0.047". A note: a typed feed keeps its
/// feed per tooth with another tool, and only a chip table judges it, which
/// needs a stated material. `None` where the tool states no feed or speed.
#[must_use]
pub fn above_tool(world: &World, op: &Operation, tool: &Tool) -> Option<String> {
    use crate::posting::{feed_depends_on_spindle, posted_rpm_in, spins_spindle};
    if !spins_spindle(tool.kind) || super::chip_limit::of_a_lathe(tool.kind) || feed_depends_on_spindle(&op.params, Some(tool.kind)) {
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
