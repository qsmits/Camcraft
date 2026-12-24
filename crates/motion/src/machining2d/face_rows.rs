//! The stepping ladder of the facing rows and its pass budget (#691),
//! split from `face` (400-line law); the evenly spaced ladder that meets an
//! exit pick (#7910, O13), and the row direction (F4).
//!
//! Provenance: our own; a plain arithmetic ladder, and the shop rule that a
//! face mill runs along the long side in as few rows as it can. No vendor
//! material consulted.

use super::face::FaceParams;
use super::gen_error::GenError;
use super::pocket::MIN_STEP;
use crate::geo2d::Region;

/// Refuses a pass spacing `step` wider than the `reach` one pass clears:
/// a band of material would stand between the passes. The one law of the
/// 2D Pocket and the Face; `whose` says what sets the reach. The stated
/// limit is rounded down, so the number in the text is always accepted.
pub(super) fn within_reach(what: &str, step: f64, reach: f64, whose: &str) -> Result<(), GenError> {
    if step <= reach + 1e-9 {
        return Ok(());
    }
    let most = (reach * 1e3 + 1e-6).floor() * 1e-3;
    Err(GenError::Invalid(format!(
        "{what} {step:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for {whose})"
    )))
}

/// Refuses by name a Face stepover wider than its tool clears (#8127).
/// Only rows side by side can leave a band: a face that takes one row reads
/// no stepover and passes. `width` is what the tool cuts flat at the face in
/// one row (`Tool::face_width`: the diameter at the tip less two corner
/// radii), which [`FaceParams`] does not carry; `face` itself asks with the
/// diameter, the bound that holds for every tool.
pub fn face_stepover_clears(region: &Region, p: &FaceParams, width: f64) -> Result<(), GenError> {
    p.validate()?;
    let Some((lo, hi)) = region.bounds() else {
        return Ok(()); // the facing law refuses an empty footprint by name
    };
    rows_clear(face_rows(lo.y, hi.y, p)?.len(), p, width)
}

/// [`face_stepover_clears`] for a face of `rows` rows.
pub(super) fn rows_clear(rows: usize, p: &FaceParams, width: f64) -> Result<(), GenError> {
    if rows < 2 {
        return Ok(());
    }
    let d = p.tool_diameter;
    if width.is_nan() || width < MIN_STEP {
        return Err(GenError::Invalid(format!(
            "stepover {:.3} mm leaves ridges between the rows: the corner radius of the {d:.3} mm tool leaves it no flat to face with - use a flat end mill, or a bull-nose with a smaller corner radius",
            p.stepover
        )));
    }
    if width < d - 1e-9 {
        let whose = format!("this tool: of its {d:.3} mm diameter, only the flat at the tip clears the face");
        return within_reach("stepover", p.stepover, width, &whose);
    }
    within_reach("stepover", p.stepover, width, "this tool")
}

/// The Y of each row of a face over `lo..hi`, low to high.
pub(super) fn face_rows(lo: f64, hi: f64, p: &FaceParams) -> Result<Vec<f64>, GenError> {
    let (d, r, [o0, o1]) = (p.tool_diameter, p.tool_diameter * 0.5, p.edge_over);
    if hi - lo + o0 + o1 > d {
        return band(lo - o0, hi + o1, r, p.stepover);
    }
    // One pass. Centred, its flat (the diameter less two overruns) covers
    // the band where both edges are free. With one free edge the band can be
    // wider than the flat: the row then moves its flat to that edge (#8127).
    // It goes less far past the other edge than the centred row does.
    if hi - lo > d - 2.0 * o0.max(o1) {
        if o1 == 0.0 && o0 > 0.0 {
            return Ok(vec![lo - o0 + r]);
        }
        if o0 == 0.0 && o1 > 0.0 {
            return Ok(vec![hi + o1 - r]);
        }
    }
    band(lo, hi, r, p.stepover)
}

/// Row centers banding [a + r, b - r]: start at the low edge's coverage
/// center, stride by `step`, and always end exactly at the high edge's
/// coverage center (a stride that would overshoot is replaced by that
/// snap; a band thinner than one tool diameter gets the single center
/// row). Never empty, never unsorted.
pub(super) fn band(a: f64, b: f64, r: f64, step: f64) -> Result<Vec<f64>, GenError> {
    let (first, last) = (a + r, b - r);
    let span = last - first;
    if span <= 0.0 {
        return Ok(vec![(a + b) * 0.5]);
    }
    pass_budget("stepover", span, step)?;
    let tol = span * 1e-9;
    let mut ys = vec![first];
    let mut y = first;
    while y + step < last - tol {
        y += step;
        ys.push(y);
    }
    if last - *ys.last().unwrap_or(&first) > tol {
        ys.push(last);
    }
    Ok(ys)
}

/// `rows` row centres spaced evenly over [a + r, b - r], both ends exactly
/// as [`band`] lays them (#7910, O13: the ladder that meets an exit pick
/// with a stepover at or under the one set). Fewer than two rows, or a band
/// thinner than the tool, is the single centre row.
pub(super) fn even(a: f64, b: f64, r: f64, rows: usize) -> Vec<f64> {
    let (first, last) = (a + r, b - r);
    if rows < 2 || last <= first {
        return vec![(a + b) * 0.5];
    }
    let gaps = (rows - 1) as f64;
    (0..rows).map(|i| if i + 1 == rows { last } else { first + (last - first) * i as f64 / gaps }).collect()
}

/// Which way a Face's rows run (#7910, F4). `AlongX` is every file saved
/// before the choice: the rows run along X and step in Y.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FaceRows {
    #[default]
    AlongX,
    AlongY,
    /// Along the side that needs fewer rows, and on a tie along the longer
    /// side: a cutter wider than the area makes one centre row along it.
    Auto,
}

/// What a Face created since the first-five-minutes walk asks of the facer
/// on top of [`super::FaceParams`] (#7910): rows spaced evenly over the
/// band (the stepover only goes down, the row count stays the
/// ladder's). The entry's drop to just over the stock is main's
/// `FaceParams::stock_top` (`face_stage::feed_stop`), for every Face.
/// `default()` is every earlier Face, to the byte.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FaceLaw {
    /// Space the rows evenly at the ladder's own row count.
    pub even_rows: bool,
}

impl FaceRows {
    /// Do the rows run along Y over a footprint of `size` (its X and its Y
    /// extent) with a `d` mm cutter at `stepover`? A size or a step that
    /// is not usable keeps the rows along X (the generator refuses it).
    #[must_use]
    pub fn along_y(self, size: (f64, f64), d: f64, stepover: f64) -> bool {
        match self {
            FaceRows::AlongX => false,
            FaceRows::AlongY => true,
            FaceRows::Auto => {
                let usable = [size.0, size.1, d, stepover].iter().all(|v| v.is_finite()) && stepover > 0.0;
                if !usable {
                    return false;
                }
                // The rows a band of `span` takes: one centre row when the
                // tool covers it, else the ladder of [`band`].
                let rows = |span: f64| if span <= d { 1.0 } else { ((span - d) / stepover).ceil() + 1.0 };
                let (along_x, along_y) = (rows(size.1), rows(size.0));
                along_y < along_x || (along_y == along_x && size.1 > size.0)
            }
        }
    }
}

/// Most passes (rows or levels) one stepping ladder may lay (#691). A
/// step so small it would need more is refused by name before a single
/// entry is allocated: a 1e-9 mm stepover once asked for ~10^10 rows and
/// aborted the process on the failed allocation.
pub const MAX_PASSES: f64 = 100_000.0;

/// Refuses a `step` that would ladder `span` in more than [`MAX_PASSES`]
/// passes, or that cannot advance the coordinate at all (not finite, not
/// positive, or below the span's float resolution, where `y + step == y`
/// and the ladder would never end).
pub(super) fn pass_budget(what: &str, span: f64, step: f64) -> Result<(), GenError> {
    let n = span / step;
    let stalls = span + step == span;
    if !(step.is_finite() && step > 0.0) || !n.is_finite() || n > MAX_PASSES || stalls {
        return Err(GenError::Invalid(format!(
            "{what} {step} mm over {span:.3} mm needs more than {MAX_PASSES} passes - raise the {what}"
        )));
    }
    Ok(())
}
