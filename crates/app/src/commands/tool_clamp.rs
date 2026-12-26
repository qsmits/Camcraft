//! #6537: a catalog tool whose rpm is above the mounted machine's spindle
//! limit enters the document at that limit, with its feed scaled by the
//! same ratio (the chip load stays), and the clamp is stated. A speed the
//! user typed is never touched here: it stays above the limit and the
//! machine check still holds the post.
//! Provenance: our own rule; rpm and feed follow chip load = feed / (rpm x
//! flutes), a public machining formula (machine-tool handbooks).

use flecs_ecs::prelude::World;

use super::AddTool;
use camcraft_tools::cutting_rows;

use crate::tools::{Tool, WorkMaterial};
use crate::units::{self, Unit};

/// The feed that keeps the chip load of the `stated` pair (rpm, mm/min) at the
/// lower speed `top`. The one place that lowers a feed with its
/// speed: a shipped or a saved tool that is added, an edit of a tool
/// (`ChangeTool::cap`), and the feeds that an operation takes
/// (`operation::feed_hold`).
pub(crate) fn held_feed(stated: (f64, f64), top: f64) -> f64 {
    whole_down(stated.1 * top / stated.0)
}

/// `feed` in whole mm/min, rounded down: a rounding never raises a chip load.
/// Under 1 mm/min it stays a fraction: a tool that would state it is refused, and
/// the post names the operation (`feed_rating::problems`).
pub(crate) fn whole_down(feed: f64) -> f64 {
    if feed >= 1.0 { (feed + 1e-6).floor() } else { feed }
}

/// `tool` at the spindle limit `hi`, with the line that says so, or `None`
/// when the tool is inside the limit or the clamp cannot hold (a turning
/// tool states its speed by cutting speed, no spindle for a torch or wire).
#[cfg(test)]
fn clamped(tool: &Tool, name: &str, model: &str, hi: f64, u: Unit) -> Option<(Tool, String)> {
    clamped_from("catalog", tool, name, model, hi, u, None)
}

/// [`clamped`], with the word for where the speed comes from. The row of the
/// `material` in force is the pair that runs, so it is held too, as an edit of
/// the tool holds it (`ChangeTool::cap`).
fn clamped_from(whose: &str, tool: &Tool, name: &str, model: &str, hi: f64, u: Unit, material: Option<WorkMaterial>) -> Option<(Tool, String)> {
    let rpm = crate::posting::posted_rpm(tool);
    let top = hi.floor();
    if tool.turning.is_some() || !(rpm.is_finite() && rpm > 0.0 && top.is_finite() && top > 0.0) {
        return None;
    }
    // A feed that is not finite, or that goes under 1 mm/min, is no clamp: the tool stays as stated and the machine check holds the post.
    let held = |pair: (f64, f64)| Some(held_feed(pair, top)).filter(|f| f.is_finite() && (*f >= 1.0 || pair.1 <= 0.0));
    // The line reads in the unit of the document, whole mm/min or in/min with two decimals.
    let shown = |f: f64| if u == Unit::Inches { units::feed(f, u) } else { format!("{f:.0}") };
    let line = |what: &str, rpm: f64, was: f64, now: f64| {
        format!("{what} {rpm:.0} rpm held to the {model}'s {top:.0}; feed {} -> {} {} (chip load kept)", shown(was), shown(now), u.feed_suffix())
    };
    let mut next = tool.clone();
    let mut said = Vec::new();
    // The derived default row follows the running numbers, so a later
    // material seed reads the clamped speed, never the catalog's.
    if rpm > top {
        (next.rpm, next.feed) = (top, held((rpm, tool.feed))?);
        cutting_rows::canonical(&mut next);
        said.push(line(&format!("{name}: {whose} speed"), rpm, tool.feed, next.feed));
    }
    let key = crate::cutting_rows::row_in(&next, material).and_then(|r| r.material);
    if let Some(row) = next.cutting.iter_mut().find(|r| r.material == key && !r.is_recipe() && r.rpm.is_finite() && r.rpm > top) {
        let was = (row.rpm, row.feed);
        (row.rpm, row.feed) = (top, held(was)?);
        // The running pair of a tool in a stated material is the one of its row.
        if was != (rpm, tool.feed) {
            let what = if said.is_empty() { format!("{name}: {whose} {} speed", cutting_rows::material_label(key)) } else { format!("{} speed", cutting_rows::material_label(key)) };
            said.push(line(&what, was.0, was.1, row.feed));
        }
    }
    (!said.is_empty() && next.why_not_sane().is_none()).then(|| (next, said.join("; ")))
}

/// The material that a tool added now runs in.
fn material_now(world: &World) -> Option<WorkMaterial> {
    crate::stock_material::in_force(world, crate::setup::active(world).as_deref())
}

/// A tool of the user's own library (#7637), held to the active machine's
/// spindle limit as a catalog tool is, with the line that says so.
pub(crate) fn hold_saved(world: &World, name: &str, tool: &Tool) -> Option<(Tool, String)> {
    let m = crate::machine::of(world).1?;
    clamped_from("saved", tool, name, &m.model, m.spindle_max?, units::of(world), material_now(world))
}

impl AddTool {
    /// For a tool taken from the catalog: hold its rpm to the active
    /// machine's spindle limit and say so. The returned line is the
    /// statement (also kept for [`Self::clamp_note`]); `None` when nothing
    /// moved. Call it on a catalog add only.
    pub fn clamp_to_spindle(&mut self, world: &World) -> Option<String> {
        let m = crate::machine::of(world).1?;
        let (next, said) = clamped_from("catalog", &self.tool, &self.name, &m.model, m.spindle_max?, units::of(world), material_now(world))?;
        self.tool = next;
        self.clamp = Some(said.clone());
        self.warning = crate::machine::spindle_range_warning(&m, &self.name, crate::posting::posted_rpm(&self.tool));
        Some(said)
    }

    /// The holder body that this add lands on the tool, if any.
    #[must_use]
    pub fn holder_body(&self) -> Option<&crate::schema::ToolBody> {
        self.holder.as_ref().map(|(_, body)| body)
    }

    /// The clamp line of this add, for the status line, if it clamped.
    #[must_use]
    pub fn clamp_note(&self) -> Option<String> {
        self.clamp.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn em() -> Tool {
        crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0300-2FL").map(|(_, t)| t).expect("catalog entry")
    }

    #[test]
    fn a_speed_above_the_limit_is_held_and_the_feed_keeps_the_chip_load() {
        let (t, said) = clamped(&em(), "T", "M", 9000.0, Unit::Millimeters).expect("above the limit");
        assert_eq!((t.rpm, t.feed), (9000.0, 450.0), "{said}");
        assert!(said.contains("15000 rpm held to the M's 9000") && said.contains("750 -> 450"), "{said}");
        // An inch document: the same tool, the feed in in/min.
        let (inch, said) = clamped(&em(), "T", "M", 9000.0, Unit::Inches).expect("above the limit");
        assert_eq!((inch.rpm, inch.feed), (9000.0, 450.0));
        assert!(said.ends_with("feed 29.53 -> 17.72 in/min (chip load kept)"), "{said}");
        // A fractional limit is floored: never above what the machine states.
        assert_eq!(clamped(&em(), "T", "M", 9000.7, Unit::Millimeters).map(|c| c.0.rpm), Some(9000.0));
    }

    #[test]
    fn nothing_moves_at_or_below_the_limit() {
        assert!(clamped(&em(), "T", "M", 15000.0, Unit::Millimeters).is_none());
        assert!(clamped(&em(), "T", "M", 20000.0, Unit::Millimeters).is_none());
    }

    #[test]
    fn no_clamp_without_a_usable_limit_or_spindle() {
        for hi in [0.0, -5.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.7] {
            assert!(clamped(&em(), "T", "M", hi, Unit::Millimeters).is_none(), "limit {hi}");
        }
        // 5 rpm would round the 750 mm/min feed to 0.25: no clamp, the tool stays as stated.
        assert!(clamped(&em(), "T", "M", 5.0, Unit::Millimeters).is_none());
        let mut turning = em();
        turning.turning = Some(camcraft_tools::turning_data::TurningData { vc: 200.0, feed_per_rev: 0.1, max_rpm: None });
        assert!(clamped(&turning, "T", "M", 9000.0, Unit::Millimeters).is_none());
        let mut torch = em();
        torch.kind = crate::tools::ToolKind::Torch;
        assert!(clamped(&torch, "T", "M", 9000.0, Unit::Millimeters).is_none(), "a torch states no spindle speed");
    }
}
