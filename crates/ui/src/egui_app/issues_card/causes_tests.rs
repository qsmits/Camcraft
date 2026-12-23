//! The causes of an Issues row (flow design 2.7): every finding has shop
//! words, the findings group by cause with a count, and the row leads with
//! the first cause that stops the post.
//! Gate map: covers ui::egui_app::issues_card (causes, rows).
//! Provenance: our own tests; no HSMWorks material involved.

use super::*;
use crate::egui_app::issues_card::check_class::every_kind;

fn shank(at: usize) -> Warning {
    Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }
}

/// A 6 mm mill with 15 mm flutes and 20 mm of shank under its holder.
fn em() -> Named {
    Named { tool: "EM-0600-4FL".into(), holder_from: Some(35.0), flutes: 15.0, wide: false, stepdown: Some(5.0) }
}

/// No sentence names a move number, a full stop or an operation: the count,
/// the title and "Show move" carry them.
#[test]
fn every_finding_has_a_short_sentence_in_shop_words() {
    for w in every_kind() {
        let groups = group(std::slice::from_ref(&w), &em(), Unit::Millimeters);
        let [g] = groups.as_slice() else { panic!("{w:?}: {groups:?}") };
        assert!(!g.sentence.is_empty() && g.sentence.len() <= 90, "{w:?}: {}", g.sentence);
        assert!(!g.sentence.ends_with('.') && !g.remedy.ends_with('.'), "{w:?}: {}", g.sentence);
        assert!(!g.sentence.contains("at move") && !g.sentence.contains("NOT JUDGED"), "{w:?}: {}", g.sentence);
        assert_eq!(g.stops, w.blocks_post(), "{w:?}: only the finding says that it stops the post");
        let counted = g.on_moves().is_none_or(|t| t == "on 1 move") && g.on_moves().is_none() == WHOLE_PATH.contains(&g.kind);
        assert!(g.count == 1 && counted, "{w:?}: {:?}", g.on_moves());
    }
}

#[test]
fn findings_group_by_cause_and_what_stops_the_post_leads() {
    let flute = Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm: 22.0 };
    let list = [Warning::Scallop { at: 0, mm: 0.02, gate_mm: 0.01 }, flute, shank(4), Warning::RapidInStock { at: 9 }, shank(5)];
    let groups = group(&list, &em(), Unit::Millimeters);
    let told: Vec<_> = groups.iter().map(|g| (g.kind, g.count, g.first, g.stops)).collect();
    assert_eq!(told, [("shank stock", 2, 4, true), ("rapid stock", 1, 9, true), ("scallop", 1, 0, false), ("flute short", 1, 1, false)]);
    // The contact is the cause; the flutes are a fact beside it (D33).
    let (first, sentence) = lead(&groups).expect("a lead");
    assert_eq!((first.kind, first.on_moves().as_deref()), ("shank stock", Some("on 2 moves")));
    assert_eq!(sentence, "the shank of EM-0600-4FL goes into uncut stock (flutes 15 mm, the cut is 22 mm deep)");
    assert_eq!(first.remedy, "give the tool a neck, use longer flutes, clear the stock wider first, or cut less deep");
    assert_eq!(groups.last().map(|g| (g.kind, g.remedy.as_ref(), g.field)), Some((FLUTES, "", None)), "a note asks for nothing");
    // Not of a rapid through the stock.
    let groups = group(&flute_and_rapid(), &em(), Unit::Millimeters);
    assert_eq!(lead(&groups).map(|(_, s)| s.into_owned()).as_deref(), Some("a rapid move goes through the stock"));
    assert!(lead(&[]).is_none());
}

fn flute_and_rapid() -> [Warning; 2] {
    [Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm: 22.0 }, Warning::RapidInStock { at: 9 }]
}

#[test]
fn a_length_is_short_and_in_the_unit_of_the_document() {
    assert_eq!(length(15.0, Unit::Millimeters), "15 mm");
    assert_eq!(length(0.25, Unit::Millimeters), "0.25 mm");
    assert_eq!(length(100.0, Unit::Millimeters), "100 mm");
    assert!(length(25.4, Unit::Inches).starts_with("1 "), "{}", length(25.4, Unit::Inches));
}

/// A length that is not zero never reads "0".
#[test]
fn a_length_under_the_print_step_is_not_zero() {
    assert_eq!(length(0.004, Unit::Millimeters), "0.004 mm");
    assert_eq!(length(0.0001, Unit::Millimeters), "under 0.001 mm");
    assert_eq!(length(0.0, Unit::Millimeters), "0 mm");
    let tiny = length(0.00001, Unit::Inches);
    assert!(tiny.starts_with("under 0.") && tiny.ends_with("1 in"), "{tiny}");
}

fn envelope(at: usize, gouge_mm: f64, rest_mm: f64) -> Warning {
    Warning::Envelope { at, gouge_mm, rest_mm, over: None }
}

/// A group tells its worst finding, not its first: the row that said "0 mm
/// too deep" hid a gouge of 2.5 mm.
#[test]
fn a_group_tells_its_worst_finding() {
    let list = [envelope(3, 0.004, 0.02), envelope(7, 2.5, 0.0)];
    let groups = group(&list, &em(), Unit::Millimeters);
    let [g] = groups.as_slice() else { panic!("{groups:?}") };
    assert_eq!(g.sentence, "the finish misses the model: up to 2.5 mm too deep, up to 0.02 mm left");
    assert_eq!((g.count, g.first), (2, 7), "Show move goes to the worst one");
    // The order does not matter, and equal numbers need no "up to".
    let turned: Vec<_> = list.into_iter().rev().collect();
    assert_eq!(group(&turned, &em(), Unit::Millimeters)[0].sentence, g.sentence);
    let same = [envelope(1, 0.1, 0.0), envelope(2, 0.1, 0.0)];
    assert_eq!(group(&same, &em(), Unit::Millimeters)[0].sentence, "the finish misses the model: 0.1 mm too deep");
    let ridges = [Warning::Scallop { at: 0, mm: 0.02, gate_mm: 0.01 }, Warning::Scallop { at: 1, mm: 0.3, gate_mm: 0.01 }];
    assert_eq!(group(&ridges, &em(), Unit::Millimeters)[0].sentence, "the finish leaves ridges of up to 0.3 mm");
}

/// Two sizes of hole need two drills: two causes, each with its count.
#[test]
fn two_hole_sizes_are_two_causes() {
    let hole = |at, hole_mm, drill_mm| Warning::DrillUndersize { at, hole_mm, drill_mm };
    let groups = group(&[hole(1, 6.0, 5.8), hole(2, 20.0, 5.0), hole(3, 6.0, 5.8)], &em(), Unit::Millimeters);
    let lines: Vec<String> = groups.iter().map(Group::line).collect();
    assert_eq!(lines, ["a 6 mm hole is drilled with a 5.8 mm drill, on 2 moves", "a 20 mm hole is drilled with a 5 mm drill, on 1 move"]);
}

/// Owner, 21 Dec (D33): a cut deeper than the flutes is normal. Alone it leads
/// no row; beside another review finding it is the last line.
#[test]
fn a_flute_note_never_leads() {
    let flute = Warning::FluteShort { at: 1, flute_mm: 20.0, depth_mm: 34.0 };
    assert!(!flute.blocks_post());
    assert!(lead(&group(&[flute], &em(), Unit::Millimeters)).is_none(), "no row");
    let groups = group(&[flute, Warning::Scallop { at: 0, mm: 0.02, gate_mm: 0.01 }], &em(), Unit::Millimeters);
    assert_eq!(lead(&groups).map(|(g, _)| g.kind), Some("scallop"));
}

/// The law does not say if the shank or the holder met the material. The
/// sentence names the shank alone only where the holder cannot be in the cut.
#[test]
fn the_holder_is_named_where_it_can_be_the_contact() {
    let flute = |depth_mm| Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm };
    let told = |list: &[Warning], tool: &Named| lead(&group(list, tool, Unit::Millimeters)).map(|(_, s)| s.into_owned()).expect("a lead");
    assert!(told(&[shank(4), flute(34.0)], &em()).starts_with("the shank of EM"));
    assert!(told(&[shank(4), flute(36.0)], &em()).starts_with("the shank or the holder of EM"));
    assert!(told(&[shank(4)], &em()).starts_with("the shank or the holder of EM"), "an unknown depth");
    let bare = Named { holder_from: None, ..em() };
    assert!(told(&[shank(4), flute(90.0)], &bare).starts_with("the shank of EM"), "no holder body");
}

/// The way out follows the cause: a step deeper than the flutes first, then a
/// shank wider than the cutter, then a holder in the cut.
#[test]
fn the_ways_out_follow_the_cause() {
    let out = |tool: &Named, depth_mm| {
        let groups = group(&[shank(4), Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm }], tool, Unit::Millimeters);
        (groups[0].remedy.to_string(), groups[0].field)
    };
    let step = Named { stepdown: Some(34.0), ..em() };
    let wide = Named { wide: true, ..em() };
    assert_eq!(out(&step, 34.0), ("take steps of at most 15 mm, or use longer flutes".into(), Some(GenError::STEPDOWN_FIELD)));
    assert_eq!(out(&wide, 34.0), ("use a tool with at least 34 mm of flutes, or clear the stock wider first".into(), Some(TOOL_FIELD)));
    let both = Named { wide: true, ..step.clone() };
    assert!(out(&both, 34.0).0.starts_with("take steps of at most 15 mm") && out(&both, 34.0).0.contains("then give the tool a neck"));
    assert_eq!(out(&em(), 36.0).0, "use a longer tool, or cut less deep");
    // The shank meets the finished part: clearing the stock would not help.
    let part = group(&[Warning::ShankHit { at: 4, part: true, point: None, short_mm: 0.0 }], &wide, Unit::Millimeters);
    assert_eq!(part[0].remedy, "give the tool a neck, or use longer flutes");
    // A large stepdown in a shallow cut is one pass inside the flutes.
    assert_ne!(group(&[shank(4)], &step, Unit::Millimeters)[0].field, Some(GenError::STEPDOWN_FIELD));
}
