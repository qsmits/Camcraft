//! What a new Drill, Bore or Thread takes: the one part, the largest size
//! that is left on it, and for a Drill the drill of that size.
//! Provenance: CamCraft's hole recognition and owner walk; the shipped
//! catalog's own drill rows.

use flecs_ecs::prelude::World;

use super::{Remaining, list, replace, same};
use crate::drilling::Hole;
use crate::operation::{KindInfo, OpParams, OpType, SrcRef, seed_params, seed_source, the_one_part};
use crate::tools::{Tool, ToolKind};
use crate::{model, setup};

/// The source of a new operation of kind `kind` that states no source and no
/// holes: a milling Drill, Bore or Thread takes the one part, where its holes
/// are. Every other kind, and a lathe's Drill (#8332), keeps [`seed_source`].
#[must_use]
pub fn source_for_new(world: &World, setup: Option<&str>, kind: usize) -> SrcRef {
    let ty = KindInfo::ALL.get(kind).map(|k| k.ty);
    let holes = matches!(ty, Some(OpType::Drill | OpType::Bore | OpType::Thread));
    if holes
        && crate::part_in_spindle::work_kind(world, setup) != crate::machine::Kind::Lathe
        && let Some(part) = the_one_part(world)
    {
        return SrcRef::Entity(part);
    }
    seed_source(world, kind)
}

/// The tool that the window's New gives an operation of kind `kind`, from the
/// `fitting` tools (newest last). A Drill takes the drill of the largest size
/// that is left; `""` stands for the one library drill of that size, which
/// `CreateOperation::proposing` adds. With only drawn threads left it takes
/// their Tap. Every other kind takes the newest tool.
#[must_use]
pub fn proposed_tool(world: &World, setup: Option<&str>, kind: usize, fitting: &[String]) -> Option<String> {
    let src = source_for_new(world, setup, kind);
    if KindInfo::ALL.get(kind).is_some_and(|k| k.ty == OpType::Drill) && matches!(src, SrcRef::Entity(_)) {
        let base = seed_params(kind);
        let of_the_holes = drill_for(world, setup, &src, &base, fitting)
            .or_else(|| new_drill(world, setup, &src, &base).map(|_| String::new()))
            .or_else(|| thread_tool(world, setup, &src, &base, fitting));
        if of_the_holes.is_some() {
            return of_the_holes;
        }
    }
    fitting.last().cloned()
}

/// What a new operation can take: [`Remaining`] without the drawn threads
/// that a drill cuts into.
fn offered(world: &World, context: Option<&str>, src: &SrcRef, tool: Option<&Tool>, params: &OpParams, taps: bool) -> Remaining {
    Remaining::read(world, context, src, None, params).openable(world, "", context, src, params, tool, taps)
}

/// The first Tap of the setup on one of `holes`: their drill goes before it.
pub(crate) fn first_tap(world: &World, context: Option<&str>, src: &SrcRef, holes: &[Hole]) -> Option<String> {
    let here = setup::effective(world, context);
    setup::operation_order(world).into_iter().find_map(|(name, e)| {
        let op = model::operation_of(world, &e)?;
        let tool = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e))?;
        (tool.kind == ToolKind::Tap
            && !op.suppressed
            && op.src == *src
            && setup::effective(world, op.setup.as_deref()) == here
            && list(&op.params)?.iter().any(|t| holes.iter().any(|h| same(h, t))))
        .then_some(name)
    })
}

fn drill_for(world: &World, context: Option<&str>, src: &SrcRef, params: &OpParams, fitting: &[String]) -> Option<String> {
    let row = offered(world, context, src, None, params, true).largest_row()?;
    let mut candidates = fitting.iter().rev().filter(|name| {
        model::find_by_name(world, name)
            .and_then(|e| model::tool_of(world, &e))
            .is_some_and(|t| row.accepts_drill(&t))
    });
    let first = candidates.next()?;
    (candidates.next().is_none() || Some(first) == fitting.last()).then(|| first.clone())
}

/// The newest Tap for the drawn threads that are left, when a drill would cut
/// into each of them.
fn thread_tool(world: &World, context: Option<&str>, src: &SrcRef, params: &OpParams, fitting: &[String]) -> Option<String> {
    let left = offered(world, context, src, None, params, true);
    left.threads_line()?;
    fitting
        .iter()
        .rev()
        .find(|name| {
            model::find_by_name(world, name)
                .and_then(|e| model::tool_of(world, &e))
                .is_some_and(|t| t.kind == ToolKind::Tap && left.threads.iter().any(|(row, _)| row.holes.iter().any(|h| left.sizes.fits(&t, h))))
        })
        .cloned()
}

/// The shipped catalog is considered only when no document drill fits.
pub(crate) fn new_drill(world: &World, context: Option<&str>, src: &SrcRef, params: &OpParams) -> Option<(String, Tool)> {
    let row = offered(world, context, src, None, params, true).largest_row()?;
    let mut document = super::super::tool_gate::fitting_tools(world, params.kind().info())
        .into_iter()
        .filter_map(|name| {
            let entity = model::find_by_name(world, &name)?;
            model::tool_of(world, &entity).filter(|t| row.accepts_drill(t)).map(|t| (name, t))
        });
    if let Some(first) = document.next() {
        return document.next().is_none().then_some(first);
    }
    // Both rows of a size are jobber drills (DIN 338). DR states the length
    // that stands out of a holder, DRJ the whole shank: DR is the one to take.
    let mut catalog = crate::tools::catalog()
        .into_iter()
        .filter(|(name, t)| name.starts_with("DR-") && row.accepts_drill(t));
    let (name, tool) = catalog.next()?;
    (catalog.next().is_none() && crate::row_names::is_free(world, name)).then(|| (name.to_owned(), tool))
}

/// What the creation command actually put in the new operation.
pub struct Summary {
    pub count: usize,
    pub diameter: Option<f64>,
    pub all_made: bool,
    /// Only holes with a drawn thread are left: the line that says so.
    pub threads: Option<String>,
    pub tool_taken: Option<String>,
    pub tool_note: Option<String>,
}

impl Summary {
    /// The proposal in one line, for the reply of MCP.
    #[must_use]
    pub fn says(&self) -> String {
        if let Some(line) = &self.threads {
            line.clone()
        } else if self.all_made {
            super::ALL_MADE.to_owned()
        } else if let Some(d) = self.diameter {
            format!("Proposed {} hole{} of diameter {d:.3} mm.", self.count, if self.count == 1 { "" } else { "s" })
        } else {
            "No suitable holes found. Pick holes in the view.".to_owned()
        }
    }
}

/// `taps`: the caller can put a tap drill before its Tap.
pub(crate) fn propose(world: &World, context: Option<&str>, src: &SrcRef, tool: Option<&Tool>, params: &mut OpParams, taps: bool) -> Summary {
    let remaining = offered(world, context, src, tool, params, taps);
    let threads = remaining.threads_line();
    let done = remaining.all_made();
    let holes = remaining.proposal(params, tool);
    let summary = Summary {
        count: holes.len(),
        diameter: holes.first().map(|h| 2.0 * h.radius),
        all_made: done,
        threads,
        tool_taken: None,
        tool_note: None,
    };
    replace(params, holes);
    summary
}
