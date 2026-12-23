//! The groups of the Wire Contour on the operation page (flow slice 52,
//! frame 24 of flow v2): the wire set, no Heights (Q4: the part's top and
//! bottom are reference planes under Taper). Each control names the
//! project-file field that it edits and the label of the row that draws it,
//! so a field mark from the Issues card lands on its row.
//!
//! Provenance: our own page design; no vendor material.

use super::super::bodies;
use super::super::summary::wire as summary;
use super::{Field, Group, GroupId, on, param};

/// The Wire Contour's page.
pub(super) static WIRE_CONTOUR: &[Group] = &[
    Group { id: GroupId::Tool, controls: &[on(Field::Tool, "Tool")], summary: summary::tool, rows: bodies::wire_tool },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), param("side", "Side"), param("picks", "Start"), param("picks.start", "Start")],
        summary: summary::geometry,
        rows: bodies::wire_geometry,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("condition", "Main cut condition"),
            param("skims", "Skims"),
            param("burnout_clearance", "Burn out the pocket (no core)"),
        ],
        summary: summary::passes,
        rows: bodies::wire_passes,
    },
    Group {
        id: GroupId::Tabs,
        controls: &[
            param("tabs", "Hold with tabs"),
            param("capture", "Freed piece captured"),
            param("both_pieces_restrained", "Both pieces clamped through all passes"),
            param("stock_centered_in_xy_travel", "Stock centered in installed XY travel"),
        ],
        summary: summary::tabs,
        rows: bodies::tabs,
    },
    Group {
        id: GroupId::Leads,
        controls: &[
            param("lead_arc_radius", "Tangent arc lead-in and lead-out"),
            param("overlap", "Closing overlap"),
            param("clearance", "Run-out clearance"),
            param("picks.exit", "Exit"),
        ],
        summary: summary::leads,
        rows: bodies::leads,
    },
    Group {
        id: GroupId::Taper,
        controls: &[
            param("taper_deg", "Taper"),
            param("top_z", "Part top"),
            param("bottom_z", "Part bottom"),
            param("four_axis", "4-axis (upper and lower profiles)"),
        ],
        summary: summary::taper,
        rows: bodies::taper,
    },
    Group {
        id: GroupId::Accuracy,
        controls: &[
            param("compensation", "Compensation"),
            param("sharp_corners", "Sharp inside corners at the wire radius"),
            // The 4-axis block is one field of the file: this row names its
            // part, for a reader of the table (`Page::control` takes the
            // longest path that holds a changed one).
            param("four_axis.verify_tolerance", "Verify tolerance"),
        ],
        summary: summary::accuracy,
        rows: bodies::accuracy,
    },
];
