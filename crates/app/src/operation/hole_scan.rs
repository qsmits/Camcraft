//! One recognition per placed model, shared by proposals, picks and Detect.
//! Provenance: CamCraft's immutable mesh cache and setup_align::facets_in.

use std::cell::{Cell, RefCell};
use std::sync::{Arc, Weak};

use camcraft_geometry::brep_faces::BrepFaces;
use flecs_ecs::prelude::World;

use super::{GenError, SrcRef, hole_brep, material_of};
use crate::drilling::{self, Counterbore, CrossHole, Hole};
use crate::geometry::{Triangle, transform_point};
use crate::model;
use crate::schema::Location;

pub(in crate::operation) struct Scan {
    pub axial: Vec<Hole>,
    pub rings: Vec<Counterbore>,
    pub cross: Vec<(CrossHole, Option<String>)>,
    pub misfits: Vec<String>,
    pub strokes: super::drawn_threads::Strokes,
}

fn analyze(facets: &[Triangle], table: Option<&BrepFaces>, loc: Location) -> Scan {
    let ((mut axial, cross, mut rings), misfits) = drilling::analyze_noted(facets);
    if table.is_some() {
        let before = axial.clone();
        hole_brep::refine_hole_centres(&mut axial, table, facets, loc);
        hole_brep::refine_rings(&mut rings, &before, &axial, table, facets, loc);
    }
    let cross = cross
        .into_iter()
        .map(|h| {
            let bottom = drilling::bottom_opening_note(facets, &h);
            (h, bottom)
        })
        .collect();
    Scan {
        axial,
        rings,
        cross,
        misfits: misfits.iter().map(drilling::Unfitted::note).collect(),
        strokes: Default::default(),
    }
}

// A landing replaces the Arc. Weak identity guards against address reuse.
// The pose includes setup alignment. A tool edit affects none of these.
struct Input {
    mesh: Arc<[Triangle]>,
    table: Option<Arc<BrepFaces>>,
    loc: Location,
}

impl Input {
    fn read(world: &World, setup: Option<&str>, src: &SrcRef) -> Option<Self> {
        let SrcRef::Entity(name) = src else { return None };
        let entity = model::find_by_name(world, name)?;
        let mesh = model::facets_of(world, &entity)?;
        let (table, loc) = hole_brep::frame(world, setup, name)?;
        Some(Self { mesh, table, loc })
    }

    fn run(self) -> Answer {
        let at = |p| transform_point(p, self.loc.pos, self.loc.rot);
        let facets: Vec<_> = self.mesh.iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).collect();
        if facets.is_empty() || facets.iter().any(|t| !t.a.is_finite() || !t.b.is_finite() || !t.c.is_finite()) {
            return Err("the model has no usable geometry to machine".into());
        }
        Ok(Arc::new(analyze(&facets, self.table.as_deref(), self.loc)))
    }
}

type Answer = Result<Arc<Scan>, String>;

enum Job {
    Running(std::thread::JoinHandle<Answer>),
    Ready(Answer),
}

struct Entry {
    mesh: Weak<[Triangle]>,
    table: Option<Weak<BrepFaces>>,
    loc: Location,
    job: Job,
}

impl Entry {
    fn matches(&self, input: &Input) -> bool {
        self.loc == input.loc
            && self.mesh.ptr_eq(&Arc::downgrade(&input.mesh))
            && match (&self.table, &input.table) {
                (Some(a), Some(b)) => a.ptr_eq(&Arc::downgrade(b)),
                (None, None) => true,
                _ => false,
            }
    }

    fn start(input: Input) -> Self {
        let mesh = Arc::downgrade(&input.mesh);
        let table = input.table.as_ref().map(Arc::downgrade);
        let loc = input.loc;
        SCANS.with(|n| n.set(n.get().saturating_add(1)));
        #[cfg(not(target_arch = "wasm32"))]
        let job = match std::thread::Builder::new()
            .name("hole recognition".into())
            .spawn(move || input.run())
        {
            Ok(worker) => Job::Running(worker),
            Err(e) => Job::Ready(Err(format!("cannot start hole recognition: {e}"))),
        };
        #[cfg(target_arch = "wasm32")]
        let job = Job::Ready(input.run());
        Self { mesh, table, loc, job }
    }
}

thread_local! {
    static CACHE: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    static SCANS: Cell<usize> = const { Cell::new(0) };
}

/// Actual recognition jobs started on this document thread (frame-cost probe).
pub fn hole_scan_count(_world: &World) -> usize {
    SCANS.with(Cell::get)
}

// Only a command can wait. A cold page starts the same job and polls it.
fn lookup(input: Input, wait: bool) -> Option<Answer> {
    CACHE.with(|memo| {
        let mut memo = memo.borrow_mut();
        memo.retain(|entry| entry.mesh.strong_count() > 0);
        let mut entry = if let Some(i) = memo.iter().position(|e| e.matches(&input)) {
            memo.remove(i)
        } else {
            if memo.len() >= 32 {
                memo.remove(0);
            }
            Entry::start(input)
        };
        if let Job::Running(worker) = entry.job {
            if !wait && !worker.is_finished() {
                entry.job = Job::Running(worker);
                memo.push(entry);
                return None;
            }
            entry.job = Job::Ready(worker.join().unwrap_or_else(|_| Err("hole recognition did not complete".into())));
        }
        let answer = match &entry.job {
            Job::Ready(result) => Some(result.clone()),
            Job::Running(_) => None,
        };
        memo.push(entry);
        answer
    })
}

/// A cold model page can paint without waiting for the recognizer.
pub fn hole_scan_pending(world: &World, setup: Option<&str>, src: &SrcRef) -> bool {
    Input::read(world, setup, src).is_some_and(|input| lookup(input, false).is_none())
}

pub(in crate::operation) fn read(world: &World, setup: Option<&str>, src: &SrcRef) -> Result<Arc<Scan>, GenError> {
    if let Some(input) = Input::read(world, setup, src) {
        return lookup(input, true)
            .ok_or_else(|| GenError::Invalid("hole recognition is pending".into()))?
            .map_err(GenError::Invalid);
    }
    let m = material_of(world, setup, src)?;
    Ok(Arc::new(analyze(&m.facets, None, Location::default())))
}
