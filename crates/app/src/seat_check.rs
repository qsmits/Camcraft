//! Does the workholding of a later setup still stand at the machined stock
//! (#8305)? `fixture_carried` finds steel INSIDE that stock. This is the
//! other half: a vise, its parallels, a chuck or a plate that stands off it.
//! On the machine the part lies down on them, so the jaws stand higher on
//! the part, or nearer to it, than every fixture verdict of the setup read.
//!
//! Provenance: our own design, the counterpart of the #321 clause; seating a
//! part on the vise floor or on parallels is plain vise practice
//! (machine-tool handbooks).
//!
//! ## The laws here
//!
//! - **Fitted to the raw block holds the post.** Steel that stands exactly
//!   where the raw block ended, with the machined stock past it, was fitted
//!   to a face that is cut off ([`Why::RawBlock`]).
//! - **Another gap is said, not refused** ([`Why::Gap`]): a part can be
//!   gripped high on purpose, on supports that nobody modelled. A gap that
//!   another fixture fills is none.
//! - **Nothing moves by itself.** Each finding carries the steps that seat
//!   the steel again; only `commands::SeatFixture` runs them.
//! - **Live, never in a stamp**, as every workholding law.

use flecs_ecs::prelude::{Entity, World};

use crate::accessory::Accessory;
use crate::geometry::Aabb;
use crate::held_stock::{self, Held, TOL};
use crate::posting::{GateProblemKind, GateReport, GateWarning};
use crate::schema::{FixtureDef, Location};
use crate::vise::ViseParams;
use crate::{fixture, model, setup};

#[path = "seat_check_other.rs"]
mod other;
#[path = "seat_check_vise.rs"]
mod vise_seat;

/// The phrase of each finding that holds the post.
pub const FITTED_TO_RAW: &str = "was fitted to the raw block";

/// Why the steel stands wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It stands where the raw block ended.
    RawBlock,
    /// It stands off the stock, or in it (`fixture_carried` judges that).
    Gap,
}

/// One change that seats a fixture again.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Vise(String, Box<ViseParams>),
    Accessory(String, Accessory),
    Move(String, Location),
    /// Slide the adjustable mod vise block of this name to the stock again.
    Refit(String),
}

/// A fixture that does not stand at the machined stock.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub fixture: String,
    /// Its effective setup, and the one that leaves the stock.
    pub setup: String,
    pub from: String,
    pub why: Why,
    /// How far up it goes, mm (negative: down).
    pub up: f64,
    /// The jaw opening or the grip diameter, now and seated again, when it changes.
    pub opening: Option<(f64, f64)>,
    pub steps: Vec<Step>,
    /// Why it cannot be seated again as it is.
    pub refusal: Option<String>,
}

impl Finding {
    /// What seating it again changes: "2.000 mm up, jaws 53.720 to 48.000 mm".
    #[must_use]
    pub fn change(&self) -> String {
        let mut out = Vec::new();
        if self.up.abs() > TOL {
            out.push(format!("{:.3} mm {}", self.up.abs(), if self.up > 0.0 { "up" } else { "down" }));
        }
        if let Some((a, b)) = self.opening {
            out.push(format!("grip from {a:.3} to {b:.3} mm"));
        }
        if out.is_empty() { "it moves to the stock".into() } else { out.join(", ") }
    }

    /// The finding in one sentence for the post and the Issues card.
    #[must_use]
    pub fn text(&self) -> String {
        let (s, f, from) = (&self.setup, &self.fixture, &self.from);
        let what = match self.why {
            Why::RawBlock => format!("fixture '{f}' {FITTED_TO_RAW}, but '{from}' cut that face off"),
            Why::Gap => format!("fixture '{f}' does not stand at the stock that '{from}' leaves"),
        };
        format!(
            "setup '{s}': {what} ({}) - on the machine the part lies nearer to it than the checks read: seat it on the stock again",
            self.change()
        )
    }
}

/// One setup under judgement.
struct Scene<'a> {
    world: &'a World,
    held: Held,
    all: Aabb,
    /// The boxes a fit stood under before: the setup's own copy of the
    /// block, and the first block as it was turned.
    raw: Vec<Aabb>,
    tagged: Vec<(String, Entity, FixtureDef, Location)>,
    setup: String,
}

impl Scene<'_> {
    fn finding(&self, fixture: &str) -> Finding {
        Finding {
            fixture: fixture.to_owned(),
            setup: self.setup.clone(),
            from: self.held.from.clone(),
            why: Why::Gap,
            up: 0.0,
            opening: None,
            steps: Vec::new(),
            refusal: None,
        }
    }

    /// Does `v` agree with `pick` of a raw block?
    fn at_raw(&self, v: f64, pick: impl Fn(&Aabb) -> f64) -> bool {
        self.raw.iter().any(|b| (pick(b) - v).abs() <= TOL)
    }

    /// Does another fixture than `but` carry the stock at its lowest face?
    fn carried_by_other(&self, but: &[&str]) -> bool {
        self.tagged.iter().filter(|(n, ..)| !but.contains(&n.as_str())).any(|(_, e, ..)| {
            model::entity_world_aabb(self.world, e).is_some_and(|b| {
                (b.max.z - self.all.min.z).abs() <= TOL
                    && b.min.x < self.all.max.x
                    && b.max.x > self.all.min.x
                    && b.min.y < self.all.max.y
                    && b.max.y > self.all.min.y
            })
        })
    }
}

/// The scene of setup `name`; `None` when it has nothing to judge here. A
/// stock that is not known is no finding: the gate refuses those operations.
fn scene<'a>(world: &'a World, name: &str) -> Option<Scene<'a>> {
    let tagged: Vec<_> = fixture::tagged(world, Some(name))
        .into_iter()
        .filter_map(|(n, e)| {
            let def = fixture::def_of(world, &e)?;
            let at = model::transform_of(world, &e).unwrap_or_default();
            Some((n, e, def, at))
        })
        .collect();
    let seats = |d: &FixtureDef| d.vise.is_some() || d.plate.plate.is_some() || d.mod_jaw.is_some() || d.accessory.as_ref().is_some_and(crate::accessory::Accessory::fits_to_stock);
    if !tagged.iter().any(|(_, _, d, _)| seats(d)) {
        return None;
    }
    let (_, from) = held_stock::taken(world, Some(name))?;
    if !held_stock::current(world, name) {
        return None;
    }
    // The gate's own body of this setup, from its cache, when it has an operation.
    let entered = setup::operation_order(world).into_iter().find_map(|(op_name, e)| {
        let op = model::operation_of(world, &e)?;
        (setup::effective(world, op.setup.as_deref()).as_deref() == Some(name)).then_some(())?;
        let r = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)).map_or(0.0, |t| t.diameter * 0.5);
        crate::rest::entered_body(world, &op_name, Some(name), r).ok().flatten()
    });
    let held = match entered {
        Some((_, body)) => Held::of_body(body, from),
        None => held_stock::held(world, Some(name)).ok().flatten()?,
    };
    let all = held.whole().ok()?;
    let raw = [
        model::stock_world_aabb_for(world, Some(name)),
        crate::setup_stock::carried_origin_stock(world, Some(name)).map(|(_, b, _)| b),
    ];
    Some(Scene { world, held, all, raw: raw.into_iter().flatten().collect(), tagged, setup: name.to_owned() })
}

/// Every built-in fixture that does not stand at the machined stock of its
/// setup. It can run the program simulation: once for each change of the
/// document, never on a frame.
#[must_use]
pub fn findings(world: &World) -> Vec<Finding> {
    let mut out = Vec::new();
    for name in setup::names(world) {
        let Some(s) = scene(world, &name) else { continue };
        for (n, _, def, at) in &s.tagged {
            if let Some(p) = &def.vise {
                out.extend(vise_seat::judge(&s, n, p, at));
            } else if let Some(a) = def.accessory.as_ref().filter(|a| crate::accessory::chuck::is_chuck(a)) {
                out.extend(other::chuck(&s, n, a, at));
            } else if def.accessory.as_ref().and_then(crate::accessory::shank::of).is_some() {
                out.extend(other::shank(&s, n, at));
            } else if let Some(plate) = &def.plate.plate {
                out.extend(other::plate(&s, n, plate, at));
            }
        }
    }
    out
}

/// The stable name of the warning on a gap (the MCP finding kind).
pub const GAP_KIND: &str = "fixture_off_the_stock";

/// Does `f` hold the post: steel at the raw block, in a setup that posts?
#[must_use]
pub fn holds(world: &World, f: &Finding) -> bool {
    f.why == Why::RawBlock && first_op(world, f).is_some()
}

/// The first operation of the program that cuts in the setup of `f`.
fn first_op(world: &World, f: &Finding) -> Option<String> {
    let here = |e: &Entity| crate::program_entry::effective_setup(world, e).as_deref() == Some(f.setup.as_str());
    crate::active_program::active(world).into_iter().find(|(_, e)| here(e)).map(|(n, _)| n)
}

/// The post gate's clause, read once: steel at the raw block holds the post,
/// another gap is a warning on the first operation that it is under.
pub(crate) fn judge(world: &World, gate: &mut GateReport) {
    for f in findings(world) {
        let Some(op) = first_op(world, &f) else { continue };
        match f.why {
            Why::RawBlock => gate.add(GateProblemKind::CarriedFixture, [f.text()]),
            Why::Gap => gate.warnings.push(GateWarning { op, kind: GAP_KIND, message: f.text() }),
        }
    }
}
