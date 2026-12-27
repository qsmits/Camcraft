//! What stands true of each built-in vise of a setup (`seat_check`): how wide the stock
//! is between its jaws, how much of it they hold, and on what it lies. A page, a turn
//! and a follow read the hold here and nowhere else.
//!
//! - **The check has the first word.** Each finding of [`super::findings`] on the vise,
//!   or on the steel in it, is in [`ViseFact::found`].
//! - **A good word claims little** ([`ViseFact::sound`]): no finding, a plain box, and a
//!   vise that stands as CamCraft placed it. Else the numbers of the vise stand alone.
//! - **The same reads**: the jaws, the steel between them and the faces of the stock
//!   come from the functions of the check, with the same contact.
//! - **All vises of the setup**: a vise that holds nothing is spare, as the check has it.
//!
//! Provenance: our own reading of our own check.

use flecs_ecs::prelude::World;

use super::shims;
use super::steel::steel_of;
use super::vise_seat::{gaps, touches};
use super::{Finding, Level, Scene, findings, soft};
use crate::held_stock::{self, Plan, TOL};
use crate::vise_grip::{self, around};
use crate::{model, setup, vise_print};

/// One built-in vise, as it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct ViseFact {
    pub vise: String,
    /// Nothing of the stock is between its jaws: it holds nothing.
    pub spare: bool,
    pub tilted: bool,
    /// The width of the stock between the jaws, at the height of the jaws.
    pub wide: Option<f64>,
    /// How far the top of the stock stands over the jaws.
    pub above: Option<f64>,
    /// What stands between the jaws, whatever it is.
    pub steel: Vec<String>,
    /// How the vise has the stock; `None` when a jaw does not touch, or it lies on nothing.
    pub seat: Option<Seat>,
    /// It stands as CamCraft placed it, and nothing changed since (`vise_print`).
    pub placed: bool,
    /// The setup starts from a plain box of its own. The lowest face of any other stock
    /// between the jaws does not say what carries it.
    pub plain: bool,
    /// What the check says of the vise and of the steel in it.
    pub found: Vec<Finding>,
}

/// The two jaws touch the stock.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    /// How much of the height of the stock stands between the jaws, mm.
    pub grip: f64,
    pub on: On,
}

/// What carries the stock in the vise.
#[derive(Clone, Debug, PartialEq)]
pub enum On {
    Floor,
    /// The step of the jaws.
    Step,
    /// Parallels or a block of this height.
    Steel { names: Vec<String>, height: f64 },
    /// Nothing: the user said that the part hangs in the jaws at this height.
    Hangs,
}

impl ViseFact {
    /// How the vise has the stock, for a good word on it: only of a plain box that
    /// CamCraft put into it, while nothing changed since and the check has nothing to say
    /// against it. Of each other hold nobody says that it is right.
    #[must_use]
    pub fn sound(&self) -> Option<&Seat> {
        self.seat.as_ref().filter(|_| self.placed && self.plain && self.found.is_empty())
    }

    /// What holds the post here, a question to the eye of the user apart.
    #[must_use]
    pub fn held(&self) -> Option<&Finding> {
        self.found.iter().find(|f| f.level == Level::Hold && !f.by_eye())
    }
}

/// Each built-in vise of the setup `declared` (`None`: a document that names no setup).
#[must_use]
pub fn vise_facts(world: &World, declared: Option<&str>) -> Vec<ViseFact> {
    let tagged = steel_of(world, declared);
    if tagged.iter().all(|s| s.def.vise.is_none()) {
        return Vec::new();
    }
    let setup = setup::effective(world, declared).unwrap_or_default();
    let said: Vec<Finding> = findings(world).into_iter().filter(|f| f.setup == setup).collect();
    let held = held_stock::standing(world, declared).ok().flatten().and_then(|h| h.whole().ok().map(|all| (h, all)));
    let plain = plain_box(world, declared);
    let bare = |s: &super::steel::Steel| ViseFact {
        vise: s.name.clone(),
        spare: false,
        tilted: Plan::of(&s.at).is_none(),
        wide: None,
        above: None,
        steel: vise_print::between(world, &s.name).into_iter().map(|(n, _)| n).collect(),
        seat: None,
        placed: vise_print::Fit::stands(world, &s.name),
        plain,
        found: Vec::new(),
    };
    let mut out: Vec<ViseFact> = tagged.iter().filter(|s| s.def.vise.is_some()).map(bare).collect();
    if let Some((held, all)) = held {
        let scene = Scene { world, held, all, tagged, setup, word: None };
        out.iter_mut().for_each(|f| read(&scene, f));
    }
    for f in &mut out {
        f.found = said.iter().filter(|s| s.fixture == f.vise || f.steel.contains(&s.fixture)).cloned().collect();
    }
    out
}

/// Does the setup start from a box of its own that stands along the axes?
fn plain_box(world: &World, declared: Option<&str>) -> bool {
    let Some(e) = setup::stock_entity(world, declared).filter(|_| held_stock::taken(world, declared).is_none()) else { return false };
    let square = model::transform_of(world, &e).is_none_or(|l| l.rot == crate::geometry::IDENTITY_Q);
    square && matches!(model::stock_def_of(world, &e), Some(crate::stock::StockShape::Box { .. }))
}

fn read(s: &Scene, f: &mut ViseFact) {
    let Some(v) = s.tagged.iter().find(|t| t.name == f.vise) else { return };
    let Some(p) = v.def.vise.as_ref() else { return };
    let Some(plan) = Plan::of(&v.at) else {
        // A tilted one is not judged: beside the stock it holds nothing for sure.
        let apart = |a: (f64, f64), b: (f64, f64)| a.1.min(b.1) - a.0.max(b.0) <= -s.held.tol;
        f.spare = v.solid.is_some_and(|b| {
            let a = &s.all;
            apart((a.min.x, a.max.x), (b.min.x, b.max.x)) || apart((a.min.y, a.max.y), (b.min.y, b.max.y)) || apart((a.min.z, a.max.z), (b.min.z, b.max.z))
        });
        return;
    };
    let (jaws, reach, floor, wide) = (vise_grip::jaws(p), vise_grip::jaw_reach(p), v.at.pos.z, around(0.0, p.jaw_width));
    match s.held.faces(&plan, (s.all.min.z, s.all.max.z), wide) {
        Ok(Some(on)) if on.1.min(jaws.1) - on.0.max(jaws.0) > TOL => {}
        Ok(_) => {
            f.spare = true;
            return;
        }
        Err(_) => return,
    }
    f.above = Some(s.all.max.z - floor - reach);
    let shims = shims::between(s, v, p, &plan);
    for t in &shims {
        if !f.steel.contains(&t.steel.name) {
            f.steel.push(t.steel.name.clone());
        }
    }
    let Some(on) = s.held.faces(&plan, (floor, floor + reach), wide).ok().flatten() else { return };
    f.wide = Some(on.1 - on.0);
    let loose = shims.iter().any(|t| t.over.abs() > TOL || t.across());
    if loose || !touches(gaps(jaws, on), s.held.tol) || !soft::in_the_jaws(s, v, p, &plan).is_empty() {
        return;
    }
    let on_top = shims::highest(&shims);
    let under = on_top.first().map_or(0.0, |t| t.height);
    let low = if on_top.is_empty() { s.held.heights(&plan, (around(0.0, p.width), on)).map(|r| r.0) } else { shims::lowest(&s.held, &on_top, &plan, on) };
    let gap = low.unwrap_or(s.all.min.z) - under - floor;
    // The check asks about a gap, and is silent only by the word of the user.
    let on_what = if gap > s.held.tol {
        On::Hangs
    } else if gap < -s.held.tol {
        return;
    } else if !on_top.is_empty() {
        On::Steel { names: on_top.iter().map(|t| t.steel.name.clone()).collect(), height: under }
    } else if p.seat_height() > 0.0 {
        On::Step
    } else {
        On::Floor
    };
    let Some(tall) = s.held.heights(&plan, (wide, on)) else { return };
    f.seat = Some(Seat { grip: (tall.1.min(floor + reach) - tall.0.max(floor)).max(0.0), on: on_what });
}
