//! A vise that holds the part only turned (owner test 22 Dec, point 9): the
//! "Add built-in vise" dialog says how wide the stock is across the jaws,
//! how far the vise opens and how wide the stock is turned a quarter about
//! Z, and offers to turn the PART and place the vise in one undo step (the
//! vise keeps the usual placement: jaws along X, the fixed jaw at the back).
//! When the stock fits neither way, the dialog names the smallest listed
//! vise of the same kind that holds it.
//! Provenance: our own composition of this repo's part turn
//! (`AlignPartToSetup::turn_by`), vise fit (`vise_fit`) and vise refit
//! (`vise_refit`); turning a part to suit the vise is public shop practice.

use flecs_ecs::prelude::World;

use crate::commands::{AlignPartToSetup, BatchCommand, Command, CommandError, InsertVise, VisePlacement};
use crate::geometry::{Aabb, Point3};
use crate::setup_turn::TurnPivot;
use crate::vise::{self, ViseParams, ViseStyle};

/// The three widths the dialog names (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widths {
    /// The stock across the jaws as it stands now.
    pub across: f64,
    /// How far the vise opens at most.
    pub opens: f64,
    /// The stock across the jaws once the part is turned 90 degrees.
    pub turned: f64,
}

/// What the dialog says when the vise cannot be fitted as the stock stands.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnAdvice {
    /// The stock fits once the part turns 90 degrees about Z.
    FitsTurned(Widths),
    /// The stock is too wide both ways; `other` is the index into
    /// `vise::presets()` of the smallest listed vise of the same kind that
    /// holds it (either way), if one does.
    FitsNeither { widths: Widths, other: Option<usize> },
}

/// The stock box turned a quarter about its own centre (its sides swap).
fn quarter(stock: &Aabb) -> Aabb {
    let c = Point3::new(0.5 * (stock.min.x + stock.max.x), 0.5 * (stock.min.y + stock.max.y), 0.0);
    let (hx, hy) = (0.5 * (stock.max.x - stock.min.x), 0.5 * (stock.max.y - stock.min.y));
    Aabb { min: Point3::new(c.x - hy, c.y - hx, stock.min.z), max: Point3::new(c.x + hy, c.y + hx, stock.max.z) }
}

/// Does `params` hold `stock` turned `turn_deg` (the vise's own quarter)?
fn holds(params: &ViseParams, stock: &Aabb, turn_deg: f64) -> bool {
    vise::fit_to_stock_turned(params, stock, turn_deg).is_ok()
}

/// The advice for vise `params` placed at `turn_deg` in `setup`, `None` when
/// it fits as the stock stands, when there is no stock, or when the stock is
/// not too wide (another cause: the dialog shows the fit's own refusal).
#[must_use]
pub fn advice(world: &World, params: &ViseParams, setup: Option<&str>, turn_deg: f64) -> Option<TurnAdvice> {
    let stock = crate::held_stock::box_to_hold(world, setup, "the vise to").ok()?;
    if holds(params, &stock, turn_deg) {
        return None;
    }
    let q = vise::quarter_turn(turn_deg).ok()?;
    let (dx, dy) = (stock.max.x - stock.min.x, stock.max.y - stock.min.y);
    let (across, turned) = if q % 2 == 0 { (dy, dx) } else { (dx, dy) };
    let widths = Widths { across, opens: params.max_opening, turned };
    if !(across.is_finite() && turned.is_finite()) || across <= params.max_opening {
        return None;
    }
    let turned_box = quarter(&stock);
    if holds(params, &turned_box, turn_deg) {
        return Some(TurnAdvice::FitsTurned(widths));
    }
    let centred = matches!(params.style, ViseStyle::SelfCentering(_));
    let other = vise::presets()
        .enumerate()
        .filter(|(_, s)| matches!(s.style, ViseStyle::SelfCentering(_)) == centred)
        .filter(|(_, s)| holds(&s.half_open(), &stock, turn_deg) || holds(&s.half_open(), &turned_box, turn_deg))
        .min_by(|a, b| a.1.max_opening.total_cmp(&b.1.max_opening))
        .map(|(k, _)| k);
    Some(TurnAdvice::FitsNeither { widths, other })
}

/// "Turn the part 90° and place": the part (with the stock that follows it)
/// turns a quarter about Z at its centre, every built-in vise already in the
/// setup closes on it again, and vise `params` is placed fitted at
/// `turn_deg` on the turned stock - one batch, one undo step. Refused by
/// name when the turn or the fit after it is refused.
pub fn plan(world: &World, setup: &str, params: &ViseParams, turn_deg: f64) -> Result<BatchCommand, CommandError> {
    let turn = AlignPartToSetup::turn_by(world, setup, [0.0, 0.0, 90.0], TurnPivot::PartCentre)?;
    let refits = super::vise_refit::refits_after(world, Some(setup), &turn)?;
    turn.apply(world);
    let insert = InsertVise::new(world, params, Some(setup), VisePlacement::FitStockTurned(turn_deg));
    turn.invert(world);
    let insert = insert.map_err(|e| CommandError::Invalid(format!("turned 90 degrees the stock still does not fit: {e}")))?;
    let mut steps: Vec<Box<dyn Command>> = vec![Box::new(turn)];
    steps.extend(refits);
    steps.push(Box::new(insert));
    Ok(BatchCommand::new("turn the part and place the vise", steps))
}

/// How a vise at the usual placement (jaws along X, turn 0) holds a stock
/// box (workholding slice 42d, "Fits the stock").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitTurn {
    /// It holds the stock as the stock stands.
    AsItStands,
    /// It holds the stock only once the part turns 90 degrees about Z.
    Turned,
    /// It holds it in neither turn.
    Neither,
}

/// [`FitTurn`] of vise `params` for `stock`: the same fit law as the vise
/// dialog and [`advice`] (`vise::fit_to_stock_turned`), as it stands, then
/// turned a quarter. The widths: across the jaws as it stands, how far the
/// vise opens, across the jaws turned.
#[must_use]
pub fn fit_turn(params: &ViseParams, stock: &Aabb) -> (FitTurn, Widths) {
    let widths = Widths { across: stock.max.y - stock.min.y, opens: params.max_opening, turned: stock.max.x - stock.min.x };
    let fit = if holds(params, stock, 0.0) {
        FitTurn::AsItStands
    } else if holds(params, &quarter(stock), 0.0) {
        FitTurn::Turned
    } else {
        FitTurn::Neither
    };
    (fit, widths)
}

/// How far the part of `setup` stands turned about Z, in whole quarter
/// turns as degrees (0, 90, 180 or 270), from its stored alignment; `None`
/// when it is also tilted or turned by another angle (owner test 10: the
/// Stock group shows the turn, the vise row says it in words).
#[must_use]
pub fn part_turn(world: &World, setup: &str) -> Option<u16> {
    let [x, y, z] = crate::setup_align::angles_of(crate::setup_align::stored(world, setup));
    if x.abs() > 1e-6 || y.abs() > 1e-6 {
        return None;
    }
    let q = (z / 90.0).round();
    ((z - q * 90.0).abs() < 1e-6).then(|| (q.rem_euclid(4.0) as u16) * 90)
}

/// How the part of `setup` lies on the table: upside down or not, and turned
/// about Z in whole quarter turns as degrees (0, 90, 180 or 270); a part that
/// was flipped over X and not turned reads (true, 0). `None` for each other
/// tilt or angle.
#[must_use]
pub fn part_lies(world: &World, setup: &str) -> Option<(bool, u16)> {
    use crate::geometry::{IDENTITY_Q, Point3, transform_point};
    let rot = crate::setup_align::stored(world, setup).map_or(IDENTITY_Q, |l| l.rot);
    let origin = Point3::new(0.0, 0.0, 0.0);
    let (side, up) = (transform_point(Point3::new(1.0, 0.0, 0.0), origin, rot), transform_point(Point3::new(0.0, 0.0, 1.0), origin, rot));
    if (up.z.abs() - 1.0).abs() > 1e-9 {
        return None;
    }
    let turned = side.y.atan2(side.x).to_degrees();
    let quarter = (turned / 90.0).round();
    ((turned - quarter * 90.0).abs() < 1e-6).then(|| (up.z < 0.0, (quarter.rem_euclid(4.0) as u16) * 90))
}

#[cfg(test)]
#[path = "vise_turn_place_tests.rs"]
mod tests;
