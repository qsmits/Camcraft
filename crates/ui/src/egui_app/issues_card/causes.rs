//! The causes of a refused or reviewed operation (flow design 2.7): the
//! findings of its path, grouped by cause, each group with one sentence in
//! shop words, a count, the remedy, and the field that fixes it. The Issues
//! row leads with the sentence of the first cause; its opened details list
//! each group with "Show move". The findings are the operation's own
//! (`first_traverse_entity_warnings_cached`), the ones the post hold reads,
//! and they are saved with the toolpath, so a re-opened project has the same
//! rows. This module only words them: whether a finding stops the post is
//! `Warning::blocks_post`, never a rule here.
//! Provenance: our own words over our own verify laws; no HSMWorks material.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use camcraft_app::machining2d::GenError;
use camcraft_app::model;
use camcraft_app::operation::first_traverse_entity_warnings_cached;
use camcraft_app::units::{self, Unit};
use camcraft_app::verify::{EnvelopeOver, FallbackCause, FixturePart, Warning};
use camcraft_app::world::{Entity, World};

use crate::state::State;

/// The key of the operation's Tool row, as a refusal's field key.
pub(crate) const TOOL_FIELD: &str = "Tool";

/// The findings of one cause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Group {
    /// The cause, one sentence without the operation's name and full stop.
    pub(crate) sentence: String,
    /// What the user can do about it; may be empty.
    pub(crate) remedy: Cow<'static, str>,
    /// The field of the operation page that fixes it, when it is a parameter.
    pub(crate) field: Option<&'static str>,
    pub(crate) count: usize,
    /// The move of the worst finding (the first one, when they weigh the same).
    pub(crate) first: usize,
    pub(crate) stops: bool, // the findings stop the post
    pub(super) kind: &'static str, // the cause's name (`Said::kind`)
    pub(super) at: Vec<usize>, // the move of each finding
    pub(super) more: String, // where it is and what to do, for the opened row (`places`)
}

impl Group {
    /// "on 92 moves": how many moves have the finding. `None` for a finding
    /// about the whole path, which the check writes once.
    pub(crate) fn on_moves(&self) -> Option<String> {
        match self.count {
            1 if WHOLE_PATH.contains(&self.kind) => None,
            1 => Some("on 1 move".to_owned()),
            n => Some(format!("on {n} moves")),
        }
    }

    /// One line of the opened row and of the whole reason: the cause and
    /// its count.
    pub(crate) fn line(&self) -> String {
        let count = self.on_moves().map(|c| format!(", {c}")).unwrap_or_default();
        let dot = if self.more.is_empty() { "" } else { " \u{b7} " };
        format!("{}{count}{dot}{}", self.sentence, self.more)
    }
}

/// The kinds that a check writes once for the path, at the first move that
/// it concerns: "on 1 move" would be false.
const WHOLE_PATH: [&str; 11] = [
    "flute short", "envelope", "envelope rest", "envelope unjudged", "rest unjudged", "fallback adaptive", "fallback start",
    "entry advice", "entry stand-in", "entry dive", "plunge stock",
];

/// How one finding is told.
struct Said {
    kind: &'static str,
    /// How bad it is beside another finding of its cause.
    weight: f64,
    /// The part of the cause that asks for a fix of its own (the hole that a
    /// drill is too small for): findings that differ in it are two causes.
    apart: String,
    sentence: String,
    remedy: Cow<'static, str>,
    field: Option<&'static str>,
}

fn say(kind: &'static str, sentence: impl Into<String>, remedy: impl Into<Cow<'static, str>>, field: Option<&'static str>) -> Said {
    Said { kind, weight: 0.0, apart: String::new(), sentence: sentence.into(), remedy: remedy.into(), field }
}

impl Said {
    fn weighs(self, weight: f64) -> Self {
        Self { weight, ..self }
    }
}

/// "15 mm", "0.25 mm", "0.591 in": a length for a sentence. A length that is
/// not zero never reads "0": it has one digit more, or says "under 0.001 mm".
fn length(mm: f64, unit: Unit) -> String {
    let first = if unit == Unit::Millimeters { 2 } else { 1 };
    let suffix = unit.suffix();
    for digits in [first, first + 1] {
        let text = units::len(mm, unit, digits);
        if mm == 0.0 || text.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
            let short = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { text.as_str() };
            return format!("{short} {suffix}");
        }
    }
    let step = units::len(0.0, unit, first + 1);
    format!("under {}1 {suffix}", step.strip_suffix('0').unwrap_or("0.00"))
}

/// The numbers of a finding for its sentence: "up to 2.5 mm" where the cause
/// has findings with other numbers.
fn upto(mm: f64, unit: Unit, more: bool) -> String {
    if more { format!("up to {}", length(mm, unit)) } else { length(mm, unit) }
}

fn part_name(part: FixturePart) -> &'static str {
    match part {
        FixturePart::Shank => "shank",
        FixturePart::Holder => "holder",
        FixturePart::Spindle => "spindle housing",
        FixturePart::Rapid => "tool, on a rapid move,",
        FixturePart::Flute => "cutter",
    }
}

const fn material(part: bool) -> &'static str {
    if part { "part" } else { "uncut stock" }
}

/// The ways out of a tool body in material where no single cause is known.
const BODY_OUT: &str = "give the tool a neck, use longer flutes, clear the stock wider first, or cut less deep";
const WIDE_OUT: &str = "give the tool a neck, or clear the stock wider first";
/// Beside the finished part no wider channel helps.
const PART_OUT: &str = "give the tool a neck, or use longer flutes";
const HOLDER_OUT: &str = "use a longer tool, or cut less deep";
/// The kind of the note that the cut is deeper than the flutes. It is a normal
/// way to work (owner, 21 Dec): never a cause, never the lead of a row.
const FLUTES: &str = "flute short";
/// The kinds of a tool body in material: beside one the depth and the flutes
/// are a useful fact.
const BODY: [&str; 4] = ["shank", "enclosure", "sweep", "holder"];
const CLEARANCE: Option<&str> = Some(GenError::CLEARANCE_FIELD);

/// The tool of the operation as the sentences name it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Named {
    pub(crate) tool: String,
    /// The depth that the shank covers: the flutes and the shank. A holder
    /// above it cannot be the contact in a cut that is not deeper. `None`: no
    /// holder body, or none whose place is known here.
    pub(crate) holder_from: Option<f64>,
    pub(crate) flutes: f64,
    /// The shank is wider than the cutter.
    pub(crate) wide: bool,
    /// The stepdown of the operation, where its page has the field.
    pub(crate) stepdown: Option<f64>,
}

impl Named {
    /// The tool of the operation `e`.
    pub(crate) fn of(w: &World, e: &Entity) -> Self {
        let tool = crate::egui_app::issues_card::refusal_field::tool_of(w, e);
        let entity = model::find_by_name(w, &tool);
        let def = entity.as_ref().and_then(|t| model::tool_of(w, t));
        // An assembly states where its bodies stand in its own way.
        let assembly = entity.is_some_and(|t| model::tool_attachment_of(w, &t).is_some());
        let holder = def.as_ref().filter(|t| t.holder_d > 0.0 && t.holder_len > 0.0).map(|t| t.flute_len + t.shank_len);
        let stepdown = super::refusal_field::field_of(w, e, GenError::STEPDOWN_FIELD)
            .and_then(|_| model::operation_of(w, e))
            .and_then(|op| camcraft_app::operation::stepdown_of(&op.params));
        Self {
            tool,
            holder_from: if assembly { Some(0.0) } else { holder },
            flutes: def.as_ref().map_or(0.0, |t| t.flute_len),
            wide: def.is_some_and(|t| t.shank_d > t.diameter + 1e-6),
            stepdown,
        }
    }

    /// The ways out of a shank in material and the field that has the first
    /// one, by its cause (measured, 21 Dec: a step deeper than the flutes is
    /// refused with any shank; a wider shank also with small steps). `depth`:
    /// how deep the path cuts, where that is deeper than the flutes.
    fn ways_out(&self, part: bool, depth: Option<f64>, u: Unit) -> (Cow<'static, str>, &'static str) {
        let deep_step = depth.is_some() && self.flutes > 0.0 && self.stepdown.is_some_and(|s| s > self.flutes + 1e-6);
        if deep_step {
            let then = if self.wide { format!("; then {}", if part { PART_OUT } else { WIDE_OUT }) } else { String::new() };
            return (Cow::Owned(format!("take steps of at most {}, or use longer flutes{then}", length(self.flutes, u))), GenError::STEPDOWN_FIELD);
        }
        if let Some(d) = depth.filter(|_| self.wide) { return (super::shank_out::words(d, part, self.holder_from.is_none_or(|from| d <= from), u).into(), TOOL_FIELD); }
        let words = if self.wide {
            if part { PART_OUT } else { WIDE_OUT }
        } else if self.holder_from.zip(depth).is_some_and(|(from, d)| d > from) {
            HOLDER_OUT
        } else if part {
            PART_OUT
        } else {
            BODY_OUT
        };
        (Cow::Borrowed(words), TOOL_FIELD)
    }

    /// The shank law judges the holder too, and its finding does not say which
    /// of the two met the material: name both unless the holder is out of the
    /// cut, which is `depth` deep at most.
    fn body(&self, depth: Option<f64>) -> String {
        let both = self.holder_from.is_some_and(|from| depth.is_none_or(|d| d > from));
        format!("the shank{} of {}", if both { " or the holder" } else { "" }, self.tool)
    }
}

const fn into(part: bool) -> &'static str {
    if part { "the part" } else { "uncut stock" }
}

/// The words of one finding. `more`: other findings of the same cause have
/// smaller numbers. Exhaustive on purpose: a new finding does not
/// compile until it says its cause in shop words.
fn said(w: &Warning, tool: &Named, depth: Option<f64>, u: Unit, more: bool) -> Said {
    let tool_field = Some(TOOL_FIELD);
    match w {
        Warning::Crossing { .. } => say("crossing", "the path crosses itself at one depth", "", None),
        // #5566 (main): advisory - the checks run with the real groove tool.
        Warning::GrooveThreadPattern { .. } => say("groove thread", "the thread is cut with a groove tool, not a thread insert", "", None),
        Warning::Gouge { .. } => say("gouge", "the tool cuts into the finished part", "", None),
        Warning::StockChamferGouge { .. } => say("chamfer", "the chamfer cuts into the part", "take the part as the source, not the stock", None),
        Warning::StockDeburrGouge { .. } => say("deburr", "the deburr cut goes into the part", "take the part as the source, not the stock", None),
        Warning::ShankHit { part, .. } => {
            let (remedy, field) = tool.ways_out(*part, depth, u);
            say(if *part { "shank part" } else { "shank stock" }, format!("{} goes into {}", tool.body(depth), into(*part)), remedy, Some(field))
        }
        Warning::ShankEnclosure { part, .. } => say(
            if *part { "enclosure part" } else { "enclosure stock" },
            format!("the shank can touch the {}, and the check could not tell", material(*part)),
            "",
            None,
        ),
        Warning::SweepHit { part, .. } => say(
            if *part { "sweep part" } else { "sweep stock" },
            format!("the shank goes through the {} while the tool axis turns", material(*part)),
            "",
            None,
        ),
        Warning::HolderHit { part, .. } => say(
            if *part { "holder part" } else { "holder stock" },
            format!("the holder touches the {}", material(*part)),
            "use a longer or a slimmer holder",
            tool_field,
        ),
        Warning::RapidInStock { .. } => say("rapid stock", "a rapid move goes through the stock", "raise the clearance or the retract height", CLEARANCE),
        Warning::RapidInPart { .. } => say("rapid part", "the tool meets the part on a rapid move", "raise the clearance or the retract height", CLEARANCE),
        Warning::RapidNotJudged { .. } => say("rapid unjudged", "a rapid move was not checked", "", None),
        Warning::FirstTraverseLow { fixture, .. } => say(
            if *fixture { "first fixture" } else { "first stock" },
            format!("the first rapid move comes in below the top of the {}", if *fixture { "fixture" } else { "stock" }),
            "raise the clearance height",
            CLEARANCE,
        ),
        Warning::FirstTraverseUnderTable { .. } => {
            say("first table", "the first rapid move can go under the machine table", "lower the clearance plane", CLEARANCE)
        }
        Warning::FixtureHit { fixture_part, .. } => say(
            match fixture_part {
                FixturePart::Shank => "fixture shank",
                FixturePart::Holder => "fixture holder",
                FixturePart::Spindle => "fixture spindle",
                FixturePart::Rapid => "fixture rapid",
                FixturePart::Flute => "fixture flute",
            },
            format!("the {} strikes a fixture", part_name(*fixture_part)),
            "move the fixture, or change the path",
            None,
        ),
        Warning::AvoidHit { .. } => say("avoid", "the tool comes too close to a face that must not be touched", "", None),
        Warning::NonFinite { .. } => say("non finite", "a move has no valid position", "", None),
        Warning::Envelope { rest_mm, over: Some(EnvelopeOver::Rest { .. }), .. } => {
            say("envelope rest", format!("the finish leaves {} of material", upto(*rest_mm, u, more)), "", None).weighs(*rest_mm)
        }
        Warning::Envelope { gouge_mm, rest_mm, .. } => say(
            "envelope",
            match (*gouge_mm > 0.0, *rest_mm > 0.0) {
                (true, false) => format!("the finish misses the model: {} too deep", upto(*gouge_mm, u, more)),
                (false, true) => format!("the finish misses the model: {} left", upto(*rest_mm, u, more)),
                _ => format!("the finish misses the model: {} too deep, {} left", upto(*gouge_mm, u, more), upto(*rest_mm, u, more)),
            },
            "",
            None,
        )
        .weighs(*gouge_mm),
        Warning::EnvelopeUnjudged { .. } => say("envelope unjudged", "the finish could not be checked against the model", "", None),
        Warning::SectionUnjudged { .. } => say("section unjudged", "the model could not be cut at one depth, so the path was not checked", "", None),
        Warning::RestUnjudged { .. } => say("rest unjudged", "the material left by the finish could not be measured", "", None),
        Warning::RestUnformed { mm, .. } => say(
            "rest unformed",
            format!("a corner is tighter than the cutter, and keeps {} of material", upto(*mm, u, more)),
            "use a smaller tool",
            tool_field,
        )
        .weighs(*mm),
        Warning::CenterCutPlunge { .. } => say(
            "centre cut",
            "a tool that does not cut at its centre plunges into the stock",
            "use a ramp or a helix entry, or a centre-cutting tool",
            tool_field,
        ),
        Warning::UndercutLift { .. } => say("undercut", "the undercut cutter moves up or down inside the material", "it must go in and out sideways", None),
        Warning::ProbeReach { .. } => say("probe reach", "the probe cannot reach a wall of the bore", "", None),
        Warning::ProbeSearch { mm, .. } => say("probe search", format!("the probe can travel {} past the expected touch", upto(*mm, u, more)), "", None).weighs(*mm),
        Warning::BeyondReach { mm, .. } => {
            say("beyond reach", format!("the finish leaves {} that no upright pose reaches", upto(*mm, u, more)), "cut it from another setup", None).weighs(*mm)
        }
        Warning::Scallop { mm, .. } => say("scallop", format!("the finish leaves ridges of {}", upto(*mm, u, more)), "use a smaller stepover", None).weighs(*mm),
        Warning::SinkerFinishOrder { .. } => say("sinker order", "the finish electrode is no larger than the rough one", "", None),
        // Each size of hole needs a drill of its own, so each is a cause.
        Warning::DrillUndersize { hole_mm, drill_mm, .. } => {
            let sentence = format!("a {} hole is drilled with a {} drill", length(*hole_mm, u), length(*drill_mm, u));
            let said = say("drill undersize", sentence.clone(), "use a larger drill, or bore or ream it after", tool_field);
            Said { apart: sentence, ..said }.weighs(hole_mm - drill_mm)
        }
        Warning::StrategyFallback { cause: FallbackCause::Adaptive, .. } => {
            say("fallback adaptive", "Adaptive did not fit in some areas, and offset rings cut them", "", None)
        }
        Warning::StrategyFallback { cause: FallbackCause::PassStart, .. } => {
            say("fallback start", "the chosen start side did not fit in some areas, and the Auto order cut them", "", None)
        }
        Warning::FluteShort { flute_mm, depth_mm, .. } => say(
            FLUTES,
            format!("flutes {}, the cut is {} deep", length(*flute_mm, u), upto(*depth_mm, u, more)),
            "",
            None,
        )
        .weighs(depth_mm - flute_mm),
        Warning::PlungeTooDeep { mm, limit_mm, .. } => say(
            "plunge deep",
            format!("a plunge cuts {} in one bite, more than the stepdown of {}", upto(*mm, u, more), length(*limit_mm, u)),
            "cut the levels above first",
            Some(GenError::STEPDOWN_FIELD),
        )
        .weighs(mm - limit_mm),
        Warning::EntryNotRecommended { .. } => say("entry advice", "another lead in is recommended for this start side", "", None),
        Warning::EntryStandIn { .. } => say("entry stand-in", "the lead in did not fit at some starts, and another entry was used", "", None),
        Warning::StandInDive { .. } => say("entry dive", "the lead in did not fit at some levels, and the tool plunges there", "", None),
        Warning::PlungeNotJudged { .. } => say("plunge unjudged", "a feed down into stock was not judged", "", None),
        Warning::PlungeIntoStock { .. } => say("plunge stock", "the tool plunges into uncut stock where a pass starts", "", None),
        Warning::EngagementExceeded { .. } => say("engagement", "a clean-up pass takes a wider cut than the limit", "reduce the optimal load", None),
        Warning::RestMaterialLeft { .. } => say("rest left", "some rest material is left for a finishing pass", "", None),
    }
}

/// Two findings of one cause as one: the worse one, and for a finish that
/// misses the model the largest number of each side.
fn worst(a: &Warning, b: &Warning, heavier: bool) -> Warning {
    let mut w = if heavier { *b } else { *a };
    if let (Warning::Envelope { gouge_mm, rest_mm, .. }, Warning::Envelope { gouge_mm: ga, rest_mm: ra, .. }, Warning::Envelope { gouge_mm: gb, rest_mm: rb, .. }) = (&mut w, a, b) {
        *gouge_mm = ga.max(*gb);
        *rest_mm = ra.max(*rb);
    }
    w
}

/// The groups of `warnings`: those that stop the post first, each part in
/// the order of the first finding. A group tells its worst finding, says "up
/// to" when the others have smaller numbers, and shows the move of the worst.
pub(crate) fn group(warnings: &[Warning], tool: &Named, unit: Unit) -> Vec<Group> {
    struct Found {
        group: Group,
        apart: String,
        weight: f64,
        worst: Warning,
    }
    // How deep the path cuts, where the check noted that it is deeper than the
    // flutes.
    let depth = warnings.iter().filter_map(|w| if let Warning::FluteShort { depth_mm, .. } = w { Some(*depth_mm) } else { None }).reduce(f64::max);
    let mut out: Vec<Found> = Vec::new();
    for w in warnings {
        let Said { kind, weight, apart, sentence, remedy, field } = said(w, tool, depth, unit, false);
        let at = camcraft_app::verify::kind_and_move(w).1;
        match out.iter_mut().find(|f| f.group.kind == kind && f.apart == apart) {
            Some(f) => {
                f.group.count += 1; f.group.at.push(at);
                f.group.stops |= w.blocks_post();
                let heavier = weight > f.weight;
                f.worst = worst(&f.worst, w, heavier);
                if heavier {
                    (f.weight, f.group.first) = (weight, at);
                }
                if f.group.sentence != sentence {
                    f.group.sentence = said(&f.worst, tool, depth, unit, true).sentence;
                }
            }
            None => {
                let group = Group { sentence, remedy, field, count: 1, first: at, stops: w.blocks_post(), kind, at: vec![at], more: String::new() };
                out.push(Found { group, apart, weight, worst: *w });
            }
        }
    }
    let mut out: Vec<Group> = out.into_iter().map(|f| f.group).collect();
    out.sort_by_key(|g| (!g.stops, g.kind == FLUTES));
    out
}

/// The group that the row leads with, and the sentence that says it: the one
/// that stops the post. A shank in material also says how deep the cut is
/// beside the flutes, as a fact in brackets: the contact is the cause (D33).
/// `None` when nothing but that fact was found: then there is no row.
pub(crate) fn lead(groups: &[Group]) -> Option<(&Group, Cow<'_, str>)> {
    let first = groups.first().filter(|g| g.kind != FLUTES)?;
    let flutes = groups.iter().find(|g| g.kind == FLUTES).filter(|_| BODY.iter().any(|k| first.kind.starts_with(k)));
    Some((first, match flutes {
        Some(f) => Cow::Owned(format!("{} ({})", first.sentence, f.sentence)),
        None => Cow::Borrowed(first.sentence.as_str()),
    }))
}

/// What the groups of one operation were built from.
struct Entry {
    warnings: Arc<Vec<Warning>>,
    tool: (Named, super::places::Key),
    unit: Unit,
    groups: Arc<Vec<Group>>,
}

/// The groups of each refused or reviewed operation, built once for each
/// list of findings. `State` owns it (in `ChecksCache`).
#[derive(Default)]
pub(crate) struct Causes {
    by_op: Mutex<HashMap<String, Entry>>,
    #[cfg_attr(not(test), allow(dead_code))]
    built: Mutex<usize>,
}

impl Causes {
    /// How many times groups were built (the counter test reads it).
    #[cfg(test)]
    pub(crate) fn built(&self) -> usize {
        self.built.lock().map_or(0, |n| *n)
    }

    /// How many operations hold an entry (the prune test reads it).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.by_op.lock().map_or(0, |m| m.len())
    }

    /// Keep only the entries of the operations `live` answers for.
    pub(crate) fn retain(&self, live: impl Fn(&str) -> bool) {
        if let Ok(mut map) = self.by_op.lock() {
            map.retain(|name, _| live(name));
        }
    }
}

/// The groups of operation `name`, from the cache while its findings, its
/// tool and the unit of the document are the same.
pub(crate) fn groups_of(state: &State, name: &str, e: &Entity) -> Arc<Vec<Group>> {
    let warnings = first_traverse_entity_warnings_cached(&state.world, e);
    let unit = state.units();
    let tool = (Named::of(&state.world, e), super::places::key(&state.world, e));
    let cache = &state.checks_cache.causes;
    if let Ok(mut map) = cache.by_op.lock()
        && let Some(hit) = map.get_mut(name)
        && hit.unit == unit
        && hit.tool == tool
        && (Arc::ptr_eq(&hit.warnings, &warnings) || hit.warnings == warnings)
    {
        // An equal list from a later revision: keep it, so the next frame
        // compares one pointer.
        hit.warnings = warnings;
        return Arc::clone(&hit.groups);
    }
    let _span = crate::frame_cost::span("issues_causes");
    let groups = Arc::new(super::places::named(&state.world, e, unit, group(&warnings, &tool.0, unit)));
    if let Ok(mut map) = cache.by_op.lock() {
        map.insert(name.to_owned(), Entry { warnings, tool, unit, groups: Arc::clone(&groups) });
        state.checks_cache.document_rows.filled();
    }
    if let Ok(mut n) = cache.built.lock() {
        *n += 1;
    }
    groups
}

#[cfg(test)]
#[path = "causes_tests.rs"]
mod tests;
