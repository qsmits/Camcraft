//! Which fixtures the toolpath of an operation is known clear of, for the
//! viewport: a fixture fades only when the post gate would not name it for
//! that operation. The replay is the gate's own walk, for the operation on its
//! own path and for each enabled shifted copy of a pattern folder that it is a
//! member of (`posting_pattern`): the same steel (`fixture::for_each_workholding_box`:
//! the box grown by the chord error of a coarse import or of a profile, the
//! table) and the same meshes (`fixture::meshes_for`: none for such a fixture),
//! all steel together first and each fixture alone only when that finds a hit.
//! Every hit of the whole must be explained by a single fixture, else nothing
//! is proved. Every doubt keeps all fixtures solid: a path that is out of date,
//! an operation that was not generated, a rotary kind, a turning chain, an
//! operation in two folders, a path or a mesh over the cost limit, or a tool
//! body that no longer fits. Display only: nothing here is a command.
//! Provenance: our own composition of the existing workholding laws; no
//! vendor material consulted.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::fixture::{self, FixtureBox, MeshedFixture, MACHINE_TABLE};
use crate::geometry::Triangle;
use crate::model;
use crate::operation::{self, OpStatus};
use crate::schema::Operation;

/// The most moves that the view replays, all paths together (the own path and each shifted copy). Past it no
/// verdict is given and every fixture stays solid. A path that stays away from every fixture costs about
/// 0.3 ms for each 1,000 moves in a release build.
pub const MAX_MOVES: usize = 50_000;

/// The distance from a fixture box, in mm, within which a move counts as "near" for the cost limit only: a move
/// farther away is read against the box alone, and stops there. The laws themselves are not limited by it.
pub const NEAR_MM: f64 = 100.0;

/// The cost limit of the replay on the window's thread, about 100 ms in a release build: the near moves times
/// `NEAR_BASE` plus the most facets of one fixture mesh (a move that is near a mesh is read against its facets).
pub const MAX_NEAR_WORK: u64 = 6_400_000_000;

/// The cost of a near move that meets no facet, as a number of facets.
pub const NEAR_BASE: u64 = 384_000;

fn digest(parts: impl FnOnce(&mut std::collections::hash_map::DefaultHasher)) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts(&mut h);
    h.finish()
}

fn debug_of(h: &mut impl Hasher, v: &impl std::fmt::Debug) {
    format!("{v:?}").hash(h);
}

thread_local! {
    /// The hash of the facets of a mesh, kept while the mesh is the same one (the same allocation). The entry
    /// holds the mesh, so its allocation cannot be used again for another mesh, and a mesh that something else
    /// holds is never changed in place.
    static FACET_HASH: RefCell<HashMap<usize, (Arc<[Triangle]>, u64)>> = RefCell::new(HashMap::new());
}

#[cfg(test)]
thread_local! {
    /// How many times a mesh was read to hash it, on this thread (tests).
    static FACET_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The hash of the corners of `tris`: read once for a mesh, then from memory for as long as the mesh is the same.
fn facets_hash(tris: &Arc<[Triangle]>) -> u64 {
    const KEPT: usize = 64;
    let at = Arc::as_ptr(tris).cast::<Triangle>() as usize;
    FACET_HASH.with(|cell| {
        let mut kept = cell.borrow_mut();
        if let Some((_, h)) = kept.get(&at) {
            return *h;
        }
        #[cfg(test)]
        FACET_READS.with(|n| n.set(n.get() + 1));
        let h = digest(|h| {
            tris.len().hash(h);
            for t in tris.iter() {
                for q in [t.a, t.b, t.c] {
                    (q.x.to_bits(), q.y.to_bits(), q.z.to_bits()).hash(h);
                }
            }
        });
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(at, (Arc::clone(tris), h));
        h
    })
}

/// The pattern folders that copy `op_name`, as their definitions: the replay reads them.
fn folders_of(world: &World, op_name: &str) -> Vec<crate::schema::PatternDef> {
    crate::pattern_folder::folders(world).into_iter().map(|(_, def)| def).filter(|d| d.members.iter().any(|m| m == op_name)).collect()
}

/// What the replay of the path of `op_name` reads, as one number: the verdict of [`clear_of`] is the same while
/// it is the same. It is the hash of [`clear_key_parts`]; a document change that none of them see leaves the
/// number as it was.
#[must_use]
pub fn clear_key(world: &World, op_name: &str) -> u64 {
    digest(|h| clear_key_parts(world, op_name).hash(h))
}

/// The inputs of the replay, one named part each, so that a test can say which part moved:
///
/// - `operation` (its parameters, tool name, setup, smoothing); `status` (up to date or not); `path` (the
///   cached path: its stored signature, length and warnings); `folders` (the pattern folders that name the
///   operation: members, shifts, switched-off copies, setup);
/// - `tool` (the tool record), `holder` (its body) and `neck` (its drawn neck); `machine` (housing, axes and
///   rotaries of the setup); `smoothing` (the deviation the control may leave the path by); `table`;
/// - for each fixture of the setup, `fixture name`, `fixture definition` (fixed or turning), `fixture error`
///   (the chord error that makes the post grow its box and take no mesh), `fixture shape` (the facets, read
///   once for as long as the mesh is the same one) and `fixture pose`. The box in the world follows from the
///   shape and the pose.
#[must_use]
pub fn clear_key_parts(world: &World, op_name: &str) -> Vec<(&'static str, u64)> {
    let mut out: Vec<(&'static str, u64)> = Vec::new();
    let mut part = |name: &'static str, read: &dyn Fn(&mut std::collections::hash_map::DefaultHasher)| out.push((name, digest(read)));
    let found = model::find_by_name(world, op_name).and_then(|e| model::operation_of(world, &e).map(|op| (e, op)));
    part("operation", &|h| {
        op_name.hash(h);
        if let Some((_, op)) = &found {
            debug_of(h, op);
        }
    });
    let Some((e, op)) = found else { return out };
    part("status", &|h| (operation::status_of(world, &e) == OpStatus::Ok).hash(h));
    part("folders", &|h| debug_of(h, &folders_of(world, op_name)));
    part("path", &|h| {
        model::with_toolpath(world, &e, |tp| {
            tp.path_sig().hash(h);
            tp.path.len().hash(h);
            debug_of(h, &tp.warnings);
        })
        .hash(h);
    });
    let tool = model::find_by_name(world, &op.tool);
    part("tool", &|h| debug_of(h, &tool.as_ref().map(|t| model::tool_of(world, t))));
    part("holder", &|h| debug_of(h, &tool.as_ref().map(|t| crate::tool_body::body_of(world, t))));
    part("neck", &|h| {
        if let Some((t, def)) = tool.as_ref().and_then(|t| model::tool_of(world, t).map(|d| (t, d))) {
            debug_of(h, &crate::tool_cutter::neck_of(world, t, &def));
        }
    });
    part("machine", &|h| debug_of(h, &crate::machine::of_setup(world, op.setup.as_deref())));
    part("smoothing", &|h| debug_of(h, &crate::smoothing::deviation_of(world, &op)));
    part("table", &|h| debug_of(h, &fixture::table_box(world, op.setup.as_deref())));
    let steel = fixture::tagged(world, op.setup.as_deref());
    part("fixture name", &|h| steel.iter().for_each(|(n, _)| n.hash(h)));
    part("fixture definition", &|h| steel.iter().for_each(|(_, f)| debug_of(h, &fixture::def_of(world, f))));
    part("fixture error", &|h| {
        steel.iter().for_each(|(_, f)| {
            debug_of(h, &crate::model_fidelity::chord_of(world, f));
            fixture::profile_collision_chord_error(world, f).to_bits().hash(h);
        });
    });
    part("fixture shape", &|h| steel.iter().for_each(|(_, f)| model::facets_of(world, f).map(|tris| facets_hash(&tris)).hash(h)));
    part("fixture pose", &|h| steel.iter().for_each(|(_, f)| debug_of(h, &model::transform_of(world, f))));
    out
}

/// The steel of one setup as the post reads it: `fixture::for_each_workholding_box` (each box with its name
/// and whether it is fixed, the table last) and `fixture::meshes_for`.
struct Steel {
    rows: Vec<(String, FixtureBox, bool)>,
    turning: Vec<FixtureBox>,
    fixed: Vec<FixtureBox>,
    meshes: Vec<MeshedFixture>,
}

impl Steel {
    fn of(world: &World, setup: Option<&str>) -> Steel {
        let mut rows = Vec::new();
        fixture::for_each_workholding_box(world, setup, |name, b, fixed| rows.push((name.to_owned(), b, fixed)));
        let turning = rows.iter().filter(|r| !r.2).map(|r| r.1).collect();
        let fixed = rows.iter().filter(|r| r.2).map(|r| r.1).collect();
        Steel { rows, turning, fixed, meshes: fixture::meshes_for(world, setup) }
    }

    /// The most facets of one mesh.
    fn most_facets(&self) -> u64 {
        self.meshes.iter().map(|m| m.triangles().len() as u64).max().unwrap_or(0)
    }

    /// The moves of `path` that come near a box: the cost limit reads this.
    fn near_moves(&self, path: &crate::cl::Toolpath) -> u64 {
        let near = |b: &FixtureBox, p: crate::geometry::Point3| {
            p.x >= b.min.x - NEAR_MM && p.x <= b.max.x + NEAR_MM && p.y >= b.min.y - NEAR_MM && p.y <= b.max.y + NEAR_MM && p.z >= b.min.z - NEAR_MM && p.z <= b.max.z + NEAR_MM
        };
        path.moves.iter().filter(|m| self.rows.iter().any(|(_, b, _)| near(b, m.from) || near(b, m.to))).count() as u64
    }

    /// Which rows the post gate would name for `path`, or `None` for no verdict. The post's own call over all
    /// steel together: no hit, no row named. Else each row alone, as `live_messages` names them, and each hit
    /// of the whole must be one that a single row reproduces: a joint hit names no row, so nothing is proved.
    fn struck(&self, world: &World, e: &flecs_ecs::prelude::Entity, op: &Operation, path: &crate::cl::Toolpath) -> Option<Vec<bool>> {
        let all = crate::fixture_struck::op_hits_at(world, Some(e), op, path, &self.turning, &self.fixed, &self.meshes).ok()?;
        let mut struck = vec![false; self.rows.len()];
        if all.is_empty() {
            return Some(struck);
        }
        let mut singles = Vec::with_capacity(self.rows.len());
        for (i, (_, b, fixed)) in self.rows.iter().enumerate() {
            // The mesh only where the full walk reads it so: one box, one mesh.
            let twins = self.rows.iter().filter(|r| r.1 == *b).count();
            let mut owners = self.meshes.iter().filter(|m| m.aabb == *b);
            let mesh = match (twins, owners.next(), owners.next()) {
                (1, Some(m), None) => Some(m),
                _ => None,
            };
            let one = crate::fixture_struck::single_fixture_hits(world, Some(e), op, path, b, *fixed, mesh).ok()?;
            struck[i] = !one.is_empty();
            singles.push(one);
        }
        all_explained(&all, &singles).then_some(struck)
    }
}

/// Whether each hit of the whole is one that at least one single fixture reproduces. A hit that none does is a
/// joint hit (or one of steel that moved): it names no fixture, so nothing is proved clear.
fn all_explained(all: &[crate::verify::Warning], singles: &[Vec<crate::verify::Warning>]) -> bool {
    all.iter().all(|hit| singles.iter().any(|one| one.contains(hit)))
}

/// The shifts of the enabled copies past copy 1 of the one pattern folder that copies `op_name`: none outside a
/// folder. `None` for an operation in two folders (the post refuses it).
fn copy_shifts(world: &World, op_name: &str) -> Option<Vec<[f64; 3]>> {
    let mut own = folders_of(world, op_name).into_iter().filter(|d| !d.suppressed);
    let Some(def) = own.next() else { return Some(Vec::new()) };
    if own.next().is_some() {
        return None;
    }
    Some(crate::pattern_folder::enabled_offsets(&def).into_iter().map(|(_, o)| o).filter(|o| *o != [0.0; 3]).collect())
}

/// The tagged fixtures of the setup of operation `op_name` that the post gate
/// would not name for it, in name order. The machine table is never listed (it
/// is not drawn). No verdict (an empty list) for each doubt of the module doc.
#[must_use]
pub fn clear_of(world: &World, op_name: &str) -> Vec<String> {
    clear_names(world, op_name).unwrap_or_default()
}

fn clear_names(world: &World, op_name: &str) -> Option<Vec<String>> {
    let e = model::find_by_name(world, op_name)?;
    let op = model::operation_of(world, &e)?;
    if op.suppressed || operation::status_of(world, &e) != OpStatus::Ok || fixture::turns_about_axis(&op.params) {
        return None;
    }
    let shifts = copy_shifts(world, op_name)?;
    // The length first: a long path is not cloned.
    let moves = model::with_toolpath(world, &e, |tp| tp.path.len()).filter(|n| *n > 0)?;
    if moves.saturating_mul(1 + shifts.len()) > MAX_MOVES {
        return None;
    }
    let cache = model::toolpath_of(world, &e)?;
    // An operation that turns work along a trunnion chain is judged by the post along its track.
    if !matches!(fixture::turning_chain_at(world, Some(&e), &op, &cache.path), Ok(None)) {
        return None;
    }
    let steel = Steel::of(world, op.setup.as_deref());
    let mut paths = vec![std::borrow::Cow::Borrowed(&cache.path)];
    for shift in &shifts {
        paths.push(std::borrow::Cow::Owned(crate::cl::transform::copies(&cache.path, &[*shift], 0.0).ok()?));
    }
    let mut work = 0_u64;
    for path in &paths {
        work = work.saturating_add(steel.near_moves(path).saturating_mul(NEAR_BASE.saturating_add(steel.most_facets())));
        if work > MAX_NEAR_WORK {
            return None;
        }
    }
    let mut struck = vec![false; steel.rows.len()];
    for path in &paths {
        for (s, now) in struck.iter_mut().zip(steel.struck(world, &e, &op, path)?) {
            *s |= now;
        }
    }
    let tagged: Vec<String> = fixture::tagged(world, op.setup.as_deref()).into_iter().map(|(n, _)| n).collect();
    Some(
        steel
            .rows
            .iter()
            .zip(struck)
            .filter(|((name, ..), hit)| !hit && name != MACHINE_TABLE && tagged.contains(name))
            .map(|((name, ..), _)| name.clone())
            .collect(),
    )
}

#[cfg(test)]
#[path = "fixture_clear_tests.rs"]
mod tests;
