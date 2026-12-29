//! #8387 point 1: what "Seat on the stock" says of a gap that gets larger, and of a
//! stack that goes up from a table that the machine states.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

fn said(j: &Job, vise: &str) -> String {
    SeatFixture::new(&j.0, vise).expect("seats").left().unwrap_or_default().to_owned()
}

#[test]
fn a_gap_that_gets_larger_is_said() {
    let (mut j, vise, plate) = on_a_plate(false, -2.0);
    let was = pose(&j.0, &plate);
    j.1.execute(&j.0, MoveFixture::new(&j.0, &plate, at(was.x, was.y, was.z - 2.0)).expect("move"));
    assert!(gaps(&j.0).iter().any(|g| g.contains("2.000 mm over")), "{:?}", gaps(&j.0));
    let left = said(&j, &vise);
    assert!(left.contains(&format!("'{vise}' then stands 4.000 mm over '{plate}'")), "{left}");
    let _ = seat_it(&mut j, &vise);
    assert!(gaps(&j.0).iter().any(|g| g.contains("4.000 mm over")), "still held: {:?}", gaps(&j.0));
}

#[test]
fn a_stack_that_goes_up_from_the_table_says_so() {
    let thick = plate::preset(SMALL).expect("preset").params().thickness;
    let floor = -2.0 - base() - thick;
    // It stood on the table; it stood over it before; it stands beside it; no table is stated.
    for (table, over) in [(Some((-2000.0, floor)), true), (Some((-2000.0, floor - 50.0)), false), (Some((1000.0, floor)), false), (None, false)] {
        let (mut j, vise, plate) = on_a_plate(false, -2.0);
        if let Some((x, z)) = table {
            table_from(&j.0, x, z);
        }
        let left = said(&j, &vise);
        let want = if over { format!("'{plate}' then stands 2.000 mm over the table") } else { String::new() };
        assert_eq!(left, want, "table {table:?}");
        assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &plate]));
        assert!(gaps(&j.0).is_empty(), "words only: {:?}", gaps(&j.0));
    }
}
