//! Parallels fitted under the stock inside a built-in vise (#789; moved out
//! of `accessory` unchanged by workholding slice 42k).
//!
//! Provenance: our own geometry; parallels under the work in a vise are
//! common shop practice.

use crate::geometry::{Aabb, Point3, quat_conjugate, quat_rotate_point};
use crate::schema::Location;

/// Parallels fitted under the stock inside a built-in vise: the height,
/// the spacing, the vise's new pose and the parallels' pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParallelsFit {
    pub height: f64,
    pub spacing: f64,
    pub vise: Location,
    pub parallels: Location,
}

/// Fit parallels `thickness` thick under stock box `stock` inside the
/// vise standing at `pose`, `jaw_height` tall and `opening` open, so the
/// stock's top stands `above` over the jaws: the parallels' height is the
/// jaw height plus `above` less the stock's height (all along the vise's
/// own z), the vise drops so its floor is that far under the stock, and
/// the pair stands on the floor against both jaws. Refused by name when
/// the stock already stands that high, or two parallels do not fit in
/// the opening.
pub fn fit_parallels(pose: &Location, jaw_height: f64, opening: f64, stock: &Aabb, thickness: f64, above: f64) -> Result<ParallelsFit, String> {
    if !above.is_finite() || above < 0.0 {
        return Err(format!("the stock's height over the jaws must be zero or more (got {above} mm)"));
    }
    fit(pose, jaw_height, opening, stock, thickness, Size::Above(above))
}

/// The stock above the jaws for a real pair. It may still be below the
/// jaw top. The one mm edge threshold is shared with the vise seat law.
pub fn parallel_above(jaw_height: f64, tall: f64, height: f64) -> Result<f64, String> {
    if !height.is_finite() || height <= 0.0 || !tall.is_finite() || !jaw_height.is_finite() {
        return Err("parallels need a finite positive height and known stock and jaws".into());
    }
    let grip = jaw_height - height;
    if grip <= 0.0 {
        return Err("higher than the jaws hold".into());
    }
    if grip.min(tall) < crate::vise_grip::EDGE {
        return Err(format!("the stock would stand on less than {} mm in the jaws", crate::vise_grip::EDGE));
    }
    Ok(tall - grip)
}

pub(crate) fn spacing(opening: f64, thickness: f64) -> Result<f64, String> {
    let spacing = opening - 2.0 * thickness;
    if !thickness.is_finite() || thickness <= 0.0 || !spacing.is_finite() || spacing <= 0.0 {
        return Err(format!(
            "two {thickness:.3} mm parallels do not fit in the vise's {opening:.3} mm jaw opening"
        ));
    }
    Ok(spacing)
}

enum Size {
    Above(f64),
    Fixed(f64),
}

pub(crate) fn fixed_fit(
    pose: &Location,
    jaw_height: f64,
    opening: f64,
    stock: &Aabb,
    thickness: f64,
    height: f64,
) -> Result<ParallelsFit, String> {
    fit(pose, jaw_height, opening, stock, thickness, Size::Fixed(height))
}

fn fit(pose: &Location, jaw_height: f64, opening: f64, stock: &Aabb, thickness: f64, size: Size) -> Result<ParallelsFit, String> {
    let inv = quat_conjugate(pose.rot);
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for k in 0..8 {
        let c = Point3::new(
            if k & 1 == 0 { stock.min.x } else { stock.max.x },
            if k & 2 == 0 { stock.min.y } else { stock.max.y },
            if k & 4 == 0 { stock.min.z } else { stock.max.z },
        );
        let local = quat_rotate_point(inv, c - pose.pos);
        lo = lo.min(local.z);
        hi = hi.max(local.z);
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return Err("the stock box is not finite".into());
    }
    let tall = hi - lo;
    let height = match size {
        Size::Above(above) => jaw_height + above - tall,
        Size::Fixed(height) => {
            parallel_above(jaw_height, tall, height)?;
            height
        }
    };
    if height <= 0.0 {
        return Err(format!(
            "the stock is {tall:.3} mm tall: on the vise floor it already stands {:.3} mm over the jaws - no parallels fit under it",
            tall - jaw_height
        ));
    }
    let spacing = spacing(opening, thickness)?;
    let drop = quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, lo - height));
    let vise = Location {
        pos: Point3::new(pose.pos.x + drop.x, pose.pos.y + drop.y, pose.pos.z + drop.z),
        rot: pose.rot,
    };
    let mid = quat_rotate_point(pose.rot, Point3::new(0.0, -0.5 * opening, 0.0));
    let parallels = Location {
        pos: Point3::new(vise.pos.x + mid.x, vise.pos.y + mid.y, vise.pos.z + mid.z),
        rot: pose.rot,
    };
    Ok(ParallelsFit {
        height,
        spacing,
        vise,
        parallels,
    })
}
