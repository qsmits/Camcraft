//! Gate map: covers ui::egui_app::holes_page::axial and ui::egui_app::layout::visible_rows.
//! Provenance: CamCraft's keyboard removal and card layout rules.

use crate::egui_app::{layout, test_harness::Harness};
use camcraft_app::{drilling::Hole, geo2d::Point2, units::Unit};
use egui::{Key, Modifiers, ScrollArea, vec2};
use egui_kittest::kittest::Queryable;

const N: usize = 14;

#[derive(Default)]
struct List {
    removed: Option<usize>,
    offset: Option<f32>,
    height: f32,
}

fn holes(width: f32, height: f32, long: bool) -> Harness<'static, List> {
    let places: Vec<_> = (0..N).map(|i| Hole {
        xy: Point2::new(i as f64, 1.0),
        radius: 3.0,
        entry_z: if long { 1234567.875 } else { 6.0 },
        floor_z: if long { -1234567.125 } else { 0.0 },
        through: !long,
        stepped: false,
    }).collect();
    let mut h = Harness::builder().with_size(vec2(width + 60.0, height)).build_ui_state(move |ui, list: &mut List| {
        let mut area = ScrollArea::vertical().animated(false);
        if let Some(y) = list.offset {
            area = area.vertical_scroll_offset(y);
        }
        let out = area.show(ui, |ui| {
            ui.set_max_width(width);
            layout::grammar::form(ui, |ui| {
                let _ = layout::button(ui, "Detect holes");
                if let Some(i) = super::rows(ui, Unit::Millimeters, &places, &[], false) {
                    list.removed = Some(i);
                }
                let _ = layout::button(ui, "After holes");
            });
        });
        list.height = out.content_size.y;
    }, List::default());
    h.run_steps(3);
    h
}

#[test]
fn visible_rows_tab_walks_all_holes_both_ways_and_removes_the_last() {
    let mut h = holes(440.0, 204.0, false);
    h.get_by_label("Detect holes").focus();
    h.run_steps(2);
    for backwards in [false, true] {
        for step in 1..=N {
            let i = if backwards { N + 1 - step } else { step };
            h.key_press_modifiers(if backwards { Modifiers::SHIFT } else { Modifiers::NONE }, Key::Tab);
            h.run_steps(3);
            assert!(h.query_by_label(&format!("Remove {i}")).is_some_and(|node| node.is_focused()),
                "Remove {i} must have focus, backwards={backwards}");
            if !backwards && i == N {
                h.key_press(Key::Enter);
                h.run_steps(3);
                assert_eq!(h.state().removed, Some(N - 1));
                h.key_press(Key::Tab);
                h.run_steps(3);
                assert!(h.get_by_label("After holes").is_focused());
            }
        }
    }
}

#[test]
fn visible_rows_one_line_with_long_depths_keeps_the_full_scroll_extent() {
    let expected = holes(250.0, 8000.0, true).state().height;
    let mut h = holes(250.0, 204.0, true);
    for fraction in [0.0, 0.5, 1.0] {
        h.state_mut().offset = Some((expected - 190.0) * fraction);
        h.run_steps(4);
        assert!((h.state().height - expected).abs() < 1.0,
            "at {fraction}, expected the full list height {expected}, got {}", h.state().height);
    }
    assert!(h.query_by_label("Remove 14").is_some());
}

#[test]
fn tab_removes_the_right_cross_hole_after_the_axial_holes() {
    use camcraft_app::drilling::CrossHole;
    use camcraft_app::geometry::Point3;
    use camcraft_app::operation::{OpParams, OpType, seed_params};
    use crate::state::State;

    // A mixed draft cannot generate. The user can fix it one row at a time.
    let mut st = State::new();
    st.op_ui.params = seed_params(OpType::Drill.ordinal());
    let OpParams::Drill { holes, cross, .. } = &mut st.op_ui.params else { panic!("Drill") };
    let axial = Hole { xy: Point2::new(1.0, 2.0), radius: 3.0, entry_z: 6.0, floor_z: 0.0, through: true, stepped: false };
    *holes = vec![axial];
    *cross = [2.0, 9.0].map(|y| CrossHole {
        origin: Point3::new(5.0, y, 0.0),
        dir: Point3::new(1.0, 0.0, 0.0),
        radius: 3.0,
        entry_d: 0.0,
        floor_d: -5.0,
        through: false,
    }).into();
    let mut h = Harness::builder().with_size(vec2(640.0, 204.0)).build_ui_state(|ui, st: &mut State| {
        let OpParams::Drill { holes, cross, .. } = &st.op_ui.params else { panic!("Drill") };
        if let Some(i) = super::rows(ui, Unit::Millimeters, holes, cross, false) {
            crate::hole_pick::remove_at(st, "draft", i);
        }
    }, st);
    h.run_steps(3);
    h.get_by_label("Remove 1").focus();
    h.run_steps(2);
    h.key_press(Key::Tab);
    h.run_steps(3);
    assert!(h.get_by_label("Remove 2").is_focused());
    h.key_press(Key::Enter);
    h.run_steps(3);
    let OpParams::Drill { holes, cross, .. } = &h.state().op_ui.params else { panic!("Drill") };
    assert_eq!(holes.as_slice(), &[axial]);
    assert_eq!(cross.len(), 1);
    assert_eq!(cross[0].origin.y, 9.0);
}
