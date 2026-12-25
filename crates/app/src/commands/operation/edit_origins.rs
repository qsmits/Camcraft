//! Edits of an operation's numbers that no user typed: its tool or its
//! material moved them (`operation::origins`).
//! Provenance: our own commands.

use flecs_ecs::prelude::World;

use super::EditOperationParams;
use crate::commands::CommandError;
use crate::operation::OpParams;
use crate::operation::origins::{self, Number, Origin, TypedSpeed};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::units::{self, Unit};
use crate::{chip_pair, cutting_rows, posting};

/// An operation's name, and the words on what it kept.
pub(in crate::commands) type Kept = (String, String);

/// The material of operation `name` goes from `prev` to `next`: its edit,
/// where a number moves, and the words on what it kept. A typed speed stays,
/// and the feeds that nobody typed are the new row's per tooth at that speed.
/// `running` is the tool as it runs after the change.
pub(in crate::commands) fn follow_material(
    world: &World,
    name: &str,
    op: &Operation,
    (tool, prev): (&Tool, Option<WorkMaterial>),
    (running, next): (&Tool, Option<WorkMaterial>),
    document: Option<WorkMaterial>,
) -> Result<(Option<EditOperationParams>, Option<Kept>), CommandError> {
    let row_rpm = |t: &Tool, m| cutting_rows::row_in(t, m).map(|r| r.rpm).into_iter().chain([t.rpm]).find(|r| r.is_finite() && *r > 0.0);
    let (was, now) = (row_rpm(tool, prev), row_rpm(running, next));
    let synced = posting::feed_depends_on_spindle(&op.params, Some(tool.kind));
    let typed = op.spindle_rpm.filter(|r| r.is_finite() && *r > 0.0 && !synced);
    let speed = typed.zip(was.zip(now)).map(|(s, (was, now))| TypedSpeed { before: s / was, now: s / now });
    let f = origins::follow(&op.params, op.origins, Some((tool, prev)), (running, next), document, speed, crate::operation::feed_hold::FeedHold::of(world, op.setup.as_deref()));
    let u = crate::units::of(world);
    let after = Operation { params: f.params, origins: f.origins, ..op.clone() };
    let mut said: Vec<String> = origins::unclear_line(&f.unclear, u).into_iter().collect();
    if prev != next {
        said.extend(speed_words(op, &after, running, next, typed, now, u));
    }
    let line = (!said.is_empty()).then(|| (name.to_owned(), said.join(" \u{b7} ")));
    if after.params == op.params {
        return Ok((None, line));
    }
    let mut edit = EditOperationParams::new(world, name, after.params)?;
    edit.next.origins = after.origins;
    Ok((Some(edit), line))
}

/// What a typed speed or a typed feed does with the other one of the pair in
/// the new material: "S1500 kept: 0.050 mm/tooth of Aluminium 6061, F300", and a
/// chip load over the table.
fn speed_words(op: &Operation, after: &Operation, tool: &Tool, material: Option<WorkMaterial>, typed: Option<f64>, row: Option<f64>, u: Unit) -> Option<String> {
    let main = if matches!(op.params, OpParams::Drill { .. }) { Number::Plunge } else { Number::Feed };
    let feed = origins::number(&after.params, main)?;
    let rpm = typed.or(row)?;
    let table = material.map_or("general", WorkMaterial::label);
    let over = chip_pair::factor_in(material, after, tool, rpm).map(|x| format!("chip load x{x:.2} of the {table} table"));
    let f = format!("F{}", units::feed(feed, u));
    if typed.is_some() && origins::number(&op.params, main) != Some(feed) {
        let (z, per) = match tool.flutes {
            Some(z) if z > 0 && main == Number::Feed => (f64::from(z), "tooth"),
            _ => (1.0, "rev"),
        };
        let words = format!("S{rpm:.0} kept: {} {}/{per} of {table}, {f}", units::len(feed / (rpm * z), u, 3), u.suffix());
        return Some(over.into_iter().fold(words, |w, o| format!("{w}, {o}")));
    }
    let stated = typed.is_some() || [Number::Feed, Number::Plunge].iter().any(|n| after.origins.of(*n) == Origin::Typed);
    over.filter(|_| stated).map(|o| format!("{f} kept at S{rpm:.0}: {o}"))
}

impl EditOperationParams {
    /// The numbers that this edit moves are the tool's, not typed.
    pub(in crate::commands) fn by_tool(mut self) -> Self {
        self.next.origins = self.prev.origins.moved(&self.prev.params, &self.next.params, Origin::Given);
        self
    }
}

/// " - cutting data seeded on 2 operation(s) - Op1: F1200 kept, ...".
pub(in crate::commands) fn said(seeded: &str, kept: &[Kept]) -> String {
    let mut out = if seeded.is_empty() { String::new() } else { format!(" - cutting data seeded on {seeded}") };
    if !kept.is_empty() {
        out.push_str(" - ");
        out.push_str(&kept.iter().map(|(name, words)| format!("{name}: {words}")).collect::<Vec<_>>().join("; "));
    }
    out
}
