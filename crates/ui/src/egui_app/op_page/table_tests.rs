//! The table of the operation page: the order of the set, one control for
//! each field of the draft, and rows on the page for the controls it names.
//! Gate map: covers ui::egui_app::op_page (table, bodies, summary).
//! Provenance: our own tests; no vendor material.

use camcraft_app::operation::{OpParams, OpType, seed_params};

use super::{ChangedField, Field, GroupId, PAGES, page_of};

/// A kind leaves groups out; it never moves one or adds a second name.
#[test]
fn the_groups_of_each_kind_keep_the_order_of_its_technology() {
    for page in PAGES {
        let mut places = page.groups.iter().map(|g| page.set.iter().position(|id| *id == g.id));
        let first = places.next().flatten();
        assert!(first.is_some(), "{:?} has groups of its set", page.kind);
        assert_eq!(page.in_order().count(), page.groups.len(), "{:?}: each group is in the set", page.kind);
        places.try_fold(first, |last, at| (at.is_some() && at > last).then_some(at)).unwrap_or_else(|| panic!("{:?}: order", page.kind));
    }
}

/// Each name is on one kind once, so `page_of` cannot miss the second one.
#[test]
fn a_kind_has_one_page() {
    for (i, page) in PAGES.iter().enumerate() {
        assert!(PAGES[i + 1..].iter().all(|p| p.kind != page.kind), "{:?}", page.kind);
    }
}

/// The fields of a Contour. No rest pattern: a new field does not compile
/// until the table has a control for it.
fn contour_fields() -> Vec<&'static str> {
    let OpParams::Contour {
        floor_stock: _,
        stock_to_leave: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        side: _,
        lead: _,
        tolerance: _,
        tab_count: _,
        tab_width: _,
        tab_height: _,
        entry: _,
        helix_radius: _,
        blend_turns: _,
        blend_radius: _,
        links: _,
        tilt: _,
        chain_overrides: _,
        finish: _,
        finish_feed: _,
        picks: _,
    } = seed_params(OpType::Contour.ordinal())
    else {
        panic!("the seed of a Contour is a Contour");
    };
    vec![
        "floor_stock", "stock_to_leave", "clearance_z", "retract_z", "top_z", "bottom_z", "stepdown", "feed", "plunge_feed", "climb", "side",
        "lead", "tolerance", "tab_count", "tab_width", "tab_height", "entry", "helix_radius", "blend_turns", "blend_radius", "links", "tilt",
        "chain_overrides", "finish", "finish_feed", "picks",
    ]
}

#[test]
fn each_field_of_the_draft_has_a_control() {
    let page = page_of(OpType::Contour).expect("the Contour page");
    for name in contour_fields() {
        assert!(page.control(ChangedField::Param(name)).is_some(), "{name} has no control in the table");
    }
    // The names that the file and MCP write, also the ones that the domain
    // keeps in one struct.
    let json = camcraft_app::project::params_to_json(&seed_params(OpType::Contour.ordinal()));
    let fields = json.get("contour").and_then(|v| v.as_object()).expect("the tagged object");
    for name in fields.keys() {
        assert!(page.control(ChangedField::Param(name)).is_some(), "{name} has no control in the table");
    }
    for own in [Field::Tool, Field::Coolant, Field::Spindle, Field::Source, Field::Area] {
        assert!(page.control(ChangedField::Own(own)).is_some(), "{own:?}");
    }
}

/// The longest path wins: the compensation is a part of `links`, and its row
/// is in another group.
#[test]
fn a_part_of_a_field_finds_its_own_row() {
    let page = page_of(OpType::Contour).expect("the Contour page");
    let at = |path| page.control(ChangedField::Param(path)).map(|(g, c)| (g.id, c.label));
    assert_eq!(at("links.approach.compensation"), Some((GroupId::Accuracy, "Compensation")));
    assert_eq!(at("links.approach.ramp_feed"), Some((GroupId::Leads, "Linking")));
    assert_eq!(at("bottom_z.offset"), Some((GroupId::Heights, "Bottom")));
    assert_eq!(at("feed"), Some((GroupId::Tool, "Feed")));
    assert_eq!(at("feed_of_nothing"), None, "a longer name is not a part");
}
