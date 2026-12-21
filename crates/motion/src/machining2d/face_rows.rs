//! The stepping ladder of the facing rows and its pass budget (#691),
//! split from `face` (400-line law); the evenly spaced ladder that meets an
//! exit pick (#7910, O13), and the row direction (F4).
//!
//! Provenance: our own; a plain arithmetic ladder, and the shop rule that a
//! face mill runs along the long side in as few rows as it can. No vendor
//! material consulted.

use super::gen_error::GenError;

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
/// ladder's), and an entry that rapids down to `feed_z` - just over the
/// stock that stands - and feeds only from there. `default()` is every
/// earlier Face, to the byte.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FaceLaw {
    /// Space the rows evenly at the ladder's own row count.
    pub even_rows: bool,
    /// The height the entry rapids down to before it feeds; read only
    /// where it lies between the cut level and the clearance plane.
    pub feed_z: Option<f64>,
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
