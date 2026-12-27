//! What CamCraft placed, as it stood then: a built-in vise that was put on the stock,
//! the steel in it, and the stock. A vise goes with a changed stock
//! (`commands::vise_follow`) only while the document still reads so, number for number.
//!
//! - **One reader** ([`Fit::now`]) writes the record and answers the question, so no
//!   door that moves something has to know of the record.
//! - **Each input of a placement is in it**: the place, the sizes and the very mesh of
//!   the vise and of each thing between its jaws, and the surface of the stock.
//! - **Not in it**: names, the setup, and the words of the user on a seat.
//! - Numbers and sums only: the record is small in the file, and an older build
//!   ignores it.
//!
//! Provenance: our own design; the sum is FNV-1a (Fowler, Noll, Vo; public domain).

use flecs_ecs::prelude::{Entity, World};
use serde::{Deserialize, Serialize};

use crate::accessory::Accessory;
use crate::fixture_clash::{PENETRATION_MM, Solid, place};
use crate::geometry::{Point3, Triangle, cube};
use crate::held_stock::{self, Plan, TOL};
use crate::schema::{FixtureDef, Location};
use crate::vise::ViseParams;
use crate::{fixture, model, setup, vise_grip};

/// Less than this is the rounding of a sum, in a place (mm) and in a turn.
const DUST: f64 = 1e-9;

/// See the module.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fit {
    vise: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    steel: Vec<Vec<f64>>,
    stock: [f64; 2],
}

impl Fit {
    /// The built-in vise `name` as it stands now. `None`: it is no built-in vise, it is
    /// tilted, it stands on the grid of a plate, or its stock is not known.
    #[must_use]
    pub fn now(world: &World, name: &str) -> Option<Self> {
        let e = model::find_by_name(world, name)?;
        let def = fixture::def_of(world, &e)?;
        let at = model::transform_of(world, &e).unwrap_or_default();
        if def.plate.mount.is_some() || def.vise.is_none() || Plan::of(&at).is_none() {
            return None;
        }
        let mut steel: Vec<Vec<f64>> = between(world, name).into_iter().map(|(_, e)| numbers(world, &e)).collect::<Option<_>>()?;
        steel.sort_by(|a, b| a.iter().zip(b).map(|(a, b)| a.total_cmp(b)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal));
        Some(Self { vise: numbers(world, &e)?, steel, stock: stock_print(world, def.setup.as_deref())? })
    }

    /// Does `name` still stand as CamCraft placed it?
    #[must_use]
    pub fn stands(world: &World, name: &str) -> bool {
        let said = model::find_by_name(world, name).and_then(|e| fixture::def_of(world, &e)).and_then(|d| d.fitted);
        said.zip(Self::now(world, name)).is_some_and(|(said, now)| said.same(&now))
    }

    /// The same numbers, but for the rounding of a sum: a place form that is applied
    /// with the numbers that stand there moves nothing. The sums are whole numbers.
    fn same(&self, o: &Self) -> bool {
        let same = |a: &[f64], b: &[f64]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= DUST);
        same(&self.vise, &o.vise) && same(&self.stock, &o.stock) && self.steel.len() == o.steel.len() && self.steel.iter().zip(&o.steel).all(|(a, b)| same(a, b))
    }
}

/// The place of a fixture, and the sum of its sizes and of its mesh.
fn numbers(world: &World, e: &Entity) -> Option<Vec<f64>> {
    let def = fixture::def_of(world, e)?;
    let at = model::transform_of(world, e).unwrap_or_default();
    let mut sum = Sum::default();
    sum.bytes(format!("{:?} {:?} {:?} {:?}", def.vise, def.accessory, def.mod_jaw, def.profile).as_bytes());
    sum.facets(&model::facets_of(world, e)?);
    let mut out = vec![at.pos.x, at.pos.y, at.pos.z];
    out.extend(at.rot);
    out.extend(sum.halves());
    Some(out)
}

/// Two numbers that change with the shape or the place of the stock that `declared`
/// holds: its own surface, or the material that the setups before it leave.
#[must_use]
pub fn stock_print(world: &World, declared: Option<&str>) -> Option<[f64; 2]> {
    let mut sum = Sum::default();
    if held_stock::taken(world, declared).is_none() {
        sum.facets(&model::world_facets(world, &setup::stock_entity(world, declared)?)?);
        return Some(sum.halves());
    }
    let held = held_stock::rough(world, declared).ok()??;
    let all = held.whole().ok()?;
    sum.points([all.min, all.max]);
    for column in held.columns() {
        sum.bytes(&column.len().to_le_bytes());
        column.iter().for_each(|(lo, hi)| [lo, hi].iter().for_each(|v| sum.bytes(&v.to_bits().to_le_bytes())));
    }
    Some(sum.halves())
}

struct Sum(u64);

impl Default for Sum {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Sum {
    fn bytes(&mut self, all: &[u8]) {
        for b in all {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn points(&mut self, all: impl IntoIterator<Item = Point3>) {
        for p in all {
            [p.x, p.y, p.z].iter().for_each(|v| self.bytes(&v.to_bits().to_le_bytes()));
        }
    }

    fn facets(&mut self, all: &[Triangle]) {
        self.points(all.iter().flat_map(|t| [t.a, t.b, t.c]));
    }

    /// The sum as two numbers that a file holds exactly.
    fn halves(&self) -> [f64; 2] {
        [f64::from((self.0 >> 32) as u32), f64::from(self.0 as u32)]
    }
}

/// Is the mesh of `e` the one that its record as a built-in vise or accessory gives? An
/// import over a built-in vise puts another shape in its place, and a change of the jaws
/// would take that shape away.
#[must_use]
pub fn is_generated(world: &World, e: &Entity) -> bool {
    let Some(def) = fixture::def_of(world, e) else { return false };
    let own = match (&def.vise, &def.accessory) {
        (Some(p), _) => p.mesh(),
        (None, Some(a)) => a.mesh(),
        _ => return false,
    };
    own.ok().zip(model::facets_of(world, e)).is_some_and(|(own, now)| own[..] == now[..])
}

/// The fixtures of the setup that reach into the room between the jaws of the upright
/// built-in vise `name`, whatever they are.
#[must_use]
pub fn between(world: &World, name: &str) -> Vec<(String, Entity)> {
    let Some(e) = model::find_by_name(world, name) else { return Vec::new() };
    let Some(FixtureDef { vise: Some(p), setup, .. }) = fixture::def_of(world, &e) else { return Vec::new() };
    let at = model::transform_of(world, &e).unwrap_or_default();
    let Some(plan) = Plan::of(&at) else { return Vec::new() };
    let room = room(&p, &at);
    let walls = Solid::new(&room);
    let others = fixture::tagged(world, setup.as_deref()).into_iter().filter(|(n, _)| n != name);
    others
        .filter(|(_, o)| {
            let Some(steel) = model::world_facets(world, o) else { return false };
            let solid = Solid::new(&steel);
            // A pair that stands along the jaws fills their gap wall to wall: its own box
            // says it, to the last contact.
            let bars = matches!(fixture::def_of(world, o).and_then(|d| d.accessory), Some(Accessory::Parallels { .. }));
            if bars { in_box(&p, &at, &plan, &steel) } else { solid.unread(&walls, PENETRATION_MM) || solid.clash(&walls, PENETRATION_MM).is_some() }
        })
        .collect()
}

/// The room between the jaws: from the vise floor to the jaw tops.
fn spans(p: &ViseParams, at: &Location) -> [(f64, f64); 3] {
    let wide = p.width.max(p.jaw_width);
    [vise_grip::around(0.0, wide), vise_grip::jaws(p), (at.pos.z - p.seat_height(), at.pos.z + vise_grip::jaw_reach(p))]
}

fn room(p: &ViseParams, at: &Location) -> Vec<Triangle> {
    let [x, y, z] = spans(p, at);
    let up = |z: f64| z - at.pos.z;
    cube(Point3::new(x.0, y.0, up(z.0)), Point3::new(x.1, y.1, up(z.1))).facets.iter().map(|t| place(*t, *at)).collect()
}

fn in_box(p: &ViseParams, at: &Location, plan: &Plan, steel: &[Triangle]) -> bool {
    let mut out = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for q in steel.iter().flat_map(|t| [t.a, t.b, t.c]) {
        let (along, across) = plan.local(q.x, q.y);
        for (o, v) in out.iter_mut().zip([along, across, q.z]) {
            *o = (o.0.min(v), o.1.max(v));
        }
    }
    out.iter().zip(spans(p, at)).all(|(a, b)| a.1.min(b.1) - a.0.max(b.0) > TOL)
}
