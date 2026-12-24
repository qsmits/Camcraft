//! A saved drill keeps the lengths that its library row had. The row has DIN 338
//! lengths now: the drill is the same shipped drill, and the suggestion for the
//! workpiece gives its numbers. Only the two lengths of a drill are left out of
//! the comparison: another number makes a tool the user's own, as before.

use super::*;

/// `name` as an older library shipped it, in HSS: `flute` and free `shank`, mm.
fn drill(name: &str, flute: f64, shank: f64) -> Tool {
    Tool { tool_material: Some(ToolMaterial::Hss), flute_len: flute, shank_len: shank, ..shipped(name, &[]) }
}

/// What a drilling with `tool` in mild steel posts.
fn in_steel(tool: Tool) -> (f64, f64, f64) {
    let (w, mut h) = doc(&[("T", tool)], STEEL);
    add(&w, &mut h, "Drill", "A", "T");
    cut(&w, "A")
}

fn new_drill() -> Tool {
    Tool { tool_material: Some(ToolMaterial::Hss), ..shipped("DR-0600", &[]) }
}

#[test]
fn an_old_shipped_drill_has_the_suggestion_of_the_new_one() {
    let now = in_steel(new_drill());
    assert!(now.0 < 0.5 * new_drill().rpm, "S{} is not the speed for aluminium", now.0);
    assert_eq!(in_steel(drill("DR-0600", 18.0, 40.0)), now);
    // The row that the lists do not offer any more.
    let whole = shipped("DRJ-0600", &[]);
    assert_eq!(in_steel(drill("DRJ-0600", whole.flute_len, whole.shank_len)), now);
}

/// An edit in an opened old job, not only a new operation.
#[test]
fn an_old_drill_follows_the_material_after_the_job_is_opened() {
    let (w, mut h) = doc(&[("T", drill("DR-0600", 18.0, 40.0))], BRASS);
    add(&w, &mut h, "Drill", "A", "T");
    let text = project::save_text(&w).expect("save");
    let opened = new_world();
    project::open(&opened, &text).expect("open");
    assert_eq!(cut(&opened, "A"), cut(&w, "A"), "opening changes no number");
    assert_eq!(project::save_text(&opened).expect("save"), text, "byte for byte");
    History::default().execute(&opened, SetStockMaterial::new(&opened, STEEL).expect("steel"));
    assert_eq!(cut(&opened, "A"), in_steel(new_drill()));
}

#[test]
fn a_drill_with_a_number_of_the_user_stays_his_own() {
    let old = drill("DR-0600", 18.0, 40.0);
    let typed = in_steel(Tool { rpm: 6000.0, ..old.clone() });
    assert_eq!(typed.0, 6000.0, "his speed");
    let typed = in_steel(Tool { feed: 333.0, ..old.clone() });
    assert_eq!((typed.0, typed.1), (old.rpm, 333.0), "his feed, at the speed of the tool");
    for own in [
        Tool { diameter: 6.1, ..old.clone() },
        Tool { tip_angle: 140.0, ..old.clone() },
        Tool { shank_d: 8.0, ..old.clone() },
        Tool { corner_r: 0.2, ..old.clone() },
    ] {
        assert!(!camcraft_app::cutting_law::shipped(&own, None), "{own:?}");
    }
}

/// The lengths of any other cutter still count: a long end mill is not the short one.
#[test]
fn an_end_mill_with_another_flute_is_the_users_own() {
    let row = shipped("EM-0600-4FL", &[]);
    assert!(camcraft_app::cutting_law::shipped(&row, None));
    for own in [Tool { flute_len: row.flute_len + 5.0, ..row.clone() }, Tool { shank_len: row.shank_len + 5.0, ..row.clone() }] {
        assert!(!camcraft_app::cutting_law::shipped(&own, None));
        let (w, mut h) = doc(&[("T", own)], STEEL);
        add(&w, &mut h, "Face", "A", "T");
        assert_eq!(cut(&w, "A").0, row.rpm, "his tool, his speed");
    }
}
