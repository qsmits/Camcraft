//! Size choices in the source's setup. Provenance: CamCraft's STEP thread
//! records and the ISO and unified thread tables in camcraft-tools.

use camcraft_tools::thread_table::{Fit, STD_METRIC, STD_UN, StdName, ThreadSpec};
use flecs_ecs::prelude::World;

use super::{Hole, OpParams, SrcRef, Tool, ToolKind, matches_size};
use crate::{model, modeled_threads, thread_holes};

/// One size, retaining the actual holes, not a reconstruction from the
/// rounded label. Only a thread record establishes a thread on the part.
#[derive(Clone, Debug)]
pub struct Size {
    pub label: String,
    pub holes: Vec<Hole>,
    pub drill: f64,
    pub note: Option<String>,
    diameter: f64,
    thread: Option<ThreadSpec>,
}

impl Size {
    /// A drill offer must suit every hole behind the button, even at the
    /// edge of the diameter window.
    pub fn accepts_drill(&self, tool: &Tool) -> bool {
        tool.kind == ToolKind::Drill && self.holes.iter().all(|h| fits(tool, 2.0 * h.radius, self.thread, None, None))
    }

    /// The same size with other holes behind it.
    pub(super) fn with(&self, holes: Vec<Hole>) -> Self {
        Self { holes, ..self.clone() }
    }

    /// The table row of the thread that is drawn in these holes.
    pub(super) fn drawn(&self) -> Option<StdName> {
        self.thread.and_then(|t| t.name)
    }

    pub(super) fn left_hand(&self) -> bool {
        self.thread.is_some_and(|t| !t.hand.is_right())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Sizes {
    pub rows: Vec<Size>,
    pitch: Option<f64>,
    right_hand: Option<bool>,
}

fn table() -> impl Iterator<Item = StdName> {
    STD_METRIC.iter().map(StdName::Metric).chain(STD_UN.iter().map(StdName::Un))
}

fn short(n: StdName) -> &'static str {
    if let StdName::Metric(row) = n
        && STD_METRIC.iter().find(|r| r.major == row.major) == Some(row)
        && let Some((coarse, _)) = row.name.split_once('x')
    {
        return coarse;
    }
    n.designation()
}

/// Plain holes can be either a tap drill or the basic minor diameter.
/// Being somewhere inside a fit tolerance band is not a size match.
fn plain(d: f64) -> impl Iterator<Item = StdName> {
    table().filter(move |n| matches_size(n.drill_mm(), d) || n.band().is_ok_and(|(minor, _)| matches_size(minor, d)))
}

fn choice(d: f64, thread: Option<ThreadSpec>) -> Size {
    let named = thread.and_then(|t| t.name);
    let mut label = named.map_or_else(|| format!("Ø{d:.3}"), |n| short(n).to_owned());
    if thread.is_some_and(|t| !t.hand.is_right()) {
        label.push_str(" LH");
    }
    let candidates: Vec<_> = match named {
        Some(n) => vec![n],
        None => plain(d).collect(),
    };
    let drill = match candidates.as_slice() {
        [one] => one.drill_mm(),
        _ => d,
    };
    let note = (!candidates.is_empty()).then(|| {
        candidates
            .iter()
            .map(|&n| format!("{}: {:.3} mm tap drill", short(n), n.drill_mm()))
            .collect::<Vec<_>>()
            .join(", ")
    });
    Size {
        label,
        diameter: d,
        holes: Vec::new(),
        thread,
        note,
        drill,
    }
}

fn recorded(world: &World, setup: Option<&str>, src: &SrcRef) -> Vec<(thread_holes::ThreadAt, ThreadSpec)> {
    let SrcRef::Entity(name) = src else { return Vec::new() };
    let Some(e) = model::find_by_name(world, name) else {
        return Vec::new();
    };
    let thread_holes::Named::Checked { threads } = thread_holes::named(world, &e, setup) else {
        return Vec::new();
    };
    let modeled_threads::Read::Record {
        record,
        ranges_valid: true,
        ..
    } = modeled_threads::read(world, &e)
    else {
        return Vec::new();
    };
    threads
        .into_iter()
        .zip(&record.threads)
        .filter_map(|(at, t)| match &t.fit {
            Fit::Recognized(s) | Fit::LeftHand(s) => Some((at, *s)),
            _ => None,
        })
        .collect()
}

fn fits(tool: &Tool, d: f64, thread: Option<ThreadSpec>, pitch: Option<f64>, right_hand: Option<bool>) -> bool {
    use camcraft_tools::thread_mill;
    let named = thread.and_then(|s| s.name);
    let candidate = |matches: &dyn Fn(StdName) -> bool| match named {
        Some(n) => matches(n),
        None => plain(d).any(matches),
    };
    match tool.kind {
        ToolKind::Drill => (named.is_none() && matches_size(tool.diameter, d)) || candidate(&|n| matches_size(tool.diameter, n.drill_mm())),
        ToolKind::Reamer | ToolKind::Bore | ToolKind::Counterbore => matches_size(tool.diameter, d),
        ToolKind::Tap => {
            thread.is_none_or(|t| t.hand == tool.thread_hand)
                && candidate(&|n| matches_size(n.major_mm(), tool.diameter) && (n.pitch_mm() - tool.pitch).abs() <= 1e-6)
        }
        ToolKind::ThreadMill | ToolKind::ThreadMillSingle => {
            tool.diameter < d
                && thread.is_none_or(|s| right_hand.is_none_or(|right| s.hand.is_right() == right))
                && candidate(&|n| {
                    pitch.is_none_or(|p| (n.pitch_mm() - p).abs() <= 1e-6) && thread_mill::resolve_pitch(tool, Some(n.pitch_mm())).is_ok()
                })
        }
        // An interpolated Bore has no single finished diameter. Its ring
        // and floor reach checks run before this filter.
        ToolKind::EndMill | ToolKind::BullNose | ToolKind::BallNose => tool.diameter < d,
        _ => false,
    }
}

impl Sizes {
    pub fn new(world: &World, setup: Option<&str>, src: &SrcRef, holes: &[Hole]) -> Self {
        let records = recorded(world, setup, src);
        let mut rows: Vec<Size> = Vec::new();
        for &h in holes.iter().filter(|h| h.is_usable() && (2.0 * h.radius).is_finite()) {
            let d = 2.0 * h.radius;
            let mut held = records
                .iter()
                .filter(|(at, _)| d < at.major_mm && !thread_holes::held_by(std::slice::from_ref(at), &h).is_empty());
            let thread = held.next().map(|(_, t)| *t).filter(|_| held.next().is_none());
            if let Some(row) = rows
                .iter_mut()
                .find(|r| r.thread == thread && (thread.is_some() || matches_size(d, r.diameter)))
            {
                row.holes.push(h);
            } else {
                let mut row = choice(d, thread);
                row.holes.push(h);
                rows.push(row);
            }
        }
        rows.sort_by(|a, b| a.diameter.total_cmp(&b.diameter));
        Self { rows, ..Self::default() }
    }

    pub fn read(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> Self {
        if super::list(params).is_none() {
            return Self::default();
        }
        let holes = super::recognized(world, setup, src, params);
        Self::new(world, setup, src, &holes).for_params(params)
    }

    pub(super) fn for_params(mut self, params: &OpParams) -> Self {
        if let OpParams::Thread { pitch, hand, .. } = params {
            self.pitch = *pitch;
            self.right_hand = Some(*hand == crate::cl::ThreadHand::Right);
        }
        self
    }

    pub fn fits(&self, tool: &Tool, h: &Hole) -> bool {
        let thread = self
            .rows
            .iter()
            .find(|r| r.thread.is_some() && r.holes.iter().any(|a| super::same(a, h)))
            .and_then(|r| r.thread);
        fits(tool, 2.0 * h.radius, thread, self.pitch, self.right_hand)
    }

    pub(in crate::operation) fn any_drill_cycle(&self, tool: &Tool) -> bool {
        matches!(tool.kind, ToolKind::Drill | ToolKind::Bore | ToolKind::Reamer | ToolKind::Tap)
            && self
                .rows
                .iter()
                .any(|r| r.holes.iter().any(|h| fits(tool, 2.0 * h.radius, r.thread, None, None)))
    }

    pub fn matching(&self, tool: &Tool) -> Vec<Hole> {
        self.rows
            .iter()
            .flat_map(|r| {
                r.holes
                    .iter()
                    .filter(move |h| fits(tool, 2.0 * h.radius, r.thread, self.pitch, self.right_hand))
            })
            .copied()
            .collect()
    }

    /// Intersect with the result of the operation's own reach checks.
    pub fn filter(&self, params: &mut OpParams, tool: &Tool, size: Option<&Size>) -> bool {
        let holes = match params {
            OpParams::Drill { holes, .. }
            | OpParams::Bore { holes, .. }
            | OpParams::Thread {
                holes, external: false, ..
            } => holes,
            _ => return false,
        };
        holes.retain(|h| size.map_or_else(|| self.fits(tool, h), |s| s.holes.contains(h)));
        let any = !holes.is_empty();
        if let OpParams::Drill { cross, .. } = params {
            cross.retain(|h| {
                size.map_or_else(
                    || fits(tool, 2.0 * h.radius, None, None, None),
                    |s| s.thread.is_none() && matches_size(s.diameter, 2.0 * h.radius),
                )
            });
            return any || !cross.is_empty();
        }
        any
    }

    pub fn miss(&self, tool: &Tool) -> String {
        let mut what = format!("Ø{:.3}", tool.diameter);
        if tool.kind == ToolKind::Tap
            && let Some(n) = camcraft_tools::thread_table::find_std(tool.diameter, tool.pitch)
        {
            what = short(n).to_owned();
        } else if camcraft_tools::thread_mill::is_thread_mill(tool.kind) {
            what = "matching threaded".to_owned();
        }
        let mut line = format!("No {what} holes in this part.");
        if !self.rows.is_empty() {
            let sizes: Vec<_> = self.rows.iter().map(|r| format!("{} ({})", r.label, r.holes.len())).collect();
            line.push_str(&format!(" There are: {}.", sizes.join(", ")));
        }
        line
    }
}
