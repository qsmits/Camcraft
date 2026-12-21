//! The groups of the kinds on the operation page after the Contour pilot
//! (flow slices 13 to 15), one static list each. Each control names the
//! project-file field that it edits and the label of the row that draws it.
//!
//! Provenance: our own page design; no vendor material.

use super::super::{bodies, summary};
use super::{Field, Group, GroupId, on, param};

/// The Face (flow slice 13, Face proposal 2): no lead and no accuracy rows;
/// its start and exit sit on Geometry.
pub(super) static FACE: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Feed"),
            param("plunge_feed", "Plunge feed"),
            param("climb", "Climb milling"),
        ],
        summary: summary::face_tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), param("picks", "Start"), on(Field::Area, "Boundaries")],
        summary: summary::face_geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("tilt", "Tilted plane (3+2)"),
            param("clearance_z", "Clearance Z"),
            param("cut_z", "Cut Z"),
            param("floor_stock", "Floor stock"),
            param("top_z", "Top Z (first cut level)"),
            param("stepdown", "Stepdown"),
            param("equal_steps", "Equal depth steps"),
            param("picks.equal_steps", "Equal depth steps"),
        ],
        summary: summary::face_heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("stepover", "Stepover (Y spacing)"),
            param("blend_turns", "Arc turns at row ends"),
            param("blend_radius", "Arc radius"),
            param("holes", "Holes"),
        ],
        summary: summary::face_passes,
        rows: bodies::passes,
    },
];
