//! The Wire Contour on the page table (flow slice 52): its groups follow
//! the wire set, each section of a page is one group, and each control
//! names a field that the project file writes, so a field mark lands.
//! Gate map: covers ui::egui_app::op_page (table, table_kinds_wire).
//! Provenance: our own tests; no vendor material.

use camcraft_app::geo2d::Point2;
use camcraft_app::links::Compensation;
use camcraft_app::operation::{OpParams, OpType, WireFourAxis, WireSkim, WireTabs, seed_params};
use camcraft_app::path_picks::PathPick;
use serde_json::Value;

use super::{ChangedField, Field, GroupId, PAGES, WIRE, page_of};

/// A Wire Contour with every optional part stated, so the file writes
/// every key.
fn full_wire() -> OpParams {
    let OpParams::WireContour(mut w) = seed_params(OpType::WireContour.ordinal()) else {
        panic!("the seed of a Wire Contour is one");
    };
    w.condition = "C110".into();
    w.picks.start = vec![PathPick::xy(Point2::new(1.0, 2.0))];
    w.picks.exit = vec![PathPick::xy(Point2::new(3.0, 4.0))];
    w.tabs = Some(WireTabs { count: Some(1), width: Some(0.5), at: vec![[1.0, 1.0]], cutoff_condition: "C110".into() });
    w.capture = true;
    w.both_pieces_restrained = true;
    w.stock_centered_in_xy_travel = true;
    w.taper_deg = 1.5;
    w.burnout = Some(0.5);
    w.clearance = 2.0;
    w.skims = vec![WireSkim { condition: "S21".into(), reverse: true }];
    w.four_axis = Some(WireFourAxis { verify_tolerance: 0.01, ..WireFourAxis::default() });
    w.sharp_corners = true;
    w.overlap = 1.0;
    w.lead_arc_radius = Some(0.5);
    w.compensation = Compensation::Control;
    OpParams::WireContour(w)
}

/// The fields the file writes for `p`.
fn fields_of(p: &OpParams) -> serde_json::Map<String, Value> {
    let json = camcraft_app::project::params_to_json(p);
    json.as_object().and_then(|m| m.values().next()).and_then(Value::as_object).cloned().expect("the tagged object")
}

/// Q4: Tool, Geometry, Passes, Tabs, Entry and exit, Taper, Accuracy - no
/// Heights; the page draws them in that order.
#[test]
fn wire_page_groups_follow_the_wire_set() {
    let page = page_of(OpType::WireContour).expect("the Wire Contour is on the page");
    assert_eq!(page.set, WIRE);
    let shown: Vec<GroupId> = page.in_order().map(|g| g.id).collect();
    assert_eq!(
        shown,
        [GroupId::Tool, GroupId::Geometry, GroupId::Passes, GroupId::Tabs, GroupId::Leads, GroupId::Taper, GroupId::Accuracy]
    );
    assert!(!WIRE.contains(&GroupId::Heights), "Q4: no Heights group on a wire cut");
    let titles: Vec<&str> = shown.iter().map(|g| g.title()).collect();
    assert_eq!(titles, ["Tool", "Geometry", "Passes", "Tabs", "Entry and exit", "Taper", "Accuracy and output"]);
    // The planes are reference planes under Taper.
    for path in ["top_z", "bottom_z", "taper_deg", "four_axis"] {
        assert_eq!(page.control(ChangedField::Param(path)).map(|(g, _)| g.id), Some(GroupId::Taper), "{path}");
    }
}

/// Each group of a page has its own section (the fold state, the field
/// mark and `op_tab` key by it), and no two group names share one.
#[test]
fn every_section_of_a_page_is_unique() {
    let all = [
        GroupId::Tool,
        GroupId::Geometry,
        GroupId::Heights,
        GroupId::Passes,
        GroupId::Tabs,
        GroupId::Leads,
        GroupId::Taper,
        GroupId::Accuracy,
    ];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a.section(), b.section(), "{a:?} and {b:?}");
        }
    }
    for page in PAGES {
        let secs: Vec<usize> = page.groups.iter().map(|g| g.id.section()).collect();
        for (i, s) in secs.iter().enumerate() {
            assert!(!secs[i + 1..].contains(s), "{:?}: section {s} twice", page.kind);
        }
        for g in page.groups {
            assert_eq!(page.group(g.id.section()).map(|x| x.id), Some(g.id), "{:?}: {:?}", page.kind, g.id);
        }
    }
}

/// Each control of the wire page names a field that the file writes (a
/// dotted path walks into it), and each field the file writes has a control.
#[test]
fn a_wire_control_names_a_dto_field() {
    let page = page_of(OpType::WireContour).expect("the page");
    let fields = fields_of(&full_wire());
    for group in page.groups {
        for c in group.controls {
            let Field::Param(path) = c.field else { continue };
            let mut parts = path.split('.');
            let head = parts.next().unwrap_or_default();
            let mut at = fields.get(head);
            for part in parts {
                at = at.and_then(|v| v.get(part));
            }
            assert!(at.is_some(), "{:?} / {}: {path} is no field of the file", group.id, c.label);
        }
    }
    for name in fields.keys() {
        assert!(page.control(ChangedField::Param(name)).is_some(), "{name} has no control");
    }
    for name in ["picks.start", "picks.exit"] {
        assert!(page.control(ChangedField::Param(name)).is_some(), "{name} has no control");
    }
    for own in [Field::Tool, Field::Source] {
        assert!(page.control(ChangedField::Own(own)).is_some(), "{own:?}");
    }
    // A part of a field finds its own row.
    let at = |p: &str| page.control(ChangedField::Param(p)).map(|(g, c)| (g.id, c.label));
    assert_eq!(at("picks.exit"), Some((GroupId::Leads, "Exit")));
    assert_eq!(at("picks.start"), Some((GroupId::Geometry, "Start")));
    assert_eq!(at("four_axis"), Some((GroupId::Taper, "4-axis (upper and lower profiles)")));
}
