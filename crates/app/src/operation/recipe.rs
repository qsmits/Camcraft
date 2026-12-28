//! Which values an operation runs for the material of its stock, in words: the quiet line of
//! its page, and the warning where its tool has none for that material. The one answer for
//! the page, Issues and an agent.
//!
//! Provenance: our own words over our own rules (`numbers`, `shipped_start`).

use flecs_ecs::prelude::World;

use super::numbers::Cut;
use super::origins::Origin;
use super::{OpParams, cut_feeds, shipped_start};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::units::{self, Unit};
use crate::{cutting, cutting_hole, cutting_rows, posting};

/// Where the values come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum From {
    /// The stock states no material.
    NoMaterial,
    Tool,
    Suggestion,
    /// The tool has none for the material: its general values.
    Missing,
}

/// Has a tool of this kind values for each material, in an operation like `p`?
fn speaks(p: &OpParams, tool: &Tool) -> bool {
    let hole = matches!(p, OpParams::Drill { .. });
    (hole && cutting_hole::tabulated(tool.kind) || cutting::tabulated(tool.kind) && (hole || cutting::feed_of(p).is_some()))
        && !matches!(p, OpParams::Thread { .. })
        && !posting::feed_depends_on_spindle(p, Some(tool.kind))
}

fn read(op: &Operation, cut: &Cut<'_>) -> Option<(From, Option<WorkMaterial>)> {
    if !speaks(&op.params, cut.tool) {
        return None;
    }
    let Some(m) = cut.material else { return Some((From::NoMaterial, None)) };
    let has = cutting_rows::row_in(cut.tool, Some(m)).is_some_and(|r| r.material.is_some());
    let from = if has {
        From::Tool
    } else if shipped_start::runs(op, cut) {
        From::Suggestion
    } else {
        From::Missing
    };
    Some((from, Some(m)))
}

/// The numbers of `op` that the user typed: "speed and feed", or one of them. A number that a
/// file does not say who gave is none of his.
fn typed(op: &Operation) -> Option<&'static str> {
    let speed = op.spindle_rpm.is_some() && !op.origins.held_speed;
    let feed = op.origins.of(shipped_start::main_number(&op.params)) == Origin::Typed;
    match (speed, feed) {
        (true, true) => Some("speed and feed"),
        (true, false) => Some("speed"),
        (false, true) => Some("feed"),
        (false, false) => None,
    }
}

/// "Mild steel \u{b7} values from the tool", "Mild steel \u{b7} speed typed by you" or "Mild steel
/// \u{b7} suggested values". The
/// material alone for a kind of tool that has no values for each material.
#[must_use]
pub fn line(world: &World, op: &Operation, tool: &Tool) -> Option<String> {
    let cut = Cut::of_op(world, op, &op.tool, tool);
    let label = cut.material.map_or("The stock has no material", WorkMaterial::label);
    // A lathe, a torch, a tap: their values are not kept for each material in this way.
    let Some((from, _)) = read(op, &cut) else { return Some(label.to_owned()) };
    if let Some(what) = typed(op) {
        return Some(format!("{label} \u{b7} {what} typed by you"));
    }
    // A project of before does not say who gave its feed.
    let words = match from {
        _ if !shipped_start::feed_is_its(op) => "values of the project file",
        From::Tool => "values from the tool",
        From::Suggestion => "suggested values",
        From::NoMaterial | From::Missing => "general values of the tool",
    };
    Some(format!("{label} \u{b7} {words}"))
}

/// What the user can do where his tool has no values for the material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remedy {
    /// The operation runs the suggestion: it can go in the tool, for each operation.
    SaveInTool,
    UseSuggestion,
    /// There is no suggestion: the tool does not say what the table needs.
    OpenTool,
}

/// The tool of an operation has no values for the material of the stock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    /// "My mill 10 has no values for mild steel", the same for each operation of the tool.
    pub head: String,
    /// "It runs its general values: S5800 F2320. Suggested: S5889 F1413."
    pub rest: String,
    pub remedy: Remedy,
}

impl Missing {
    /// "My mill 10 has no values for mild steel. It runs its general values: S5800 F2320. ..."
    #[must_use]
    pub fn text(&self) -> String {
        format!("{}. {}", self.head, self.rest)
    }
}

/// "S1500 F120".
fn pair(rpm: f64, feed: f64, u: Unit) -> String {
    format!("S{rpm:.0} F{}", units::feed(feed, u))
}

/// The warning where the tool of `op` has no values for the material of the stock, also where
/// the user typed the speed and the feed.
#[must_use]
pub fn missing(world: &World, op: &Operation, tool: &Tool) -> Option<Missing> {
    let cut = Cut::of_op(world, op, &op.tool, tool);
    let (from, material) = read(op, &cut)?;
    let material = material.filter(|_| matches!(from, From::Suggestion | From::Missing))?;
    let u = units::of(world);
    let main = cut_feeds::main_feed(&op.params);
    let feed = cut_feeds::feeds(&op.params).into_iter().find(|(what, _)| *what == main)?.1;
    let rpm = posting::posted_rpm_in(world, op, tool);
    let runs = pair(rpm, feed, u);
    let head = format!("{} has no values for {}", op.tool, material.label().to_lowercase());
    if from == From::Suggestion {
        return Some(Missing { head, rest: format!("The suggestion runs: {runs}."), remedy: Remedy::SaveInTool });
    }
    let runs = match typed(op) {
        Some("speed and feed") => format!("You typed {runs}."),
        None if op.spindle_rpm.is_none() && shipped_start::feed_is_its(op) => format!("It runs its general values: {runs}."),
        _ => format!("It runs {runs}."),
    };
    match cutting::suggest_for(world, op, tool, material).map(|s| cutting_hole::held_to_tool(world, op, tool, s)) {
        Ok(s) if s.rpm == rpm && s.feed == feed => Some(Missing { head, rest: format!("{runs} That is the suggestion."), remedy: Remedy::SaveInTool }),
        Ok(s) => Some(Missing { head, rest: format!("{runs} Suggested: {}.", pair(s.rpm, s.feed, u)), remedy: Remedy::UseSuggestion }),
        Err(why) => {
            let why = if tool.tool_material.is_none() {
                "the tool does not say HSS or carbide".to_owned()
            } else if tool.flutes.is_none() {
                "the tool does not say how many flutes it has".to_owned()
            } else {
                why
            };
            Some(Missing { head: format!("{head}, and there is no suggestion: {why}"), rest: runs, remedy: Remedy::OpenTool })
        }
    }
}
