//! Klartext cycle 205 UNIVERSAL PECKING with a decrement, chip breaking or a deepened start: the motion of the control from the Q values, for a definition with Q200 = 0 and Q258 = Q259 (the form that CamCraft's Klartext post writes, #4095).
//! Provenance: HEIDENHAIN iTNC 530 Cycle Programming 670388-24 (NC 60642x-04) pp. 89-92 and User's Manual 533 190-22 pp. 346-348 (behaviour only), and CamCraft's own Test Run records of an iTNC 530 programming station (docs/decisions/4095-native-205.md); the motion is the chain of `camcraft_motion` drilling::deep_peck.

use camcraft_cl::cl::{Cycle, CycleKind, MoveKind, lattice};
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::geometry::Point3;

use super::cycles::{DrillDef, q_get};
use super::exec::Machine;
use super::source::Block;
use crate::domain::{check_feed, check_len};
use crate::types::GcodeError;

/// The values of cycle 205 that the plain drilling cycles do not have (mm, mm/min).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peck205 {
    /// Decrement Q212: each plunging depth after the first is this much less.
    pub decrement: f64,
    /// Minimum plunging depth Q205: the decrement stops there.
    pub min_peck: f64,
    /// Chip-break depth Q257 inside a plunging depth; 0: no chip breaking.
    pub chip_depth: f64,
    /// Retract Q256 of a chip break.
    pub chip_retract: f64,
    /// Advance stop Q258 = Q259: the rapid back into the hole ends this far above the depth that the tool left.
    pub advance: f64,
    /// Deepened start Q379 below the surface; 0: none.
    pub start: f64,
    /// Feed Q253 from the surface to the deepened start.
    pub pre_feed: f64,
}

/// One move of the cycle in the hole, to a Z level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// A feed to the level at the feed rate.
    Feed(f64, f64),
    /// A rapid to the level.
    Rapid(f64),
    /// The retract of a chip break: straight up to the level at [`CHIP_RETRACT_FEED`].
    Hop(f64),
}

/// The feed of the retract of a chip break, mm/min (iTNC 530 NC 60642x-04: 670388-24 p. 92).
pub const CHIP_RETRACT_FEED: f64 = 3000.0;

/// Why a definition gives no motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// The Q parameter has a value whose motion this reader does not read.
    NotRead(&'static str, &'static str),
    /// The definition is not a hole that the cycle can make.
    Invalid(&'static str),
}

impl Refusal {
    pub fn at(&self, b: &Block) -> GcodeError {
        match self {
            Refusal::NotRead(q, why) => b.unsupported(&format!("CYCL DEF 205 {q}"), why),
            Refusal::Invalid(why) => b.invalid_cycle(&format!("CYCL DEF 205: {why}")),
        }
    }
}

/// The most plunging depths of one hole (the limit of the chain), and the most moves.
const MAX_PECKS: usize = 4096;
const MAX_STEPS: usize = 20_000;
/// A chip break nearer than this to a plunging depth is not read: the control makes a chip break on a plunging depth too, and the chain does not.
const BREAK_BAND: f64 = 0.01;
const EPS: f64 = 1e-9;

/// The cycle 205 values of a definition that this module reads: Q200 = 0 (the plunging depths count from the level where the tool starts) and Q258 = Q259 above 0. `None`: the definition is read as the plain drilling cycles are.
pub fn peck205(b: &Block, params: &[(u32, f64)]) -> Result<Option<Peck205>, GcodeError> {
    let v = |q: u32| q_get(params, q).unwrap_or(0.0);
    let advance = v(258);
    if v(200) != 0.0 || advance != v(259) || advance.is_nan() || advance <= 0.0 {
        return Ok(None);
    }
    let len = |q: u32, what: &str| -> Result<f64, GcodeError> {
        let x = check_len(b.line, what, v(q))?;
        if x < 0.0 {
            return Err(b.invalid_cycle(&format!("{what} ({x}) must not be negative")));
        }
        Ok(x)
    };
    let mut p = Peck205 {
        decrement: len(212, "decrement Q212")?,
        min_peck: len(205, "minimum plunging depth Q205")?,
        chip_depth: len(257, "chip-break depth Q257")?,
        chip_retract: len(256, "chip-break retract Q256")?,
        advance: len(258, "advance stop Q258")?,
        start: len(379, "deepened start Q379")?,
        pre_feed: 0.0,
    };
    if p.start > 0.0 {
        p.pre_feed = check_feed(b.line, v(253))?;
    }
    Ok(Some(p))
}

/// The moves of the cycle from the surface `top` (Q203, where the tool stands) to the last plunging depth on `bottom`, for the first plunging depth `peck0` (Q202) and the feed `feed` (Q206). The retract after the last plunging depth is the caller's.
pub fn steps(top: f64, bottom: f64, peck0: f64, feed: f64, p: &Peck205) -> Result<Vec<Step>, Refusal> {
    if p.decrement > 0.0 && (p.min_peck <= 0.0 || p.min_peck > peck0) {
        return Err(Refusal::NotRead("Q205", "a decrement with no minimum plunging depth, or with one above the plunging depth, is not read"));
    }
    if p.chip_depth > 0.0 && (p.chip_retract < 0.1 || p.chip_retract >= p.chip_depth) {
        return Err(Refusal::NotRead("Q256", "a chip-break retract below 0.1 mm, or not less than the chip-break depth, is not read"));
    }
    let mut out = Vec::new();
    let mut prev = top - p.start;
    if p.start > 0.0 {
        if prev <= bottom + EPS {
            return Err(Refusal::Invalid("the deepened start Q379 is not above the hole bottom"));
        }
        out.push(Step::Feed(prev, p.pre_feed));
    }
    let mut peck = peck0;
    for k in 1..=MAX_PECKS {
        if k >= 2 && p.decrement > 0.0 {
            peck = (peck - p.decrement).max(p.min_peck);
        }
        let last = prev - peck <= bottom + EPS;
        let target = if last { bottom } else { prev - peck };
        if p.chip_depth > 0.0 {
            // The count of the chip breaks starts again at each plunging depth.
            for j in 1_u32.. {
                let cut = prev - p.chip_depth * f64::from(j);
                if cut <= target - BREAK_BAND + EPS {
                    break;
                }
                if cut < target + BREAK_BAND - EPS {
                    return Err(Refusal::NotRead("Q257", "a chip break less than 0.01 mm from a plunging depth is not read"));
                }
                if out.len() >= MAX_STEPS {
                    return Err(Refusal::Invalid("the chip breaks need too many moves"));
                }
                out.push(Step::Feed(cut, feed));
                out.push(Step::Hop(cut + p.chip_retract));
            }
        }
        out.push(Step::Feed(target, feed));
        if last {
            return Ok(out);
        }
        if p.advance >= peck - EPS {
            return Err(Refusal::NotRead("Q258", "an advance stop that is not less than the plunging depth is not read"));
        }
        // Full retract to the surface, then back to the advance stop above the depth that the tool left.
        out.push(Step::Rapid(top));
        out.push(Step::Rapid(target + p.advance));
        prev = target;
    }
    Err(Refusal::Invalid("the plunging depths need too many pecks"))
}

impl Machine<'_> {
    /// Run cycle 205 at the current XY position: rapid to the surface, the moves of `steps`, rapid back to the surface and to the 2nd set-up clearance if it is higher.
    pub fn peck205_call(&mut self, b: &Block, d: &DrillDef, p: &Peck205) -> Result<(), GcodeError> {
        let moves = steps(d.surface_z, d.bottom_z, d.peck, d.feed, p).map_err(|r| r.at(b))?;
        let (hx, hy) = (self.pos.x, self.pos.y);
        let at = |z: f64| Point3::new(hx, hy, z);
        self.push_line(b, MoveKind::Rapid, at(d.r_z), None);
        let first_move = self.current.builder.moves_len();
        for step in moves {
            match step {
                Step::Feed(z, f) => self.push_line(b, MoveKind::Plunge, at(z), Some(f)),
                Step::Hop(z) => self.push_line(b, MoveKind::Feed, at(z), Some(CHIP_RETRACT_FEED)),
                Step::Rapid(z) => self.push_line(b, MoveKind::Rapid, at(z), None),
            }
        }
        self.push_line(b, MoveKind::Rapid, at(d.clear_z), None);
        self.current.builder.push_cycle(Cycle {
            kind: CycleKind::Deep,
            xy: Point2::new(lattice(hx), lattice(hy)),
            r_z: lattice(d.r_z),
            bottom_z: lattice(d.bottom_z),
            entry_z: lattice(d.surface_z),
            peck: lattice(d.peck),
            dwell: d.dwell,
            first_move,
            deep: None,
        });
        Ok(())
    }
}
