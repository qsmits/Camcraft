//! The shank holder (workholding slice 42k): a holder for small parts and
//! electrode blanks. A block stands on the table and takes a round shank
//! with a key for its turn; the part is bolted to the end of the shank. Its
//! frame has the origin in the centre of the shank's end (the part seat), +z
//! up out of it: the shank runs down to the block's top face, the block
//! below. So a longer shank lowers the block and leaves the part where it
//! stands. Upright only: the axis is z.
//!
//! The solid is the block (its bore drawn solid), the shank as a polygon
//! around its circle, and the key beside the shank on the block's top: three
//! shells that touch and never overlap. The bolt that holds the part is not
//! drawn: it is in the part.
//!
//! Provenance: our own generic figures and geometry (a 20 mm shank in a
//! plain square block); no maker's figure, drawing or model was used.

use serde::{Deserialize, Serialize};

use super::{Accessory, mesh};
use crate::geometry::{Aabb, Point3, Triangle};

/// How far the shank's axis or its end may stand from the middle of the
/// stock's underside and still count as under it (mm): the limit of each
/// other fixture that stands at the stock.
pub const SEAT_TOL: f64 = crate::held_stock::TOL;

/// A shank holder's figures (mm), its key and the turn the shank stands at.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShankHolder {
    /// From the block's top face to the end of the shank.
    pub shank_length: f64,
    pub shank_diameter: f64,
    /// How far the key stands out from the shank; it is as wide and high.
    pub key_size: f64,
    pub block_length: f64,
    pub block_width: f64,
    pub block_height: f64,
    /// How many turns of the shank the key permits: 1, 2 or 4.
    pub key_positions: u32,
    /// The turn the shank stands at in the block, degrees (0, 90, 180, 270).
    #[serde(default)]
    pub key_turn: u32,
}

impl ShankHolder {
    /// Generic figures: a 20 mm shank 60 mm long in an 80 x 80 x 50 block.
    #[must_use]
    pub fn generic() -> Self {
        Self {
            shank_length: 60.0,
            shank_diameter: 20.0,
            key_size: 4.0,
            block_length: 80.0,
            block_width: 80.0,
            block_height: 50.0,
            key_positions: 4,
            key_turn: 0,
        }
    }

    /// Each length: key, label, value.
    pub fn dims_mut(&mut self) -> Vec<(&'static str, &'static str, &mut f64)> {
        vec![
            ("shank_length", "Shank length", &mut self.shank_length),
            ("shank_diameter", "Shank diameter", &mut self.shank_diameter),
            ("key_size", "Key size", &mut self.key_size),
            ("block_length", "Block length", &mut self.block_length),
            ("block_width", "Block width", &mut self.block_width),
            ("block_height", "Block height", &mut self.block_height),
        ]
    }

    /// The law past "every length finite, over zero" (`Accessory::check`):
    /// the shank goes into the block, the key is on the shank, the key's
    /// turns are quarters and the shank stands at one of them.
    pub fn check(&self, what: &str) -> Result<(), String> {
        let across = 2.0 * mesh::stud_radius(self.shank_diameter);
        let side = self.block_length.min(self.block_width);
        if across >= side {
            return Err(format!(
                "{what} shank diameter {:.3} mm (enclosing {across:.3} mm) must be less than the block's {side:.3} mm side",
                self.shank_diameter
            ));
        }
        if self.key_size > self.shank_length {
            return Err(format!("{what} key size {:.3} mm must not be more than the shank length {:.3} mm", self.key_size, self.shank_length));
        }
        if ![1, 2, 4].contains(&self.key_positions) {
            return Err(format!("{what} key positions must be 1, 2 or 4 (got {})", self.key_positions));
        }
        if !self.permits(self.key_turn) {
            return Err(format!("{what} key turn {}° is not one that its key permits ({})", self.key_turn, self.turns_words()));
        }
        Ok(())
    }

    /// Whether the key permits the shank to stand at `turn` degrees.
    #[must_use]
    pub fn permits(&self, turn: u32) -> bool {
        turn < 360 && [1, 2, 4].contains(&self.key_positions) && turn.is_multiple_of(360 / self.key_positions)
    }

    /// The turns that the key permits, in words: "0° and 180°".
    #[must_use]
    pub fn turns_words(&self) -> &'static str {
        match self.key_positions {
            1 => "0° only",
            2 => "0° and 180°",
            _ => "0°, 90°, 180° and 270°",
        }
    }

    /// From the end of the shank (the part's underside) to the block's
    /// underside.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.shank_length + self.block_height
    }

    /// The shells: the block, the shank, the key at its turn.
    #[must_use]
    pub fn solid(&self) -> Vec<Triangle> {
        let p = Point3::new;
        let (hx, hy, face) = (0.5 * self.block_length, 0.5 * self.block_width, -self.shank_length);
        let mut t = mesh::cuboid(p(-hx, -hy, -self.height()), p(hx, hy, face));
        t.extend(mesh::stud(0.0, 0.0, self.shank_diameter, face, 0.0));
        let (r, k) = (mesh::stud_radius(self.shank_diameter), self.key_size);
        let (near, far, half) = (r, r + k, 0.5 * k);
        let (lo, hi) = match self.key_turn {
            90 => ((-half, near), (half, far)),
            180 => ((-far, -half), (-near, half)),
            270 => ((-half, -far), (half, -near)),
            _ => ((near, -half), (far, half)),
        };
        t.extend(mesh::cuboid(p(lo.0, lo.1, face), p(hi.0, hi.1, face + k)));
        t
    }
}

/// Where the end of an upright shank goes under stock box `stock`: the
/// middle of its underside.
pub fn seat_under(stock: &Aabb) -> Result<Point3, String> {
    let at = Point3::new(0.5 * (stock.min.x + stock.max.x), 0.5 * (stock.min.y + stock.max.y), stock.min.z);
    if at.is_finite() { Ok(at) } else { Err("the stock box is not finite".into()) }
}

/// The holder of accessory `a`, if it is one.
#[must_use]
pub fn of(a: &Accessory) -> Option<&ShankHolder> {
    match a {
        Accessory::ShankHolder(h) => Some(h),
        _ => None,
    }
}

impl Accessory {
    /// How many turns a shank holder's key permits, to set (`None`: no key).
    pub fn key_positions_mut(&mut self) -> Option<&mut u32> {
        match self {
            Self::ShankHolder(h) => Some(&mut h.key_positions),
            _ => None,
        }
    }

    /// Does this kind fit to the setup's stock (a lathe chuck closes on it,
    /// a shank holder stands under it)?
    #[must_use]
    pub fn fits_to_stock(&self) -> bool {
        super::chuck::is_chuck(self) || of(self).is_some()
    }
}
