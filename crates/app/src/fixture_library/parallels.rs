//! A machinist's pairs of parallels. The owner's workshop sizes are suggestions
//! until saved. The file edit follows the fixture library's checked replacement.
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{LibraryError, change_library};
use crate::accessory::Accessory;

/// Actual steel, in mm. Spacing belongs to the vise fit, never to the pair.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParallelSize {
    pub height: f64,
    pub thickness: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
}

impl ParallelSize {
    /// Use the built-in pair's length when only the section is known.
    #[must_use]
    pub fn accessory(self) -> Accessory {
        Accessory::Parallels {
            height: self.height,
            thickness: self.thickness,
            length: self.length.unwrap_or(6.0 * 25.4),
            spacing: 4.0 * 25.4,
        }
    }
}

#[must_use]
pub fn starter_parallels() -> Vec<ParallelSize> {
    [14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 35, 40, 45, 50]
        .into_iter()
        .map(|h| ParallelSize {
            height: f64::from(h),
            thickness: 8.0,
            length: None,
        })
        .collect()
}

/// Rows can have the same height with different sections. Keep their order
/// within a height so the first such pair is the one a typed value selects.
pub fn check_parallels(rows: &[ParallelSize]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for (i, &row) in rows.iter().enumerate() {
        let n = i.saturating_add(1);
        row.accessory()
            .check()
            .map_err(|why| format!("Row {n}: {why}"))?;
        if !seen.insert((
            row.height.to_bits(),
            row.thickness.to_bits(),
            row.length.map(f64::to_bits),
        )) {
            return Err(format!("Row {n} repeats a pair of parallels."));
        }
    }
    Ok(())
}

#[must_use]
pub fn matching_parallel(rows: &[ParallelSize], height: f64) -> Option<ParallelSize> {
    if !height.is_finite() || height <= 0.0 {
        return None;
    }
    // Allow roundoff at exactly one hundredth after subtraction.
    let tolerance = 0.01 + 4.0 * f64::EPSILON * height.max(1.0);
    let distance = |p: &ParallelSize| (p.height - height).abs();
    rows.iter()
        .filter(|p| distance(p) <= tolerance)
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .copied()
}

/// Re-read under the same lock as every other fixture edit. Compare only
/// what the editor showed. A different window may have saved a vise meanwhile.
pub fn save_parallels(
    path: &Path,
    seen: Option<&[ParallelSize]>,
    mut rows: Vec<ParallelSize>,
) -> Result<(), LibraryError> {
    check_parallels(&rows).map_err(LibraryError::Refused)?;
    rows.sort_by(|a, b| a.height.total_cmp(&b.height));
    change_library(path, |lib| {
        if lib.parallels.as_deref() != seen {
            return Err(LibraryError::Refused(
                "The parallels changed in another window. Reopen the editor to see them.".into(),
            ));
        }
        lib.parallels = Some(rows);
        Ok(())
    })
}

/// Refuse the whole edit on a damaged set. Treating it as a starter set would
/// lose the original rows the next time even an unrelated fixture was saved.
pub(super) fn read(
    lib: &mut super::Library,
    value: Option<&serde_json::Value>,
    version: u64,
) -> Result<(), String> {
    if let Some(value) = value {
        let mut rows: Vec<ParallelSize> =
            serde_json::from_value(value.clone()).map_err(|e| format!("Invalid parallels: {e}"))?;
        check_parallels(&rows)?;
        rows.sort_by(|a, b| a.height.total_cmp(&b.height));
        lib.parallels = Some(rows);
    }
    if lib.version() == super::VERSION_4 && version != super::VERSION_4 {
        return Err("A fixture library with fixed parallels requires version 4.".into());
    }
    if version == super::VERSION_4 && lib.version() != version {
        return Err("The version 4 fixture library is missing its parallels.".into());
    }
    Ok(())
}
