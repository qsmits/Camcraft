//! A tabbed die with skims (#538 with #539): the main cut, the tab cut-off, then
//! each skim as a full lap without tabs, and the passes read back from the
//! returns to the threading point. The sizes are SYNTHETIC (#290 D4, D10).

use super::*;

/// The rough pass's and the cut-off's offset (wire radius and gap).
const K: f64 = 0.165;
const HOME: Point2 = Point2 { x: 0.0, y: 0.0 };

fn die(tabs: bool) -> WireParams {
    let at = vec![Point2::new(0.0, 10.0), Point2::new(0.0, -10.0)];
    WireParams {
        wire_diameter: 0.25,
        gap: 0.04,
        condition: "C110".into(),
        side: WireSide::Die,
        start: Some(HOME),
        plane_z: -12.0,
        tabs: tabs.then(|| TabParams { count: Some(2), width: Some(1.0), at, cutoff: Some(("C130".into(), K)) }),
        stock: None,
        clearance: 1.0,
        sharp_corners: true,
        overlap: 0.0,
    }
}

fn rect() -> [Loop; 1] {
    [Loop::new(vec![Point2::new(-20.0, -10.0), Point2::new(20.0, -10.0), Point2::new(20.0, 10.0), Point2::new(-20.0, 10.0)]).unwrap()]
}

fn skims() -> [WirePass; 2] {
    [("S1", 0.02, false), ("S2", 0.01, true)].map(|(id, gap, reverse)| WirePass { condition: id.into(), wire_diameter: 0.25, gap, reverse })
}

#[test]
fn the_skims_are_full_laps_after_the_same_main_cut_and_cut_off() {
    let alone = wire_passes(&rect(), &[], &die(true), &[]).unwrap();
    let path = wire_passes(&rect(), &[], &die(true), &skims()).unwrap();
    let s = plan_split(&path, HOME, 2, 2).expect("a tabbed die with two skims");
    assert_eq!(path.moves[..alone.moves.len()], alone.moves[..], "the main cut and the cut-off are those of the die without skims");
    assert_eq!(Some(s.cutoff.start), cutoff_split(&alone, HOME, 2));
    assert_eq!((s.cutoff.end, s.skims[0].end), (alone.moves.len(), s.skims[1].start));
    assert_eq!(s.skims[1].end, path.moves.len());
    // Each skim is the lap that the untabbed die cuts.
    let open = wire_passes(&rect(), &[], &die(false), &skims()).unwrap();
    let laps = path.moves.len() - s.skims[0].start;
    assert_eq!(path.moves[s.skims[0].start..], open.moves[open.moves.len() - laps..]);
}

#[test]
fn a_path_of_another_count_reads_none() {
    let path = wire_passes(&rect(), &[], &die(true), &skims()).unwrap();
    for (tabs, skims) in [(2, 0), (2, 1), (2, 3), (1, 2), (3, 0), (0, 2), (usize::MAX, 2)] {
        assert_eq!(plan_split(&path, HOME, tabs, skims), None, "{tabs} tabs, {skims} skims");
    }
    assert_eq!(plan_split(&path, Point2::new(1.0, 0.0), 2, 2), None, "another threading point");
}
