//! The numbers of the open operation page, worked out anew each time from the operation as
//! it is stored, from what the user typed on the page, and from the document of now (the
//! tools, their rows, the machine). Nothing of an earlier result is kept, so the first tool
//! gives back what the document has, and no try counts from another one.
//!
//! A number that the user did not type follows the tool that is on the page and the speed
//! that he typed: he sees it before he applies it.
//!
//! Provenance: our own law over `operation::landing`.

use std::collections::BTreeMap;

use flecs_ecs::prelude::World;

use super::{Changed, fit_steps, line, said, tool_named};
use crate::operation::OpParams;
use crate::operation::numbers::{self, Cut, SPEED, Stood};
use crate::operation::cut_feeds::hold_to_share;
use crate::operation::origins::{self, Number, NumberOrigins, Origin};
use crate::schema::Operation;
use crate::tools::Tool;

/// The page as it was when the user gave a number: the number, and what stood beside it.
#[derive(Clone, Debug, PartialEq)]
struct Given {
    params: OpParams,
    spindle_rpm: Option<f64>,
    tool: String,
}

/// The numbers that the user gave on the page, by their names in the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Typed(BTreeMap<String, Given>);

/// The numbers of an operation: its parameters, its own speed and its tool.
#[derive(Clone, Copy)]
pub struct Numbers<'a> {
    pub params: &'a OpParams,
    pub spindle_rpm: Option<f64>,
    pub tool: &'a str,
}

impl Typed {
    /// The user gave the number `what`: it is the one of `page`. It is no edit where the
    /// operation, `stored` with its marks, has that number as a typed one beside the same
    /// tool and speed.
    pub fn give(&mut self, what: &str, page: Numbers<'_>, stored: Numbers<'_>, marks: &NumberOrigins) {
        // The one feed of a drill is written to both of its numbers.
        let drill = matches!(page.params, OpParams::Drill { .. }) && matches!(what, "feed" | "plunge_feed");
        let one = [what];
        let names: &[&str] = if drill { &["feed", "plunge_feed"] } else { &one };
        for what in names {
            let beside = page.tool == stored.tool && page.spindle_rpm == stored.spindle_rpm;
            let stands = if *what == SPEED { !marks.held_speed } else { !marks.gives(what) && !origins::differing(stored.params, page.params).iter().any(|w| w == what) };
            if beside && stands {
                self.0.remove(*what);
            } else {
                self.0.insert((*what).to_owned(), Given { params: page.params.clone(), spindle_rpm: page.spindle_rpm, tool: page.tool.to_owned() });
            }
        }
    }

    /// What the user gave in `what` is dropped.
    pub fn forget(&mut self, what: &str) {
        self.0.remove(what);
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

/// `page`, the draft of the operation `stored`, with its numbers for its tool and for the
/// document of now.
#[must_use]
pub fn on_page(world: &World, stored: &Operation, typed: &Typed, page: &Operation) -> Changed {
    // The marks that the numbers bear out: the others of the file prove nothing.
    let stored = &Operation { origins: stored_marks(world, stored), ..stored.clone() };
    let mut op = Operation { spindle_rpm: stored.spindle_rpm, origins: stored.origins.clone(), ..page.clone() };
    origins::copy(&mut op.params, &stored.params, None);
    op.origins.held_speed &= page.tool == stored.tool;
    for (what, given) in &typed.0 {
        origins::copy(&mut op.params, &given.params, Some(std::slice::from_ref(what)));
        op.origins.state(what);
    }
    let speed = typed.0.get(SPEED);
    let other_tool = page.tool != stored.tool;
    // Under a typed cutting feed the feeds that are made from it follow. The tool of a Drill
    // and of a Thread states each of theirs.
    let typed_feed = typed.0.contains_key(Number::Feed.name()) && !matches!(op.params, OpParams::Drill { .. } | OpParams::Thread { .. });
    let follows = other_tool || speed.is_some() || typed_feed;
    let new = tool_named(world, &page.tool).filter(|_| follows || typed.0.values().any(|g| g.tool != page.tool));
    let Some(new) = new else {
        return Changed { params: op.params, spindle_rpm: speed.map_or(stored.spindle_rpm, |g| g.spindle_rpm), origins: op.origins, kept: None };
    };
    let to = Cut::of_op(world, stored, &page.tool, &new);
    // The tools as they are now, also one that a number was typed on.
    let names = typed.0.values().map(|g| g.tool.as_str()).chain([stored.tool.as_str()]);
    let tools: BTreeMap<&str, Tool> = names.filter_map(|name| Some((name, tool_named(world, name)?))).collect();
    let on = |name: &str| tools.get(name).unwrap_or(&new);
    // What stood beside the number `what`: the operation as it is stored, or the page then.
    let beside = |what: &str| typed.0.get(what).map_or((stored.tool.as_str(), stored.spindle_rpm), |g| (g.tool.as_str(), g.spindle_rpm));
    let (from, rpm) = beside(SPEED);
    // A speed that is one of a tool gives way to that of the tool on the page.
    let rpm = rpm.filter(|_| speed.is_some() || !other_tool || !stored.origins.held_speed);
    let moved = rpm.filter(|_| from != page.tool).and_then(|rpm| numbers::speed_on(rpm, on(from).diameter, &to, &op.origins));
    let spindle = moved.as_ref().map_or(rpm, |m| Some(m.now)).filter(|_| crate::posting::spins_spindle(new.kind));
    // Nobody typed a speed: that of the suggestion, where the tool on the page has no values.
    let nobodys = if speed.is_some() { spindle.is_none() } else { other_tool && spindle.is_none() };
    // A feed that was typed beside it leaves it.
    let main = if matches!(op.params, OpParams::Drill { .. }) { Number::Plunge } else { Number::Feed };
    let beside_it = stored.origins.held_speed || typed.0.get(main.name()).is_some_and(|g| g.spindle_rpm.is_some());
    let suggested = nobodys.then(|| numbers::suggested_speed(&op, &to, beside_it)).flatten();
    let spindle = suggested.or(spindle);
    op.origins.held_speed |= suggested.is_some();
    let typed_on = |n: Number| Some(beside(n.name()).0).filter(|name| *name != page.tool).map(on);
    let its = numbers::own(&op.params, None, &to);
    let gave_way = fit_steps(&mut op, &typed_on, &to, &its, crate::units::of(world));
    let stood = |what: &str| {
        let (name, rpm) = beside(&numbers::key(what));
        // A number that was typed for just this tool and this speed stands as it is, also
        // over a limit: the post names it.
        (name != page.tool || rpm != spindle).then(|| {
            let rpm = rpm.or_else(|| Cut::of_op(world, stored, name, on(name)).tool_speed());
            Stood { rpm, tool: on(name), away: name != page.tool }
        })
    };
    let mut out = numbers::at(&op, spindle, &to, (follows, other_tool), &stood);
    if let Some(m) = &moved {
        m.keep(&mut out.origins, new.diameter);
    }
    out.speed = moved;
    hold_to_share(&mut out.params, |n| op.origins.of(n) == Origin::Given);
    // #9631: the start value of a turning feed goes down to that of the other insert.
    if other_tool && let Some(mut params) = crate::turn_feed::on_change(&out.params, spindle, (on(&stored.tool), to.material), (&new, to.material)) {
        let his: Vec<String> = typed.0.keys().cloned().collect();
        origins::copy(&mut params, &out.params, Some(&his));
        out.params = params;
    }
    let kept = if other_tool { line(&said(world, stored, &out, &to, gave_way)) } else { None };
    Changed { params: out.params, spindle_rpm: out.spindle_rpm, origins: out.origins, kept }
}

/// The marks of the operation, without those that its numbers do not bear out: for the page
/// too, a mark of the file proves nothing by itself.
#[must_use]
pub fn stored_marks(world: &World, stored: &Operation) -> NumberOrigins {
    let Some(tool) = tool_named(world, &stored.tool) else { return stored.origins.clone() };
    numbers::proven(stored, &Cut::of_op(world, stored, &stored.tool, &tool))
}

impl Numbers<'_> {
    /// Has the operation `now` other numbers? For a page whose operation was changed beside it.
    #[must_use]
    pub fn differ(&self, now: &Operation) -> bool {
        self.spindle_rpm != now.spindle_rpm || self.tool != now.tool || !origins::differing(self.params, &now.params).is_empty()
    }
}
