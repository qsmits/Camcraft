//! Fitting and exchanging a real pair in one named vise. Provenance: our
//! own vise frame and held-stock contact laws, common shop practice.

use flecs_ecs::prelude::World;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use super::{InsertAccessory, SetAccessory};
use crate::accessory::{self, Accessory};
use crate::commands::{BatchCommand, Command, CommandError, DeleteFixture, MoveFixture, SetVise};
use crate::fixture_library::ParallelSize;
use crate::geometry::Aabb;
use crate::held_stock::{self, Plan, TOL};
use crate::schema::Location;
use crate::vise::ViseParams;
use crate::{fixture, model, vise_fit, vise_grip};

/// A snapshot for the vise card and accessory draft. Cache it by document
/// revision: the incoming stock may require a simulation.
#[derive(Clone)]
pub struct Preview {
    pub current_above: f64,
    pub above_floor: f64,
    pub opening: f64,
    pub pair: Option<Accessory>,
    pub fixed: bool,
    source: Arc<Source>,
}

type Figures = Result<(f64, f64), String>;
type Dimensions = [u64; 4];

struct Source {
    p: ViseParams,
    pose: Location,
    body: held_stock::Held,
    own: Option<Aabb>,
    answers: Mutex<BTreeMap<Dimensions, Figures>>,
}

impl Preview {
    /// Resulting height above and gap for a real pair, checked against
    /// the material over the two bearing faces. Cache only for display.
    pub fn measure(&self, size: ParallelSize) -> Figures {
        self.figures(size, Fit::Fixed(None))
    }

    /// Resulting parallel height and gap for an above-only request.
    pub fn typed(&self, size: ParallelSize, above: f64) -> Figures {
        self.figures(size, Fit::Above(above))
    }

    fn figures(&self, size: ParallelSize, fit: Fit) -> Figures {
        let src = &self.source;
        let (mode, number) = match fit {
            Fit::Fixed(_) => (1, size.height),
            Fit::Above(v) => (0, v),
        };
        let length = size.length.unwrap_or(6.0 * 25.4);
        let key = [mode, number.to_bits(), size.thickness.to_bits(), length.to_bits()];
        let compute = || {
            // An uncut stock's above-only fit retains the old raw-box
            // behaviour. All fixed sizes are measured on both bearing faces.
            let stock = match (src.own, fit) {
                (Some(b), Fit::Above(_)) => Stock::Box(b),
                _ => Stock::Body(&src.body),
            };
            let (_, placed, above) = resolve(stock, &src.p, src.pose, &size.accessory(), fit)?;
            Ok((if mode == 1 { above } else { placed.height }, placed.spacing))
        };
        let Ok(mut answers) = src.answers.lock() else { return compute() };
        answers.entry(key).or_insert_with(compute).clone()
    }
}

/// A pair belongs to the vise whose floor it stands on. Never remove the
/// first pair by setup order: there can be other vises or loose steel.
type Pair = (String, Accessory, bool);

struct Vise {
    p: ViseParams,
    pose: Location,
    pair: Option<Pair>,
}

fn read(world: &World, setup: Option<&str>, vise: &str) -> Result<Vise, CommandError> {
    let e = model::find_by_name(world, vise).ok_or_else(|| CommandError::NotFound(vise.to_owned()))?;
    let not_vise = || CommandError::Invalid(format!("'{vise}' is not a built-in vise"));
    let d = fixture::def_of(world, &e).ok_or_else(not_vise)?;
    let p = d.vise.ok_or_else(not_vise)?;
    if crate::setup::effective(world, d.setup.as_deref()) != crate::setup::effective(world, setup) {
        return Err(CommandError::Invalid(format!("'{vise}' is not in this setup")));
    }
    let pose = model::transform_of(world, &e).unwrap_or_default();
    let plan = Plan::of(&pose).ok_or_else(|| CommandError::Invalid(format!("'{vise}' is tilted")))?;
    let (left, right) = vise_grip::jaws(&p);
    let mut matched = None;
    for (name, e) in fixture::tagged(world, setup) {
        let Some(d) = fixture::def_of(world, &e) else { continue };
        let Some(pair @ Accessory::Parallels { length, .. }) = d.accessory else {
            continue;
        };
        let at = model::transform_of(world, &e).unwrap_or_default();
        let (along, across) = plan.local(at.pos.x, at.pos.y);
        if across <= left || across >= right || along.abs() >= 0.5 * (p.width + length) || (at.pos.z - pose.pos.z).abs() > TOL {
            continue;
        }
        if matched.is_some()
            || !Plan::of(&at).is_some_and(|q| q.parallel_to(&plan))
            || along.abs() > TOL
            || (across - 0.5 * (left + right)).abs() > TOL
            || d.plate.mount.is_some()
        {
            return Err(CommandError::Invalid(format!(
                "check the parallels in '{vise}' first: no single centred pair"
            )));
        }
        matched = Some((name, pair, d.fixed_parallels));
    }
    Ok(Vise { p, pose, pair: matched })
}

pub(crate) fn existing(world: &World, setup: Option<&str>, vise: &str) -> Result<Option<Pair>, CommandError> {
    Ok(read(world, setup, vise)?.pair)
}

/// The placed pair, and whether it was chosen by height.
#[must_use]
pub fn pair_in(world: &World, setup: Option<&str>, vise: &str) -> Option<(String, Accessory, bool)> {
    existing(world, setup, vise).ok().flatten()
}

fn allow(p: &ViseParams, vise: &str) -> Result<(), String> {
    if p.seat_height() > 0.0 {
        return Err(format!(
            "'{vise}' is a grip-jaw vise: it seats the stock on its steps, parallels do not go under it"
        ));
    }
    Ok(())
}

pub fn preview(world: &World, setup: Option<&str>, vise: &str) -> Result<Preview, String> {
    let Vise { p, pose, pair } = read(world, setup, vise).map_err(|why| why.to_string())?;
    allow(&p, vise)?;
    let (body, own) = match held_stock::held(world, setup)? {
        Some(h) => (h, None),
        None => {
            let name = crate::setup::effective(world, setup).unwrap_or_default();
            let own = model::stock_world_aabb_for(world, setup);
            let body = held_stock::before_the_cut(world, &name)?.ok_or_else(|| vise_fit::no_stock_message(setup, "the parallels under"))?;
            (body, own)
        }
    };
    let b = body.whole()?;
    let tall = b.max.z - b.min.z;
    Ok(Preview {
        current_above: b.max.z - pose.pos.z - p.jaw_height,
        above_floor: tall - p.jaw_height,
        opening: p.opening,
        fixed: pair.as_ref().is_some_and(|v| v.2),
        pair: pair.map(|v| v.1),
        source: Arc::new(Source {
            p,
            pose,
            body,
            own,
            answers: Mutex::default(),
        }),
    })
}

#[derive(Clone, Copy)]
pub(super) enum Fit {
    Above(f64),
    Fixed(Option<f64>),
}

impl Fit {
    fn above(self, jaw: f64, tall: f64, height: f64) -> Result<f64, String> {
        match self {
            Fit::Above(v) => Ok(v),
            Fit::Fixed(_) => accessory::parallel_above(jaw, tall, height),
        }
    }
}

enum Stock<'a> {
    Body(&'a held_stock::Held),
    Box(Aabb),
}

/// The single fit used by both previews and the undoable command. A
/// preview is never evidence that a command will still fit on commit.
fn resolve(
    stock: Stock<'_>,
    p: &ViseParams,
    pose: Location,
    params: &Accessory,
    fit: Fit,
) -> Result<(ViseParams, accessory::ParallelsFit, f64), String> {
    let Accessory::Parallels {
        height, thickness, length, ..
    } = *params
    else {
        return Err(format!(
            "only parallels fit under the stock in a vise, not a {}",
            params.label().to_lowercase()
        ));
    };
    let (stock, p, pose) = match stock {
        Stock::Body(h) => {
            let all = h.whole()?;
            let above = fit.above(p.jaw_height, all.max.z - all.min.z, height)?;
            let rails = vise_grip::Rails {
                thickness,
                length,
                along: 0.0,
            };
            let result = vise_grip::on_parallels(h, p, &pose, rails, above)?;
            // A stepped underside can change both the bearing level and the
            // width at the jaws. Never assume that the low point is on the bars.
            let actual = fit.above(p.jaw_height, all.max.z - result.0.min.z, height)?;
            if (above - actual).abs() <= 1e-8 {
                result
            } else {
                let again = vise_grip::on_parallels(h, p, &pose, rails, actual)?;
                if (again.0.min.z - result.0.min.z).abs() > 1e-8 {
                    return Err("the seat changes as the jaws close".into());
                }
                again
            }
        }
        Stock::Box(b) => (b, p.clone(), pose),
    };
    let mut placed = match fit {
        Fit::Above(above) => accessory::fit_parallels(&pose, p.jaw_height, p.opening, &stock, thickness, above),
        Fit::Fixed(stated) => {
            let above = fit.above(p.jaw_height, stock.max.z - stock.min.z, height)?;
            if let Some(v) = stated
                && (!v.is_finite() || (above - v).abs() > 1e-6)
            {
                return Err(format!(
                    "height {height} mm and above {v} mm disagree: this height gives {above:.3} mm above the jaws"
                ));
            }
            accessory::fixed_fit(&pose, p.jaw_height, p.opening, &stock, thickness, height)
        }
    }?;
    if matches!(p.style, crate::vise::ViseStyle::SelfCentering(_)) {
        placed.parallels = placed.vise;
    }
    let fitted = Accessory::Parallels {
        height: placed.height,
        thickness,
        length,
        spacing: placed.spacing,
    };
    fitted.check()?;
    let above = stock.max.z - placed.vise.pos.z - p.jaw_height;
    Ok((p, placed, above))
}

pub(super) fn place(
    world: &World,
    setup: Option<&str>,
    vise: &str,
    params: &Accessory,
    fit: Fit,
    turned: Option<(ViseParams, Location)>,
) -> Result<InsertAccessory, CommandError> {
    let Accessory::Parallels { thickness, length, .. } = *params else {
        return Err(CommandError::Invalid(format!(
            "only parallels fit under the stock in a vise, not a {}",
            params.label().to_lowercase()
        )));
    };
    let Vise { p: was, pose, pair } = read(world, setup, vise)?;
    let (p, pose) = turned.unwrap_or_else(|| (was.clone(), pose));
    allow(&p, vise).map_err(CommandError::Invalid)?;
    let named = |e: String| CommandError::Invalid(format!("parallels in '{vise}': {e}"));
    let fixed = matches!(fit, Fit::Fixed(_));
    let no_stock = || CommandError::Needs(vise_fit::no_stock_message(setup, "the parallels under"));
    let mut incoming = held_stock::held(world, setup).map_err(named)?;
    if fixed && incoming.is_none() {
        let name = crate::setup::effective(world, setup).unwrap_or_default();
        incoming = Some(held_stock::before_the_cut(world, &name).map_err(named)?.ok_or_else(no_stock)?);
    }
    let stock = match incoming.as_ref() {
        Some(h) => Stock::Body(h),
        None => Stock::Box(model::stock_world_aabb_for(world, setup).ok_or_else(no_stock)?),
    };
    let (p, placed, _) = resolve(stock, &p, pose, params, fit).map_err(named)?;
    let fitted = Accessory::Parallels {
        height: placed.height,
        thickness,
        length,
        spacing: placed.spacing,
    };
    let mut steps: Vec<Box<dyn Command>> = Vec::new();
    if p != was {
        steps.push(Box::new(SetVise::new(world, vise, p)?));
    }
    steps.push(Box::new(MoveFixture::locating(world, vise, placed.vise)?));
    let at = placed.parallels;
    let name = match pair {
        Some((name, _, _)) => {
            let mut replace = SetAccessory::resize(world, &name, fitted.clone())?;
            replace.next.fixed_parallels = fixed;
            steps.push(Box::new(replace));
            steps.push(Box::new(MoveFixture::locating(world, &name, at)?));
            name
        }
        None => {
            let insert = super::insert(world, &fitted, setup, at)?.with_fixed_parallels(fixed);
            let name = insert.name().to_owned();
            steps.push(Box::new(insert));
            name
        }
    };
    Ok(InsertAccessory {
        name,
        at,
        params: Some(fitted),
        batch: BatchCommand::new("fit parallels", steps),
    })
}

pub(super) fn floor(world: &World, setup: Option<&str>, vise: &str) -> Result<InsertAccessory, CommandError> {
    let Vise { p, pose, pair } = read(world, setup, vise)?;
    let (name, _, _) = pair.ok_or_else(|| CommandError::Invalid(format!("'{vise}' has no parallels to remove")))?;
    let (closed, at) = on_floor(world, setup, &p, pose).map_err(|why| CommandError::Invalid(format!("on the floor of '{vise}': {why}")))?;
    let steps: Vec<Box<dyn Command>> = vec![
        Box::new(DeleteFixture::new(world, &name)?),
        Box::new(SetVise::new(world, vise, closed)?),
        Box::new(MoveFixture::locating(world, vise, at)?),
    ];
    Ok(InsertAccessory {
        name: vise.to_owned(),
        at,
        params: None,
        batch: BatchCommand::new("remove parallels", steps),
    })
}

/// Removing the pair keeps this vise in its place along the jaws. Fitting
/// a new vise at the stock centre could move it onto a neighbouring vise.
fn on_floor(world: &World, setup: Option<&str>, p: &ViseParams, mut pose: Location) -> Result<(ViseParams, Location), String> {
    let name = crate::setup::effective(world, setup).unwrap_or_default();
    let h = match held_stock::held(world, setup)? {
        Some(h) => h,
        None => held_stock::before_the_cut(world, &name)?.ok_or("no stock")?,
    };
    let plan = Plan::of(&pose).ok_or("the vise is tilted")?;
    let nothing = "no stock stands between the jaws";
    pose.pos.z = h.heights(&plan, (vise_grip::around(0.0, p.width), held_stock::ALL)).ok_or(nothing)?.0;
    for _ in 0..3 {
        let on = h
            .faces(
                &plan,
                (pose.pos.z, pose.pos.z + vise_grip::jaw_reach(p)),
                vise_grip::around(0.0, p.jaw_width),
            )?
            .ok_or(nothing)?;
        let seat = vise_grip::floor_seat(&h, p, &plan, 0.0, on, &[])?;
        if (pose.pos.z - seat).abs() <= TOL {
            pose.pos.z = seat;
            return Ok(vise_grip::closed_on(p, &plan, &pose, on));
        }
        pose.pos.z = seat;
    }
    Err("the seat changes as the jaws close".into())
}
