//! The conditional project file step of a Contour's outside choice and of a
//! height that follows a picked wall (#6367, #6099). Own design note: the
//! conditional-step pattern of `max_chip_load_version.rs`.

use super::tool_numbers_on_version::TOOL_NUMBERS_ON_PROJECT_VERSION;
use super::{EntityDto, HeightDto, HeightRefDto, ParamsDto};

/// v912, conditional: an operation cuts the outside of its model alone
/// (`area.outside_outline_only`), or a height follows a picked wall
/// (`wall_top`). An older reader ignores the first key and would cut the
/// outline of each hole too, so it must refuse the file by its version. A
/// file with neither keeps the version it had.
pub const OUTSIDE_OUTLINE_PROJECT_VERSION: u32 = super::preview_versions::OUTSIDE_OUTLINE;
const _: () = assert!(
    OUTSIDE_OUTLINE_PROJECT_VERSION > TOOL_NUMBERS_ON_PROJECT_VERSION,
    "the outside outline step must stand above every other conditional step"
);

/// The newer of `prev` and the v912 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if OUTSIDE_OUTLINE_PROJECT_VERSION > prev { OUTSIDE_OUTLINE_PROJECT_VERSION } else { prev }
}

/// Does an operation of `entities` hold one of the two?
pub(super) fn holds(entities: &[EntityDto]) -> bool {
    let wall = |h: &HeightDto| matches!(h.reference, HeightRefDto::WallTop { .. });
    entities.iter().filter_map(|entity| entity.operation.as_ref()).any(|op| {
        op.area.outside_outline_only
            || match &op.params {
                ParamsDto::Contour { top_z, .. } | ParamsDto::Trace { top_z, .. } | ParamsDto::Chamfer2D { top_z, .. } => wall(top_z),
                _ => false,
            }
    })
}

/// The version a save writes: `below` (the version of every other step), or
/// v912 when an operation holds one of the two.
pub(super) fn written(below: u32, holds: bool) -> u32 {
    if holds { below.max(OUTSIDE_OUTLINE_PROJECT_VERSION) } else { below }
}
