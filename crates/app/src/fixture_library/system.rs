//! Workholding library slice 42j: a zero-point SYSTEM as a library item:
//! how a pallet, a vise or a holder locates on a receiver of the table. The
//! user states the figures of the system in his shop: the pattern (one stud
//! with a key for the turn, or studs on a grid), the stud diameter, the
//! clamping height, the datum, the turns that the locating permits and
//! optionally the body of the receiver. An item that fits a system holds a
//! copy of the figures ([`Fits`]), so a library file goes to another shop
//! without the system. Two systems agree by their figures, never by name.
//!
//! The shipped entries are generic patterns named by their geometry; their
//! sizes are round figures of our own, not those of any maker.
//! Nothing here places a fixture or moves a work zero (slices 42f to 42i).
//! Provenance: our own model; stud-and-key and stud-pattern location is
//! common shop practice (machine-shop handbooks). No maker's figure, name,
//! drawing or model was used.

use serde::{Deserialize, Serialize};

use crate::accessory::subplate::SPACING_TOL;

/// The most studs a pattern has along one side.
pub const MAX_SIDE: u32 = 8;
/// The most turns a key permits in a revolution (one for each degree).
pub const MAX_TURNS: u32 = 360;
/// No length of a system past this (mm): a typo, never a real one.
pub const MAX_LEN: f64 = 2000.0;
/// How far two stud diameters or clamping heights differ and still agree
/// (mm): the figures are typed, so this is number dust only.
pub const FIGURE_TOL: f64 = 1e-3;

/// How a fixture locates on the receiver.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Pattern {
    /// One stud at the centre and a key that gives the turn.
    StudKey,
    /// `columns` x `rows` studs, `spacing_x` and `spacing_y` apart (mm; the
    /// spacing along a side of one stud says nothing).
    Studs { columns: u32, rows: u32, spacing_x: f64, spacing_y: f64 },
}

/// The point that the receiver's position names, on the seat face (the face
/// the fixture stands on, the clamping height over the receiver's face).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Datum {
    /// The centre of the pattern (the stud's axis for one stud).
    #[default]
    PatternCentre,
    /// The axis of the first stud, at the front left.
    FirstStud,
}

/// The receiver's body: a plain round or square block under its face,
/// centred on the pattern.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SystemBody {
    pub round: bool,
    /// The diameter, or the side of the square (mm).
    pub size: f64,
    /// From the receiver's face down (mm).
    pub height: f64,
}

/// A zero-point system's figures (mm).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ZeroPointSystem {
    pub pattern: Pattern,
    pub stud_diameter: f64,
    /// From the receiver's face to the seat of the fixture.
    pub clamping_height: f64,
    #[serde(default)]
    pub datum: Datum,
    /// How many turns, evenly spaced in a revolution, the locating permits.
    pub turns: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<SystemBody>,
}

/// The system that a library item fits: its name when it was picked, and a
/// copy of its figures.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fits {
    pub name: String,
    pub system: ZeroPointSystem,
}

impl Fits {
    /// The law: a name, and the system's own.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("the zero-point system it fits has no name".into());
        }
        self.system.check().map_err(|why| format!("the zero-point system '{}' it fits: {why}", self.name))
    }
}

/// A length of the system: finite, over zero, at most [`MAX_LEN`].
fn length(what: &str, v: f64) -> Result<(), String> {
    if !v.is_finite() {
        return Err(format!("the {what} must be a finite length (got {v})"));
    }
    if v <= 0.0 {
        return Err(format!("the {what} must be more than zero (got {v} mm)"));
    }
    if v > MAX_LEN {
        return Err(format!("the {what} {v:.3} mm is over {MAX_LEN} mm"));
    }
    Ok(())
}

impl ZeroPointSystem {
    /// A system of one stud and a key with generic figures: where the
    /// editor of a new system starts.
    #[must_use]
    pub fn stud_and_key() -> Self {
        Self { pattern: Pattern::StudKey, stud_diameter: 20.0, clamping_height: 20.0, datum: Datum::PatternCentre, turns: 4, body: None }
    }

    /// Generic studs on a grid, 100 mm apart.
    #[must_use]
    pub fn studs(columns: u32, rows: u32) -> Self {
        let pattern = Pattern::Studs { columns, rows, spacing_x: 100.0, spacing_y: 100.0 };
        let turns = if columns == rows { 4 } else { 2 };
        Self { pattern, turns, ..Self::stud_and_key() }
    }

    /// The law of the figures: finite lengths over zero, two studs or more
    /// on a grid, studs that do not touch, turns that bring the pattern onto
    /// itself, a body that carries every stud. Refusals name the figure.
    pub fn check(&self) -> Result<(), String> {
        length("stud diameter", self.stud_diameter)?;
        length("clamping height", self.clamping_height)?;
        if !(1..=MAX_TURNS).contains(&self.turns) {
            return Err(format!("the permitted turns must be 1 to {MAX_TURNS} (got {})", self.turns));
        }
        if let Pattern::Studs { columns, rows, spacing_x, spacing_y } = self.pattern {
            if !(1..=MAX_SIDE).contains(&columns) || !(1..=MAX_SIDE).contains(&rows) {
                return Err(format!("a stud pattern has 1 to {MAX_SIDE} studs along each side (got {columns} x {rows})"));
            }
            if columns * rows < 2 {
                return Err("a stud pattern has two studs or more: one stud needs a key for the turn".into());
            }
            for (n, axis, v) in [(columns, "stud spacing in X", spacing_x), (rows, "stud spacing in Y", spacing_y)] {
                if n < 2 {
                    if !v.is_finite() {
                        return Err(format!("the {axis} must be a finite length (got {v})"));
                    }
                    continue;
                }
                length(axis, v)?;
                if v <= self.stud_diameter {
                    return Err(format!("the {axis} {v:.3} mm must be more than the stud diameter {:.3} mm", self.stud_diameter));
                }
            }
            let own = self.pattern.own_turns();
            if !own.is_multiple_of(self.turns) {
                let may = if own == 4 { "1, 2 or 4" } else { "1 or 2" };
                return Err(format!("this stud pattern comes onto itself in {may} turns, not {}", self.turns));
            }
        }
        if let Some(b) = &self.body {
            length("body size", b.size)?;
            length("body height", b.height)?;
            let r = 0.5 * self.stud_diameter;
            let over = self.stud_points().iter().any(|[x, y]| {
                if b.round { x.hypot(*y) + r > 0.5 * b.size + FIGURE_TOL } else { x.abs().max(y.abs()) + r > 0.5 * b.size + FIGURE_TOL }
            });
            if over {
                return Err(format!("the body {:.3} mm does not carry every stud", b.size));
            }
        }
        Ok(())
    }

    /// Each stud's axis from the centre of the pattern, the first at the
    /// front left. A pattern past [`MAX_SIDE`] is cut there (the law refuses
    /// it; a drawing of a draft must not run away).
    #[must_use]
    pub fn stud_points(&self) -> Vec<[f64; 2]> {
        let Pattern::Studs { columns, rows, spacing_x, spacing_y } = self.pattern else { return vec![[0.0, 0.0]] };
        let (nx, ny) = (columns.clamp(1, MAX_SIDE), rows.clamp(1, MAX_SIDE));
        let at = |k: u32, n: u32, s: f64| if n < 2 { 0.0 } else { (f64::from(k) - 0.5 * f64::from(n - 1)) * s };
        (0..ny).flat_map(|j| (0..nx).map(move |i| [at(i, nx, spacing_x), at(j, ny, spacing_y)])).collect()
    }

    /// The datum from the centre of the pattern.
    #[must_use]
    pub fn datum_point(&self) -> [f64; 2] {
        match self.datum {
            Datum::PatternCentre => [0.0, 0.0],
            Datum::FirstStud => self.stud_points().first().copied().unwrap_or([0.0, 0.0]),
        }
    }

    /// The first figure in which `other` does not agree with this system
    /// (`None`: they agree and a fixture of one stands on the other): the
    /// pattern with its count, the spacing (within [`SPACING_TOL`]), the
    /// stud diameter and the clamping height. The name, the datum, the turns
    /// and the body do not decide.
    #[must_use]
    pub fn differs(&self, other: &Self) -> Option<&'static str> {
        let far = |a: f64, b: f64, tol: f64| (a - b).abs().partial_cmp(&tol).is_none_or(std::cmp::Ordering::is_gt);
        match (self.pattern, other.pattern) {
            (Pattern::StudKey, Pattern::StudKey) => {}
            (
                Pattern::Studs { columns, rows, spacing_x, spacing_y },
                Pattern::Studs { columns: c, rows: r, spacing_x: x, spacing_y: y },
            ) => {
                if (columns, rows) != (c, r) {
                    return Some("pattern");
                }
                if (columns > 1 && far(spacing_x, x, SPACING_TOL)) || (rows > 1 && far(spacing_y, y, SPACING_TOL)) {
                    return Some("stud spacing");
                }
            }
            _ => return Some("pattern"),
        }
        if far(self.stud_diameter, other.stud_diameter, FIGURE_TOL) {
            return Some("stud diameter");
        }
        far(self.clamping_height, other.clamping_height, FIGURE_TOL).then_some("clamping height")
    }
}

impl Pattern {
    /// How many turns bring a stud grid onto itself: 4 for a square one, 2
    /// for any other ([`MAX_TURNS`] for one stud, whose key decides).
    #[must_use]
    pub fn own_turns(&self) -> u32 {
        match *self {
            Pattern::StudKey => MAX_TURNS,
            Pattern::Studs { columns, rows, spacing_x, spacing_y } if columns == rows && (spacing_x - spacing_y).abs() <= FIGURE_TOL => 4,
            Pattern::Studs { .. } => 2,
        }
    }
}

/// The shipped systems: patterns named by their geometry.
#[must_use]
pub fn shipped() -> [(&'static str, ZeroPointSystem); 3] {
    [
        ("One stud + key", ZeroPointSystem::stud_and_key()),
        ("Two studs", ZeroPointSystem::studs(2, 1)),
        ("Four studs, square", ZeroPointSystem::studs(2, 2)),
    ]
}

/// The note of each shipped system.
pub const GENERIC: &str = "Generic figures: duplicate it and enter those of your own system";

#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;
