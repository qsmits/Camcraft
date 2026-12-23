//! Edits of an operation's numbers that no user typed: its tool or its
//! material moved them (`operation::origins`).
//! Provenance: our own commands.

use flecs_ecs::prelude::World;

use super::EditOperationParams;
use crate::commands::CommandError;
use crate::operation::OpParams;
use crate::operation::origins::{self, Number, Origin};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::units::{self, Unit};
use crate::cutting_law::{self, At};
use crate::{chip_pair, posting};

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
    let was = At::under(world, op, tool.clone(), prev, crate::cutting::material_of(world));
    let at = At::under(world, op, running.clone(), next, document);
    if was.same_as(&at) {
        return Ok((None, None)); // the document's material, under a stock with its own
    }
    let synced = posting::feed_depends_on_spindle(&op.params, Some(tool.kind));
    let typed = at.typed_rpm.filter(|r| r.is_finite() && *r > 0.0 && !synced);
    let f = cutting_law::settle(&op.params, op.origins, Some(&was), &at);
    let u = crate::units::of(world);
    let after = Operation { params: f.params, spindle_rpm: f.spindle_rpm, origins: f.origins, ..op.clone() };
    let mut said: Vec<String> = origins::unclear_line(&f.unclear, u).into_iter().collect();
    if prev != next {
        said.extend(speed_words(op, &after, &at, typed, u));
    }
    let line = (!said.is_empty()).then(|| (name.to_owned(), said.join(" \u{b7} ")));
    if after.params == op.params && after.spindle_rpm == op.spindle_rpm {
        return Ok((None, line));
    }
    let mut edit = EditOperationParams::new(world, name, after.params)?;
    (edit.next.origins, edit.next.spindle_rpm) = (after.origins, after.spindle_rpm);
    Ok((Some(edit), line))
}

/// What a typed speed or a typed feed does with the other one of the pair in
/// the new material: "S1500 kept: 0.050 mm/tooth of Aluminium 6061, F300", and a
/// chip load over the table.
fn speed_words(op: &Operation, after: &Operation, at: &At, typed: Option<f64>, u: Unit) -> Option<String> {
    let (tool, material) = (&at.tool, at.material);
    let main = if matches!(op.params, OpParams::Drill { .. }) { Number::Plunge } else { Number::Feed };
    let feed = origins::number(&after.params, main)?;
    let rpm = typed.or_else(|| at.auto_rpm())?;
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
    if typed.is_none()
        && let Some(from) = at.suggestion_words()
    {
        return Some(over.into_iter().fold(format!("S{rpm:.0} {f} {from}"), |w, o| format!("{w}, {o}")));
    }
    let stated = typed.is_some() || [Number::Feed, Number::Plunge].iter().any(|n| after.origins.of(*n) == Origin::Typed);
    over.filter(|_| stated).map(|o| format!("{f} kept at S{rpm:.0}: {o}"))
}

impl EditOperationParams {
    /// The operation takes the feed of its tool's row: `tool` is the tool as
    /// the same step writes it. Only the feed that the suggestion shows was
    /// accepted (a drill's is the one that its cycle posts). A plunge feed that
    /// the user typed is a limit: it stays typed, also where the suggestion
    /// holds it lower.
    pub(in crate::commands) fn with_row_of(world: &World, name: &str, params: OpParams, tool: &Tool) -> Result<Self, CommandError> {
        let mut edit = Self::new(world, name, params)?;
        edit.next.origins.set(Number::Feed, Origin::Given);
        let plunge = edit.prev.origins.of(Number::Plunge);
        edit.next.origins.set(Number::Plunge, if matches!(edit.next.params, OpParams::Drill { .. }) { Origin::Given } else { plunge });
        let (was, at) = (At::of(world, &edit.prev), At::with(world, &edit.next, tool.clone()));
        edit.next = cutting_law::settled_at(&edit.next, was.as_ref(), &at);
        Ok(edit)
    }

    pub(in crate::commands) fn params(&self) -> &OpParams {
        &self.next.params
    }

    /// Does this edit change a number of the operation?
    pub(in crate::commands) fn moves(&self) -> bool {
        self.next.params != self.prev.params || self.next.spindle_rpm != self.prev.spindle_rpm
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
