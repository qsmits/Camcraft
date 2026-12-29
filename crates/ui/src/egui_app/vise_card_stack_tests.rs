//! #8387: the status line after a vise on a plate went to the stock.
//! Provenance: our own words over plain vise practice.

use camcraft_app::commands::{InsertPlate, PlatePlacement, TagFixture};
use camcraft_app::fixture_stack;

use super::*;

fn on_a_plate() -> (State, String, String) {
    let mut st = job(true, (100.0, 60.0));
    let p = listed("125 mm").with_opening(60.0);
    let v = place(
        &mut st,
        &p,
        Some("Setup1"),
        VisePlacement::At(at(0.0, 30.0, -2.0)),
    );
    let params = camcraft_app::plate::preset("12 x 12 in")
        .expect("preset")
        .params();
    let to = PlatePlacement::At(at(-150.0, -150.0, -2.0 - p.base_height));
    let cmd = InsertPlate::new(&st.world, &params, Some("Setup1"), to).expect("a plate");
    let plate = cmd.name().to_owned();
    st.history.execute(&st.world, cmd);
    st.doc_version += 1;
    (st, v, plate)
}

fn z(st: &State, name: &str) -> f64 {
    model::transform_of(
        &st.world,
        &model::find_by_name(&st.world, name).expect("there"),
    )
    .expect("placed")
    .pos
    .z
}

#[test]
fn the_status_names_the_plate_that_went_along() {
    let (mut st, v, plate) = on_a_plate();
    let was = z(&st, &plate);
    st.seat_fixture(&v);
    assert!(
        st.status.contains("moved: ") && st.status.contains(&plate) && st.status.contains(&v),
        "{}",
        *st.status
    );
    assert!(
        (z(&st, &plate) - was - 2.0).abs() < 1e-6 && !st.status.contains("stays"),
        "{}",
        *st.status
    );
}

#[test]
fn the_status_says_why_the_plate_stays_and_which_gap_is_left() {
    let (mut st, v, plate) = on_a_plate();
    let was = z(&st, &plate);
    let rail = cube(
        Point3::new(100.0, -100.0, was + 1.0),
        Point3::new(140.0, 100.0, was + 9.0),
    );
    st.history
        .execute(&st.world, ImportModel::from_mesh("Rail", rail));
    st.history.execute(
        &st.world,
        TagFixture::new(&st.world, "Rail", Some("Setup1")).expect("tag"),
    );
    st.doc_version += 1;
    st.seat_fixture(&v);
    let said = format!("'{plate}' stays where it is: ");
    assert!(
        st.status.contains(&said) && st.status.contains("'Rail'"),
        "{}",
        *st.status
    );
    assert!(
        st.status
            .contains(&format!("'{v}' then stands 2.000 mm over '{plate}'")),
        "{}",
        *st.status
    );
    assert!((z(&st, &plate) - was).abs() < 1e-9);
    assert!(
        fixture_stack::stack_problems(&st.world).is_empty(),
        "no operation cuts here yet"
    );
}
