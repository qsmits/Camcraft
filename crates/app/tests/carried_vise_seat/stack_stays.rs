//! #8387 point 1: a stack that would do harm when it moves stays where it is, and
//! the command says which fixture stops it. The gap that is left keeps its hold.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

/// Seats `vise`; the plate stays, the gap of `up` is held, and the command says why.
fn left(j: &mut Job, vise: &str, plate: &str, up: f64) -> String {
    let was = pose(&j.0, plate);
    let cmd = SeatFixture::new(&j.0, vise).expect("seats");
    let why = cmd.left().unwrap_or_default().to_owned();
    assert!(!cmd.moved().iter().any(|n| n == plate), "{:?}", cmd.moved());
    j.1.execute(&j.0, cmd);
    assert!(
        near(pose(&j.0, vise).z, 0.0) && near(pose(&j.0, plate).z, was.z),
        "{:?}",
        pose(&j.0, plate)
    );
    let held = gaps(&j.0);
    assert!(
        held.iter()
            .any(|h| h.contains(&format!("{up:.3} mm over fixture '{plate}'"))),
        "the gap is held: {held:?}"
    );
    assert!(
        why.contains(&format!("'{plate}'")) && why.contains(&format!("{up:.3} mm")),
        "{why}"
    );
    why
}

fn refusal(j: &Job, vise: &str) -> String {
    SeatFixture::new(&j.0, vise)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default()
}

#[test]
fn a_clamp_on_the_part_keeps_the_plate_down() {
    let (mut j, vise, plate) = on_a_plate(false, -2.0);
    let (p, top) = (Point3::new, -2.0 - base());
    mesh(
        &mut j,
        "Clamp",
        &[
            (p(90.0, -8.0, top), p(110.0, 8.0, 27.0)),
            (p(27.0, -8.0, 27.0), p(110.0, 8.0, 40.0)),
        ],
    );
    let why = left(&mut j, &vise, &plate, 2.0);
    assert!(why.contains("'Clamp'"), "{why}");
}

#[test]
fn a_plate_that_would_come_into_another_fixture_stays() {
    let (mut j, vise, plate) = on_a_plate(false, -2.0);
    let (p, top) = (Point3::new, -2.0 - base());
    mesh(
        &mut j,
        "Rail",
        &[(p(100.0, -100.0, top + 1.0), p(140.0, 100.0, top + 11.0))],
    );
    let why = left(&mut j, &vise, &plate, 2.0);
    assert!(why.contains("'Rail'"), "{why}");
}

#[test]
fn a_lift_of_more_than_was_cut_off_under_the_part_leaves_the_plate() {
    let (mut j, vise, plate) = on_a_plate(false, -12.0);
    let why = left(&mut j, &vise, &plate, 12.0);
    assert!(why.contains("more than was cut off"), "{why}");
    // At the limit of 10 mm it goes along.
    let (mut j, vise, plate) = on_a_plate(false, -10.0);
    assert_eq!(seat_it(&mut j, &vise), names(&[&vise, &plate]));
    assert!(gaps(&j.0).is_empty());
}

#[test]
fn a_plate_that_carries_a_fixture_of_another_setup_stays() {
    let (mut j, vise, plate) = on_a_plate(false, -2.0);
    let a = Accessory::Block {
        length: 20.0,
        width: 20.0,
        height: 25.0,
    };
    let cmd = InsertAccessory::new(
        &j.0,
        &a,
        Some("Setup1"),
        AccessoryPlacement::At(at(300.0, 0.0, 0.0)),
    )
    .expect("block");
    let block = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let on =
        PlaceOnPlate::new(&j.0, &block, &plate, MountAt::Hole("B2".into()), 0.0).expect("mounted");
    j.1.execute(&j.0, on);
    let was = pose(&j.0, &block);
    let why = left(&mut j, &vise, &plate, 2.0);
    assert!(
        why.contains(&format!("'{block}'")) && why.contains("another setup"),
        "{why}"
    );
    assert!(near(pose(&j.0, &block).z, was.z));
}

#[test]
fn a_stack_does_not_go_down_where_nothing_states_the_table() {
    let (j, vise, plate) = on_a_plate(false, 3.0);
    let why = refusal(&j, &vise);
    assert!(
        why.contains("in the space of")
            && why.contains(&format!("'{plate}'"))
            && why.contains("no table"),
        "{why}"
    );
    assert!(near(pose(&j.0, &vise).z, 3.0), "nothing moved");
}

#[test]
fn a_stack_does_not_go_down_into_the_table() {
    let (j, vise, plate) = on_a_plate(false, 3.0);
    let thick = plate::preset(SMALL).expect("preset").params().thickness;
    table_at(&j.0, 3.0 - base() - thick - 1.0);
    let why = refusal(&j, &vise);
    assert!(
        why.contains("in the space of")
            && why.contains(&format!("'{plate}'"))
            && why.contains("below the table"),
        "{why}"
    );
}

#[test]
fn two_narrow_vises_with_the_part_leave_no_gap_when_both_are_seated() {
    let (world, h) = job(false, Some(AlignPreset::FlipX));
    let mut j = (world, h);
    let mut p = low_vise(12.0).with_opening(53.72);
    (p.jaw_width, p.width) = (24.0, 28.0);
    let mut both = Vec::new();
    for x in [-17.0, 17.0] {
        let cmd = InsertVise::new(
            &j.0,
            &p,
            Some("Setup2"),
            VisePlacement::At(at(x, 26.86, -2.0)),
        )
        .expect("vise");
        both.push(cmd.name().to_owned());
        j.1.execute(&j.0, cmd);
    }
    op(&j.0, &mut j.1, "Outline", part(), contour(27.0, 20.0));
    let plate = plate_in(&mut j, SMALL, -2.0 - base());
    for v in &both {
        if let Ok(cmd) = SeatFixture::new(&j.0, v) {
            j.1.execute(&j.0, cmd);
        }
    }
    assert!(
        both.iter().all(|v| near(pose(&j.0, v).z, 0.0)) && near(pose(&j.0, &plate).z, -base()),
        "{:?}",
        pose(&j.0, &plate)
    );
    assert!(gaps(&j.0).is_empty(), "{:?}", gaps(&j.0));
}
