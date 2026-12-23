//! Does the workholding of a later setup stand at the machined stock that
//! the setup takes over (#8305)? `fixture_carried` finds steel INSIDE that
//! stock. This is the other half: a vise, its parallels, a chuck or a plate
//! that stands off it. On the machine the part lies down on them, so the
//! jaws stand higher on the part, or nearer to it, than every fixture
//! verdict of the setup read.
//!
//! Provenance: our own design, the counterpart of the #321 clause; seating a
//! part on the vise floor or on parallels is plain vise practice
//! (machine-tool handbooks).
//!
//! ## The laws here
//!
//! - **The geometry as it stands.** What carries the part is the top of the
//!   parallels that stand on the vise floor, else the floor. A gap over it,
//!   steel past it, jaws that do not touch the part within [`TOL`], or
//!   parallels off the floor hold the post, whatever put them there.
//! - **Not known holds too.** A stock that cannot be read, or a vise that is
//!   tilted, is named; it is never passed over. A stock that only waits for
//!   an operation is held by that operation.
//! - **Without a vise, something must be shown to carry the part**
//!   (`carriers::who_carries`): a plate, a block or parallels that touch it. A
//!   vise that has the part keeps its own rule.
//!   A shank holder carries by the end of its shank, and only where that
//!   end touches.
//! - **A part can hang in the jaws** with nothing under it. The user says so
//!   ([`Hang`]), for these numbers only: a change of one of them asks again.
//!   It never covers a jaw that does not touch, and no shank holder: the
//!   part is bolted to the end of the shank, so it cannot hang over it.
//! - **A spare vise holds nothing.** With no stock over its jaw opening at
//!   any height it is noted, not held.
//! - **An imported fixture says nothing about its seat**: a warning.
//! - **Nothing moves by itself.** Each finding carries the steps that seat
//!   the steel again; only `commands::SeatFixture` runs them.
//! - **Every setup of a mill, by the same law.** A setup with a stock of its own
//!   is judged against that stock as it is: a vise that fitted once does not
//!   fit when the stock changes. There, what cannot be judged (a chuck on a
//!   rotary axis, a stock with no exact faces) is a warning, never a hold.
//!   A shank holder is judged in each setup of each machine: the part is
//!   bolted to it. An end that touches in part is said.
//! - **Live, never in a stamp**, as every workholding law.

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

use crate::accessory::{Accessory, ShankHolder};
use crate::geometry::Aabb;
use crate::held_stock::{self, Held, TOL};
use crate::posting::{GateProblemKind, GateReport, GateWarning};
use crate::schema::{FixtureDef, Location};
use crate::vise::ViseParams;
use crate::shank_stock::{Over, Own};
use crate::setup;

#[path = "seat_check_carriers.rs"]
mod carriers;
#[path = "seat_check_other.rs"]
mod other;
#[path = "seat_check_own.rs"]
mod own;
#[path = "seat_check_shims.rs"]
mod shims;
#[path = "seat_check_soft.rs"]
mod soft;
#[path = "seat_check_vise.rs"]
mod vise_seat;

/// The user's word that the part hangs in the jaws with a gap under it: the
/// setup, and every number that the word was given for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hang {
    pub setup: String,
    pub at: Vec<f64>,
}

impl Hang {
    /// Is this the word for `now`? The numbers may differ by file dust only.
    #[must_use]
    pub fn stands_for(&self, now: &Hang) -> bool {
        self.setup == now.setup
            && self.at.len() == now.at.len()
            && self.at.iter().zip(&now.at).all(|(a, b)| (a - b).abs() <= 1e-4)
    }
}

/// What a finding does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// It holds the post.
    Hold,
    /// The post says it: something was not judged, or holds in part.
    Unchecked,
    /// Only the Issues card says it.
    Note,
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

/// What is wrong, or not judged, with one fixture.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub fixture: String,
    /// Its effective setup (empty: a document with none), and the one that
    /// leaves the stock: the same one for a stock of its own.
    pub setup: String,
    pub from: String,
    pub level: Level,
    /// The stable name of the finding, for a client.
    pub kind: &'static str,
    /// What was found, in words.
    pub what: String,
    /// How far up seating it again takes it, mm (negative: down).
    pub up: f64,
    /// The jaw opening or the grip diameter, now and seated again, when it changes.
    pub opening: Option<(f64, f64)>,
    pub steps: Vec<Step>,
    /// Why it cannot be seated again as it is.
    pub refusal: Option<String>,
    /// The word that lets the part hang at this height, where one is enough.
    pub hang: Option<Hang>,
}

impl Finding {
    /// Can `commands::SeatFixture` seat it again?
    #[must_use]
    pub fn seats(&self) -> bool {
        self.refusal.is_none() && !self.steps.is_empty()
    }

    /// What seating it again changes: "2.000 mm up, grip from 53.720 to 48.000 mm".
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

    /// The finding for the post and the Issues card.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = format!("fixture '{}': {}", self.fixture, self.what);
        if !self.setup.is_empty() {
            out = format!("setup '{}': {out}", self.setup);
        }
        if self.level != Level::Hold {
            return out;
        }
        if let Some(why) = &self.refusal {
            out.push_str(&format!(". It cannot be seated again as it is: {why}"));
        } else if !self.steps.is_empty() {
            out.push_str(&format!(
                ". On the machine the part lies on the steel, so the checks read the steel in the wrong place - seat it on the stock again ({})",
                self.change()
            ));
        }
        if self.hang.is_some() {
            out.push_str(", or confirm that the part is held at this height with nothing under it");
        }
        out
    }
}

/// A fixture under judgement.
struct Steel {
    name: String,
    def: FixtureDef,
    at: Location,
    /// Its box in the setup.
    solid: Option<Aabb>,
    /// Its steel, where only that says if it can carry.
    mesh: Option<FixtureMesh>,
}

/// One setup under judgement.
struct Scene {
    held: Held,
    all: Aabb,
    tagged: Vec<Steel>,
    setup: String,
}

fn finding(fixture: &str, setup: &str, from: &str, level: Level, kind: &'static str, what: String) -> Finding {
    Finding {
        fixture: fixture.to_owned(),
        setup: setup.to_owned(),
        from: from.to_owned(),
        level,
        kind,
        what,
        up: 0.0,
        opening: None,
        steps: Vec::new(),
        refusal: None,
        hang: None,
    }
}

impl Scene {
    fn hold(&self, fixture: &str) -> Finding {
        finding(fixture, &self.setup, &self.held.from, Level::Hold, "fixture_off_the_stock", String::new())
    }

    fn unchecked(&self, fixture: &str, what: String) -> Finding {
        finding(fixture, &self.setup, &self.held.from, Level::Unchecked, NOT_CHECKED, what)
    }

    /// The word for a part that hangs, with the numbers it stands for.
    fn hang(&self, mut at: Vec<f64>, steel: &[&Steel]) -> Hang {
        at.push(self.all.min.z);
        for s in steel {
            let (p, q) = (s.at.pos, s.at.rot);
            at.extend([p.x, p.y, p.z, q[0], q[1], q[2], q[3]]);
        }
        Hang { setup: self.setup.clone(), at }
    }

    /// `f`, unless the user's word for exactly this stands on `steel`.
    fn unless_said(&self, f: Finding, steel: &Steel) -> Option<Finding> {
        let said = steel.def.hangs.as_ref().zip(f.hang.as_ref()).is_some_and(|(said, now)| said.stands_for(now));
        (!said).then_some(f)
    }
}

/// A fixture that holds nothing here: said in the Issues card only.
fn note(s: &Scene, v: &Steel, what: &str) -> Finding {
    let mut f = s.unchecked(&v.name, what.to_owned());
    f.level = Level::Note;
    f
}

const NOT_CHECKED: &str = "fixture_seat_not_checked";
/// The kind of a seat that cannot be judged.
const NOT_KNOWN: &str = "fixture_seat_not_known";

/// Is the seat of this fixture one that the document knows?
fn has_seat(d: &FixtureDef) -> bool {
    d.vise.is_some() || carriers::has_top(d) || d.accessory.as_ref().is_some_and(Accessory::fits_to_stock)
}

/// A mesh whose seat nothing describes: an imported vise, a clamp, a fixture
/// drawn from a profile.
fn is_plain(d: &FixtureDef) -> bool {
    d.vise.is_none() && d.plate.plate.is_none() && d.mod_jaw.is_none() && d.accessory.is_none()
}

/// The shank holder that `t` is: its shank's end carries the part, not its box.
fn shank_of(t: &Steel) -> Option<&ShankHolder> {
    t.def.accessory.as_ref().and_then(crate::accessory::shank::of)
}

/// Every fixture that does not stand at the machined stock of its setup, or
/// whose seat is not judged. It can run the program simulation: once for
/// each change of the document, never on a frame.
#[must_use]
pub fn findings(world: &World) -> Vec<Finding> {
    let mut out = Vec::new();
    let names = setup::names(world);
    if names.is_empty() {
        own::judge(world, "", &mut out); // a document with no declared setup
    }
    for name in names {
        match held_stock::taken(world, Some(&name)) {
            Some((_, from)) => of_setup(world, name, from, &mut out),
            None => own::judge(world, &name, &mut out),
        }
    }
    out
}

/// The chuck that `t` is.
fn chuck_of(t: &Steel) -> Option<Accessory> {
    t.def.accessory.clone().filter(crate::accessory::chuck::is_chuck)
}

/// Is `t` a plate under the piece, with mod vise blocks on it?
fn mod_vise(scene: &Scene, t: &Steel) -> bool {
    let blocks = |o: &Steel| o.def.mod_jaw.is_some() && o.def.plate.mount.as_ref().is_some_and(|m| m.plate == t.name);
    t.def.plate.plate.is_some() && scene.tagged.iter().any(blocks) && carriers::under_the_piece(scene, t)
}

/// Does a fixture that can carry stand under the piece?
fn laid(scene: &Scene) -> bool {
    scene.tagged.iter().any(|t| carriers::carry(&t.def) != carriers::Carry::Never && carriers::under_the_piece(scene, t))
}

/// The setup of this name; the empty one stands for a document with none.
fn declared(name: &str) -> Option<&str> {
    (!name.is_empty()).then_some(name)
}

fn of_setup(world: &World, name: String, from: String, out: &mut Vec<Finding>) {
    let tagged = own::steel_in(world, &name);
    let own = name == from;
    let stock = if own { "the stock of the setup".to_owned() } else { format!("the stock that '{from}' leaves") };
    for s in tagged.iter().filter(|s| is_plain(&s.def)) {
        let what = format!("an imported or drawn fixture: its seat is not checked against {stock}");
        out.push(finding(&s.name, &name, &from, Level::Unchecked, NOT_CHECKED, what));
    }
    // A step block or a clamp alone is read too: it can be what carries the part.
    if tagged.iter().all(|s| is_plain(&s.def)) {
        return;
    }
    if let Some(op) = held_stock::waits(world, &name).filter(|_| !own) {
        for s in tagged.iter().filter(|s| has_seat(&s.def)) {
            let what = format!("its seat is not known yet: {op} has no current toolpath");
            out.push(finding(&s.name, &name, &from, Level::Note, "fixture_seat_waits", what));
        }
        return;
    }
    let read = held_stock::before_the_cut(world, &name).and_then(|h| match h {
        Some(h) => h.whole().map(|all| (h, all)),
        None if name.is_empty() => Err("the document has no stock".into()),
        None => Err(format!("'{name}' has no stock")),
    });
    let (held, all) = match read {
        Ok(ok) => ok,
        Err(why) => {
            let mesh = own.then(|| Own::of(world, declared(&name))).flatten();
            for s in tagged.iter().filter(|s| has_seat(&s.def)) {
                // The end of a shank needs no exact faces beside it.
                if let (Some(stock), Some(h)) = (&mesh, shank_of(s)) {
                    let f = finding(&s.name, &name, &from, Level::Hold, "fixture_off_the_stock", String::new());
                    out.extend(other::stands(f, stock, s, h));
                    continue;
                }
                let what = format!("its seat cannot be judged: {why}");
                out.push(finding(&s.name, &name, &from, Level::Hold, NOT_KNOWN, what));
            }
            return;
        }
    };
    let scene = Scene { held, all, tagged, setup: name };
    if scene.held.pieces > 1
        && let Some(s) = scene.tagged.iter().find(|s| has_seat(&s.def))
    {
        out.push(scene.unchecked(
            &s.name,
            format!(
                "{} is in {} pieces, and only the one with the part is held. The rest is still in the stock of '{2}': give '{2}' its own stock to clamp where it stood",
                scene.held.stock(), scene.held.pieces, scene.setup
            ),
        ));
    }
    // The end of a shank reads a stock of the setup's own from its mesh.
    let mesh = own.then(|| Own::of(world, declared(&scene.setup))).flatten();
    let over: &dyn Over = mesh.as_ref().map_or(&scene.held, |m| m);
    // What can hold the piece besides a vise: a chuck, a mod vise under it, or
    // a shank holder that it is bolted to.
    let bolted = |t: &Steel| shank_of(t).is_some_and(|h| other::on_the_shank(&scene, over, t, h));
    let gripped = scene.tagged.iter().any(|t| chuck_of(t).is_some() || mod_vise(&scene, t) || bolted(t));
    let laid = laid(&scene);
    let (vises, mut holders) = vise_seat::judge_all(&scene, gripped || laid);
    out.extend(vises);
    for t in &scene.tagged {
        if let Some(a) = chuck_of(t) {
            out.extend(other::chuck(&scene, t, &a));
            holders.push(t);
        } else if let Some(plate) = t.def.plate.plate.as_ref().filter(|_| mod_vise(&scene, t)) {
            out.extend(other::mod_vise(&scene, t, plate));
            holders.push(t);
        } else if let Some(h) = shank_of(t) {
            // The end of its shank touches the part, or it carries nothing.
            match other::shank(&scene, over, t, h, gripped || laid || !holders.is_empty()) {
                Some(f) => {
                    if f.level == Level::Unchecked {
                        holders.push(t); // it touches in part
                    }
                    out.push(f);
                }
                None => holders.push(t),
            }
        }
    }
    out.extend(carriers::judge(&scene, &holders));
    out.extend(carriers::stack(&scene));
}

/// Does `f` hold the post: a hold, in a setup that posts?
#[must_use]
pub fn holds(world: &World, f: &Finding) -> bool {
    f.level == Level::Hold && first_op(world, f).is_some()
}

/// The first operation of the program that cuts in the setup of `f`.
fn first_op(world: &World, f: &Finding) -> Option<String> {
    let here = |e: &flecs_ecs::prelude::Entity| crate::program_entry::effective_setup(world, e).unwrap_or_default() == f.setup;
    crate::active_program::active(world).into_iter().find(|(_, e)| here(e)).map(|(n, _)| n)
}

/// What a written program of `setups` says besides: each seat that was not
/// judged.
pub(crate) fn said(world: &World, setups: &[String]) -> Vec<String> {
    let mine = |f: &Finding| f.level == Level::Unchecked && setups.contains(&f.setup) && first_op(world, f).is_some();
    findings(world).iter().filter(|f| mine(f)).map(Finding::text).collect()
}

/// The post gate's clause. A warning goes on the first operation of the setup.
pub(crate) fn judge(world: &World, gate: &mut GateReport) {
    for f in findings(world) {
        let Some(op) = first_op(world, &f) else { continue };
        match f.level {
            Level::Hold => gate.add(GateProblemKind::CarriedFixture, [f.text()]),
            Level::Unchecked => gate.warnings.push(GateWarning { op, kind: f.kind, message: f.text() }),
            Level::Note => {}
        }
    }
}
