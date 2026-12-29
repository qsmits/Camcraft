//! The path of each copy of a pattern folder against the finished parts that
//! stand at the other copies (#9434).
//!
//! Provenance: our own law (`docs/decisions/9434-copy-cuts-next-part.md`)
//! over the swept solid test of `verify::solid`; the spacing of parts in one
//! block as general machining practice. No vendor material consulted.
//!
//! The path is planned one time, at copy 1, and the program simulation cuts
//! copy 1 only. With less than the cutter between two parts, each copy cut the
//! wall of the next part, and the program posted.
//!
//! ## The law
//!
//! Only the distance between the copy that cuts and the copy that is hit
//! counts, so equal distances of a grid are read one time.
//!
//! - **The model where it is drawn** is really there. The path of each enabled
//!   copy is read against it.
//! - **The model at a different copy** is there only when the folder repeats
//!   whole parts. A folder can also repeat a feature of one plate (a row of
//!   pockets); the moved plate is then solid where the other pocket is. So the
//!   model is read at a different copy only if the two places are apart.
//! - **What is a gouge.** In a part that stands apart: any cut. In the plate
//!   that the copy itself works on: a cut in metal that is not there at copy 1
//!   as well (`verify::SameMetal`). That covers a chamfer, a mark, a thread
//!   and the flats of a drawn hole with no list of kinds, and it holds a copy
//!   that stands beside its edge.

use flecs_ecs::prelude::World;

use super::job::collect_one;
use super::material::GOUGE_TOL;
use super::{OpParams, SrcRef};
use crate::cl::Toolpath;
use crate::cl::transform::copies;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::ARC_FIT_TOL;
use crate::pattern_folder::enabled_offsets;
use crate::schema::{Operation, PatternDef, PatternKind};
use crate::verify::{self, Cutter, Warning};

/// Sample spacing on an arc in a vertical plane, mm (`generate::contain_into`).
const STEP: f64 = 0.25;
/// Two boxes are apart when they share no more than this, mm.
const APART: f64 = 1e-6;
/// The step between two depths that a message tells apart. No verdict uses it.
const RATIO: f64 = 1.25;
/// The most moves of joined copies in one reading.
const JOINED: usize = 200_000;
/// The most refusals of one operation: a folder that is too close hits at
/// each copy, and the first ones say what to change.
const MOST: usize = 12;

/// One finished part of the setup.
struct Part {
    name: String,
    /// In the frame of the judge.
    facets: Vec<Triangle>,
    /// Where it is drawn, in the setup.
    bounds: Bounds,
    /// The operation works on it, so each copy has one.
    own: bool,
}

/// The least and the greatest X, Y and Z.
#[derive(Clone, Copy)]
struct Bounds([f64; 3], [f64; 3]);

impl Bounds {
    fn of(points: impl Iterator<Item = Point3>) -> Option<Self> {
        let mut out: Option<Self> = None;
        for p in points {
            let p = [p.x, p.y, p.z];
            let b = out.get_or_insert(Self(p, p));
            for (k, v) in p.into_iter().enumerate() {
                b.0[k] = b.0[k].min(v);
                b.1[k] = b.1[k].max(v);
            }
        }
        out
    }

    fn moved(self, by: [f64; 3]) -> Self {
        Self(
            [0, 1, 2].map(|k| self.0[k] + by[k]),
            [0, 1, 2].map(|k| self.1[k] + by[k]),
        )
    }

    fn same(self, o: Self) -> bool {
        (0..3).all(|k| {
            (self.0[k] - o.0[k]).abs() <= GOUGE_TOL && (self.1[k] - o.1[k]).abs() <= GOUGE_TOL
        })
    }

    /// Whether the two share more than `slack` on each of the first `axes`.
    fn shares(self, o: Self, axes: usize, slack: f64) -> bool {
        (0..axes).all(|k| self.1[k].min(o.1[k]) - self.0[k].max(o.0[k]) > slack)
    }
}

/// A distance between two copies that are both cut: the part at copy `hit`, as
/// copy `cuts` meets it.
struct Pair {
    cuts: u32,
    hit: u32,
    by: [f64; 3],
}

/// The distances between the enabled copies, each with the first pair that has
/// it. Copy 1 as the one that is hit is not here: the model is drawn there.
fn pairs(def: &PatternDef, read: impl Fn([f64; 3]) -> bool) -> Vec<Pair> {
    let step = |dir: [f64; 3], by: f64| [dir[0] * by, dir[1] * by, 0.0]; // as `pattern_folder::offsets`
    let (across, a, down, d) = match def.kind {
        PatternKind::Linear {
            dir,
            count,
            spacing,
        } => (count, step(dir, spacing), 1, [0.0; 3]),
        PatternKind::Grid {
            dir1,
            count1,
            spacing1,
            dir2,
            count2,
            spacing2,
        } => (count1, step(dir1, spacing1), count2, step(dir2, spacing2)),
    };
    let (across, down) = (i64::from(across), i64::from(down));
    let number = |i: i64, j: i64| {
        let inside = (0..across).contains(&i) && (0..down).contains(&j);
        let n = inside
            .then(|| u32::try_from(j * across + i + 1).ok())
            .flatten()?;
        (!def.disabled_instances.contains(&n)).then_some(n)
    };
    let mut out = Vec::new();
    for (dj, di) in (1 - down..down).flat_map(|dj| (1 - across..across).map(move |di| (dj, di))) {
        let by = [0, 1, 2].map(|k| a[k] * di as f64 + d[k] * dj as f64);
        if (di, dj) == (0, 0) || !read(by) {
            continue;
        }
        let pair = (0..down)
            .flat_map(|j| (0..across).map(move |i| (i, j)))
            .find_map(|(i, j)| Some((number(i, j)?, number(i + di, j + dj).filter(|n| *n != 1)?)));
        if let Some((cuts, hit)) = pair {
            out.push(Pair { cuts, hit, by });
        }
    }
    out
}

/// The finished parts of the setup.
fn parts(world: &World, op: &Operation) -> Vec<Part> {
    let named: Vec<&str> = match &op.src {
        SrcRef::Stock => Vec::new(),
        SrcRef::Entity(n) => vec![n.as_str()],
        SrcRef::Selection(items) => items.iter().map(|g| g.entity.as_str()).collect(),
    };
    let skip = crate::stock_source::stock_only_model(world);
    let mut out: Vec<Part> = crate::model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| crate::stock_source::judged(world, e, skip))
        .filter_map(|(name, e)| {
            let facets = crate::setup_align::facets_in(world, &e, op.setup.as_deref())?;
            let bounds = Bounds::of(facets.iter().flat_map(|t| [t.a, t.b, t.c]))?;
            let own = named.contains(&name.as_str());
            Some(Part {
                name,
                facets,
                bounds,
                own,
            })
        })
        .collect();
    // The stock or a sketch as the source: the copy repeats each part.
    if !out.iter().any(|p| p.own) {
        out.iter_mut().for_each(|p| p.own = true);
    }
    out
}

/// No verdict: the tool or the mesh gives no solid, or the path cannot move.
struct Unread;

/// A move of the path and the deepest level at which it is still in the part.
type Deep = (usize, usize);

/// A copy and how far it stands from copy 1.
type Shift = (u32, [f64; 3]);

/// The solid law over one path, at a ladder of depths.
struct Judge<'a> {
    path: &'a Toolpath,
    cutter: &'a Cutter,
    /// The moves carry a tool axis: copies are not joined, for the pose of the
    /// last move of one is not the start of the next.
    posed: bool,
    levels: Vec<f64>,
}

impl Judge<'_> {
    fn moved(&self, by: [f64; 3]) -> Result<Toolpath, Unread> {
        copies(self.path, &[by], 0.0)
            .ok()
            .filter(|p| p.moves.len() == self.path.moves.len())
            .ok_or(Unread)
    }

    fn hits(&self, path: &Toolpath, facets: &[Triangle], allow: f64) -> Result<Vec<usize>, Unread> {
        let law = verify::SolidLaw {
            step: STEP,
            allow,
            hole_walls: false,
        };
        let at = |w| match w {
            Warning::Gouge { at } | Warning::RapidInPart { at } | Warning::ShankHit { at, .. } => {
                Ok(at)
            }
            _ => Err(Unread),
        };
        verify::solid_hits(path, facets, self.cutter, &law)
            .into_iter()
            .map(at)
            .collect()
    }

    /// The moves of the path, moved by `by`, that enter `facets`.
    fn depths(&self, facets: &[Triangle], by: [f64; 3]) -> Result<Vec<Deep>, Unread> {
        let path = self.moved(by)?;
        let mut out: Vec<Deep> = Vec::new();
        for (level, allow) in self.levels.iter().enumerate() {
            let hits = self.hits(&path, facets, *allow)?;
            if hits.is_empty() {
                break;
            }
            if level == 0 {
                out = hits.into_iter().map(|m| (m, 0)).collect();
            } else {
                out.iter_mut()
                    .filter(|(m, _)| hits.binary_search(m).is_ok())
                    .for_each(|row| row.1 = level);
            }
        }
        Ok(out)
    }

    /// Which of `shifts` enter `facets`: the copies are read as one path, so
    /// the mesh of a large plate is indexed one time and not for each.
    fn enter(&self, facets: &[Triangle], shifts: &[Shift]) -> Result<Vec<Shift>, Unread> {
        let each = self.path.moves.len().max(1);
        let group = if self.posed {
            1
        } else {
            (JOINED / each).max(1)
        };
        let mut out = Vec::new();
        for some in shifts.chunks(group) {
            let mut joined = Toolpath {
                moves: Vec::with_capacity(each * some.len()),
                ..self.path.clone()
            };
            for (_, by) in some {
                joined.moves.extend(self.moved(*by)?.moves);
            }
            let mut found: Vec<usize> = self
                .hits(&joined, facets, self.levels[0])?
                .into_iter()
                .map(|m| m / each)
                .collect();
            found.dedup();
            out.extend(found.into_iter().filter_map(|k| some.get(k).copied()));
        }
        Ok(out)
    }

    /// The first move of each of `shifts` that enters metal of `facets` which
    /// is not in `home`, the parts as copy 1 meets them.
    fn elsewhere(
        &self,
        facets: &[Triangle],
        home: &[Triangle],
        shifts: &[Shift],
    ) -> Result<Vec<(u32, usize)>, Unread> {
        let mut metal =
            verify::SameMetal::new(facets, home, self.cutter, self.levels[0]).ok_or(Unread)?;
        let first = |(n, by): &Shift| {
            Ok(metal
                .extra(self.path, *by)
                .ok_or(Unread)?
                .first()
                .map(|m| (*n, *m)))
        };
        shifts
            .iter()
            .map(first)
            .filter_map(Result::transpose)
            .collect()
    }
}

/// The refusals of the member `name` of the folder `def`: each enabled copy
/// whose path cuts a finished part that is not its own. `label` and `folder`
/// are the shown names.
pub(crate) fn copy_part_problems(
    world: &World,
    (name, op, path): (&str, &Operation, &Toolpath),
    def: &PatternDef,
    (label, folder): (&str, &str),
) -> Vec<String> {
    let mut parts = parts(world, op);
    let ends = path
        .moves
        .iter()
        .flat_map(|m| m.segments3(ARC_FIT_TOL))
        .flat_map(|(a, b)| [a, b]);
    let Some(run) = Bounds::of(ends).filter(|_| !parts.is_empty()) else {
        return Vec::new();
    };
    let job = match crate::rest::as_alone(|| collect_one(world, op, name)) {
        Ok(j) => j,
        Err(e) => {
            return vec![format!(
                "{label} ({folder}): its copies cannot be checked against the parts: {e}"
            )];
        }
    };
    let geom = job.tool.geom();
    let stack = crate::tool_body::stack(&geom, job.body.as_ref()).with_neck(job.neck.clone());
    let cutter = Cutter::of(&job.tool).with_body(&geom, &stack);
    let cutter = super::thread_op::root_cutter(cutter, &job.tool, &job.params);
    let wide = stack.bands.iter().chain(&stack.neck).map(|b| b.r).fold(
        cutter
            .radius
            .max(cutter.shank_radius)
            .max(geom.holder_radius),
        f64::max,
    );
    let long = stack
        .top
        .max(geom.flute_len + geom.shank_len + geom.holder_len);
    // What the assembly can touch along the path: any way round for a turned tool.
    let turned = path.moves.iter().any(|m| m.axis.is_some());
    let grow = if turned || job.frame.is_some() {
        [wide + long; 3]
    } else {
        [wide, wide, long]
    };
    let reach = Bounds(
        [0, 1, 2].map(|k| run.0[k] - grow[k]),
        [0, 1, 2].map(|k| run.1[k] + grow[k]),
    );

    // The judge works in the frame of a tilted operation, as generation does.
    let frame = job.frame.as_ref();
    let local = frame.map(|f| super::kept_rejudge::local_path(f, path));
    if let Some(f) = frame {
        parts
            .iter_mut()
            .for_each(|p| p.facets = f.local_facets(&p.facets));
    }
    let turn = |v: [f64; 3]| {
        frame.map_or(v, |f| {
            let (o, p) = (
                f.to_local(Point3::new(0.0, 0.0, 0.0)),
                f.to_local(Point3::new(v[0], v[1], v[2])),
            );
            [p.x - o.x, p.y - o.y, p.z - o.z]
        })
    };
    let floor =
        verify::excess_floor_for(GOUGE_TOL, job.material.excess, job.material.file_tolerance)
            .unwrap_or(GOUGE_TOL);
    let ladder = std::iter::successors(Some(floor * RATIO), |v| Some(v * RATIO))
        .take_while(|v| *v < wide.max(1.0));
    let levels = std::iter::once(floor).chain(ladder).collect();
    let judge = Judge {
        path: local.as_ref().unwrap_or(path),
        cutter: &cutter,
        posed: turned && frame.is_none(),
        levels,
    };

    let mut out = Vec::new();
    let at = |copy: u32| format!("{label} copy {copy} ({folder})");
    let unread = |who: &str, what: &str| {
        format!(
            "{who}: its path cannot be checked against {what} - the tool or the model gives no solid to check"
        )
    };
    // The moves of a tilted path are its chords here: no number is said.
    let place = |m: usize| {
        if frame.is_some() {
            String::new()
        } else {
            format!(" (move {m})")
        }
    };
    let refuse = |who: &str, what: &str, hits: &[Deep]| {
        let (m, level) = hits
            .iter()
            .copied()
            .reduce(|a, b| if b.1 > a.1 { b } else { a })?;
        // A buried tip is a hit at each allowance (`SolidIndex::hits_lo`): the last one is not a depth.
        let deep = judge
            .levels
            .get(level)
            .filter(|_| level + 1 < judge.levels.len());
        let deep = deep.map_or(String::new(), |d| format!(" {d:.2} mm or more"));
        let at = place(m);
        Some(format!(
            "{who}: the tool goes{deep} into {what}{at} - use a larger spacing or a smaller tool, or switch one of the copies off"
        ))
    };

    // The parts where they are drawn.
    let copy_one_on = !def.disabled_instances.contains(&1);
    let plate_read = matches!(op.params, OpParams::Finish3D { .. }); // its envelope reads the drawn plate (#7262)
    let mut home: Vec<Triangle> = Vec::new();
    for part in &parts {
        let what = if part.own {
            format!("the part '{}' at copy 1", part.name)
        } else {
            format!("the part '{}'", part.name)
        };
        let on_plate = |by: [f64; 3]| {
            parts
                .iter()
                .any(|p| p.own && p.bounds.moved(by).shares(part.bounds, 2, APART))
        };
        let shifts: Vec<Shift> = enabled_offsets(def)
            .into_iter()
            .filter(|(_, by)| *by != [0.0; 3] && reach.moved(*by).shares(part.bounds, 3, 0.0))
            .filter(|(_, by)| {
                !part.own
                    || if on_plate(*by) {
                        !plate_read
                    } else {
                        copy_one_on
                    }
            })
            .collect();
        // A part of its own counts as the plate only where it stands exactly as the copy's part would.
        let stands_in = |by: [f64; 3]| {
            parts
                .iter()
                .any(|p| p.own && p.bounds.moved(by).same(part.bounds))
        };
        let near: Vec<Shift> = shifts.iter().map(|(n, by)| (*n, turn(*by))).collect();
        let plated = |copy: u32| {
            shifts.iter().any(|(n, by)| {
                *n == copy
                    && if part.own {
                        on_plate(*by)
                    } else {
                        stands_in(*by)
                    }
            })
        };
        let read = judge.enter(&part.facets, &near).and_then(|found| {
            let (plate, apart): (Vec<Shift>, Vec<Shift>) =
                found.into_iter().partition(|(n, _)| plated(*n));
            if plate.is_empty() {
                return Ok((Vec::new(), apart));
            }
            if home.is_empty() {
                home = parts
                    .iter()
                    .filter(|p| p.own)
                    .flat_map(|p| p.facets.iter().copied())
                    .collect();
            }
            Ok((judge.elsewhere(&part.facets, &home, &plate)?, apart))
        });
        let Ok((plate, apart)) = read else {
            out.push(unread(&format!("{label} ({folder})"), &what));
            continue;
        };
        for (copy, m) in plate {
            let (who, at) = (at(copy), place(m));
            out.push(format!("{who}: the tool cuts metal of {what}{at} that is not there at copy 1 - make the spacing that of the model, or switch the copy off"));
        }
        for (copy, by) in apart {
            // Again for this copy alone: a joined path has the cycles of the first copy only.
            match judge.depths(&part.facets, by) {
                Ok(hits) => out.extend(refuse(&at(copy), &what, &hits)),
                Err(Unread) => out.push(unread(&at(copy), &what)),
            }
        }
        if out.len() >= MOST {
            out.truncate(MOST);
            return out;
        }
    }

    // The parts of the other copies, where the folder repeats whole parts.
    for part in parts.iter().filter(|p| p.own) {
        let apart = |by: [f64; 3]| {
            !parts
                .iter()
                .any(|p| p.own && p.bounds.shares(part.bounds.moved(by), 2, APART))
        };
        for pair in pairs(def, |by| {
            apart(by) && reach.shares(part.bounds.moved(by), 3, 0.0)
        }) {
            if out.len() >= MOST {
                return out;
            }
            let what = format!("the part '{}' at copy {}", part.name, pair.hit);
            match judge.depths(&part.facets, turn(pair.by.map(|v| -v))) {
                Ok(hits) => out.extend(refuse(&at(pair.cuts), &what, &hits)),
                Err(Unread) => out.push(unread(&at(pair.cuts), &what)),
            }
        }
    }
    out
}
