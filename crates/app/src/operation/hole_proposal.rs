//! The holes of a part that no operation of the setup makes yet.
//! Provenance: CamCraft's hole recognition, pick tolerances and owner walk.

use flecs_ecs::prelude::World;

use super::{BREP_HOLE_MATCH_MM, OpParams, SrcRef, drawn_threads};
use crate::drilling::{CycleChoice, Hole, THROUGH_CLEAR, spots};
use crate::machining2d::BoreStrategy;
use crate::tools::{Tool, ToolKind};
use crate::{model, setup};

#[path = "hole_sizes.rs"]
mod hole_sizes;
pub use hole_sizes::{Size, Sizes};
#[path = "hole_new.rs"]
mod hole_new;
pub use hole_new::{Summary, proposed_tool, source_for_new};
pub(crate) use hole_new::{first_tap, new_drill, propose};

pub const ALL_MADE: &str = "All holes have an operation. Pick holes in the view.";

pub fn list(params: &OpParams) -> Option<&[Hole]> {
    match params {
        OpParams::Drill { holes, .. }
        | OpParams::Bore { holes, .. }
        | OpParams::Thread {
            holes, external: false, ..
        } => Some(holes),
        _ => None,
    }
}

fn replace(params: &mut OpParams, selected: Vec<Hole>) {
    match params {
        OpParams::Drill { holes, .. }
        | OpParams::Bore { holes, .. }
        | OpParams::Thread {
            holes, external: false, ..
        } => *holes = selected,
        _ => {}
    }
}

/// No hole in the list of a hole operation, and no radial hole.
pub(super) fn is_empty(params: &OpParams) -> bool {
    list(params).is_none_or(<[Hole]>::is_empty) && !matches!(params, OpParams::Drill { cross, .. } if !cross.is_empty())
}

pub fn matches_size(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.02 + 1e-9
}

pub fn same(a: &Hole, b: &Hole) -> bool {
    (a.xy.x - b.xy.x).hypot(a.xy.y - b.xy.y) <= BREP_HOLE_MATCH_MM
        && (a.entry_z - b.entry_z).abs() <= BREP_HOLE_MATCH_MM
        && matches_size(2.0 * a.radius, 2.0 * b.radius)
}

fn makes(sizes: &Sizes, params: &OpParams, tool: &Tool, h: &Hole) -> bool {
    let OpParams::Drill { cycle, .. } = params else { return true };
    if spots(*cycle, tool.kind) || matches!(tool.kind, ToolKind::SpotDrill | ToolKind::CenterDrill) {
        return false;
    }
    if tool.kind == ToolKind::Tap {
        return matches!(
            cycle,
            CycleChoice::Auto | CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::ChipBreakTap
        ) && sizes.fits(tool, h);
    }
    sizes.fits(tool, h)
}

/// The holes that an operation makes, each with whether it is a Tap.
fn assigned(sizes: &Sizes, world: &World, context: Option<&str>, src: &SrcRef, except: Option<&str>) -> Vec<(Hole, bool)> {
    let here = setup::effective(world, context);
    let mut made = Vec::new();
    for (name, e) in setup::operation_order(world) {
        if except == Some(name.as_str()) {
            continue;
        }
        let Some(op) = model::operation_of(world, &e) else { continue };
        if op.suppressed || op.src != *src || setup::effective(world, op.setup.as_deref()) != here {
            continue;
        }
        let Some(holes) = list(&op.params) else { continue };
        let Some(tool) = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e)) else {
            continue;
        };
        made.extend(
            holes
                .iter()
                .copied()
                .filter(|h| h.is_usable() && makes(sizes, &op.params, &tool, h))
                .map(|h| (h, tool.kind == ToolKind::Tap)),
        );
    }
    made
}

fn recognized(world: &World, context: Option<&str>, src: &SrcRef, params: &OpParams) -> Vec<Hole> {
    let holes = if matches!(params, OpParams::Bore { .. }) {
        super::material_holes::bore_mouths(world, context, src)
    } else {
        super::holes_of(world, context, src)
    }
    .unwrap_or_default();
    if !matches!(params, OpParams::Thread { .. }) {
        return holes;
    }
    // #6374: a Thread lists the nominal size of a replaced thread, as Detect
    // and a pick do. On the radius of its bore the mill cuts it too wide.
    let mut nominal = params.clone();
    replace(&mut nominal, holes);
    crate::thread_callout_ops::take_thread_radii(world, src, context, &mut nominal);
    list(&nominal).unwrap_or_default().to_vec()
}

/// A read of the source in its own setup. Only recognized holes can be
/// marked, even if an old operation has a stale or manually entered list.
#[derive(Default)]
pub struct Remaining {
    pub covered: Vec<Hole>,
    free: Vec<Size>,
    /// Sizes with a drawn thread that a Drill cuts into, and whether a Tap on
    /// the same holes makes their tap drill right.
    threads: Vec<(Size, bool)>,
    /// Holes that only a Tap makes: their tap drill is still to come.
    tapped: Vec<Hole>,
    pub sizes: Sizes,
}

/// A drill of the size of `row`, for a question before there is a tool.
fn tap_drill(row: &Size) -> Option<Tool> {
    let (_, drill) = crate::tools::catalog().into_iter().find(|(_, t)| t.kind == ToolKind::Drill)?;
    Some(Tool { diameter: row.drill, ..drill })
}

/// "2 holes have a modeled M8x1.25 thread: ...", or `None` with no such size.
fn thread_line(threads: &[(Size, bool)]) -> Option<String> {
    let lines: Vec<String> = threads
        .iter()
        .filter_map(|(row, tap)| {
            let name = format!("{}{}", row.drawn()?.designation(), if row.left_hand() { " LH" } else { "" });
            let (have, them) = if row.holes.len() == 1 { ("hole has", "it") } else { ("holes have", "them") };
            let drill = (row.drill * 1000.0).round() / 1000.0;
            let way = if *tap {
                format!("add a Tap for {them}, then a Drill Ø{drill} is allowed, or use Thread")
            } else {
                "use Thread".to_owned()
            };
            Some(format!("{} {have} a modeled {name} thread: {way}.", row.holes.len()))
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// What Detect says when each hole that `tool` fits has a drawn thread that
/// it would cut into.
pub fn drawn_threads_line(world: &World, name: &str, context: Option<&str>, src: &SrcRef, params: &OpParams, tool: &Tool) -> Option<String> {
    let rows = Sizes::read(world, context, src, params).rows;
    let left = Remaining {
        free: rows.into_iter().filter(|row| row.accepts_drill(tool)).collect(),
        ..Remaining::default()
    };
    left.openable(world, name, context, src, params, Some(tool), false).threads_line()
}

/// The holes of a Detect by tool that `tool` does not cut into.
pub(super) fn keep_openable(world: &World, name: &str, context: Option<&str>, src: &SrcRef, params: &mut OpParams, tool: &Tool) {
    let OpParams::Drill { cycle, holes, .. } = &*params else { return };
    if tool.kind != ToolKind::Drill || spots(*cycle, tool.kind) {
        return;
    }
    let rows = Sizes::read(world, context, src, params).rows;
    let drawn: Vec<Hole> = holes
        .iter()
        .copied()
        .filter(|h| rows.iter().any(|r| r.drawn().is_some() && r.holes.iter().any(|a| same(a, h))))
        .collect();
    let cut = drawn_threads::cut(world, name, context, src, params, tool, &drawn);
    let out: Vec<Hole> = drawn.into_iter().zip(cut).filter_map(|(h, hit)| hit.then_some(h)).collect();
    let kept = holes.iter().copied().filter(|h| !out.contains(h)).collect();
    replace(params, kept);
}

impl Remaining {
    pub fn all_made(&self) -> bool {
        !self.covered.is_empty() && self.free.is_empty() && self.threads.is_empty()
    }

    /// The one line for the sizes that only a Tap or a Thread opens, when
    /// they are all that is left.
    pub fn threads_line(&self) -> Option<String> {
        if self.free.is_empty() { thread_line(&self.threads) } else { None }
    }

    /// Take the sizes out of the offer that the drill `tool` cuts into, and a
    /// size whose own tap drill does so with no tool given. With `taps`, a
    /// size that only a Tap makes comes back: its tap drill is allowed now.
    #[must_use]
    #[allow(clippy::too_many_arguments)] // the operation's own fields, before there is one
    pub fn openable(mut self, world: &World, name: &str, context: Option<&str>, src: &SrcRef, params: &OpParams, tool: Option<&Tool>, taps: bool) -> Self {
        let OpParams::Drill { cycle, .. } = params else { return self };
        if tool.is_some_and(|t| t.kind != ToolKind::Drill || spots(*cycle, t.kind)) {
            return self;
        }
        let hits = |drill: &Tool, holes: &[Hole]| drawn_threads::cut(world, name, context, src, params, drill, holes);
        let mut free = Vec::new();
        for mut row in std::mem::take(&mut self.free) {
            let (Some(thread), Some(own)) = (row.drawn(), tap_drill(&row)) else {
                free.push(row);
                continue;
            };
            let mut hit = hits(&own, &row.holes);
            if let Some(t) = tool {
                for (a, b) in hit.iter_mut().zip(hits(t, &row.holes)) {
                    *a |= b;
                }
            }
            let mut at = hit.iter();
            let (shut, open): (Vec<Hole>, Vec<Hole>) = row.holes.iter().partition(|_| at.next().is_some_and(|h| *h));
            if !shut.is_empty() {
                let tap = !drawn_threads::cut_after_a_tap(world, context, src, params, &own, (thread.major_mm(), thread.pitch_mm()), &shut);
                self.threads.push((row.with(shut), tap));
            }
            row.holes = open;
            if !row.holes.is_empty() {
                free.push(row);
            }
        }
        if taps {
            for row in &self.sizes.rows {
                let holes: Vec<Hole> = row.holes.iter().copied().filter(|h| self.tapped.iter().any(|t| same(h, t))).collect();
                let Some(own) = tap_drill(row).filter(|_| row.drawn().is_some() && !holes.is_empty()) else { continue };
                if hits(tool.unwrap_or(&own), &holes).contains(&true) {
                    continue;
                }
                self.covered.retain(|c| !holes.iter().any(|h| same(c, h)));
                free.push(row.with(holes));
            }
        }
        self.free = free;
        self
    }

    pub fn read(world: &World, context: Option<&str>, src: &SrcRef, except: Option<&str>, params: &OpParams) -> Self {
        if !matches!(src, SrcRef::Entity(_)) || list(params).is_none() {
            return Self::default();
        }
        let holes = recognized(world, context, src, params);
        let sizes = Sizes::new(world, context, src, &holes).for_params(params);
        let made = assigned(&sizes, world, context, src, except);
        let (taps, others): (Vec<_>, Vec<_>) = made.iter().copied().partition(|(_, tap)| *tap);
        let tapped = taps.into_iter().map(|(h, _)| h).filter(|h| !others.iter().any(|(o, _)| same(h, o))).collect();
        let mut covered = Vec::new();
        let mut free = sizes.rows.clone();
        for row in &mut free {
            row.holes.retain(|h| {
                let taken = made.iter().any(|(m, _)| same(h, m));
                if taken {
                    covered.push(*h);
                }
                !taken
            });
        }
        free.retain(|row| !row.holes.is_empty());
        Self {
            covered,
            free,
            sizes,
            tapped,
            ..Self::default()
        }
    }

    // One size across blind and through holes. Keep the recognizer's order
    // inside the group and prefer the smaller diameter in a tie.
    fn largest_row(self) -> Option<Size> {
        self.free.into_iter().rev().max_by_key(|row| row.holes.len())
    }

    fn proposal(mut self, params: &OpParams, tool: Option<&Tool>) -> Vec<Hole> {
        if let Some(t) = tool {
            for row in &mut self.free {
                match params {
                    OpParams::Bore {
                        stock_to_leave,
                        break_through,
                        strategy,
                        ..
                    } => {
                        row.holes.retain(|h| h.radius > t.diameter * 0.5 + stock_to_leave);
                        super::bore_reach::keep_borable(
                            &mut row.holes,
                            t.diameter,
                            t.corner_r,
                            *stock_to_leave,
                            break_through.unwrap_or(THROUGH_CLEAR),
                            *strategy != BoreStrategy::Rings,
                        );
                    }
                    _ if matches!(
                        t.kind,
                        ToolKind::Tap | ToolKind::Reamer | ToolKind::Bore | ToolKind::ThreadMill | ToolKind::ThreadMillSingle
                    ) =>
                    {
                        row.holes.retain(|h| self.sizes.fits(t, h));
                    }
                    _ => {}
                }
            }
        }
        self.largest_row().map(|row| row.holes).unwrap_or_default()
    }
}
