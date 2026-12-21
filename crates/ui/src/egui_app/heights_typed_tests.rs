//! A "Fixed value" height is typed as the program Z of the line under it
//! (flow slice 2b): the field converts, the document keeps its model Z.
//! Provenance: our own tests over RS-274 work-offset semantics; no vendor
//! material.
//! Gate map: covers ui::egui_app::heights_row, ui::egui_app::heights_page.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::operation::{Height, HeightReference as R, OpParams, Tilt};

use crate::egui_app::heights_row::{field_shift, named_z, shifted_field};
use crate::egui_app::test_harness::Harness;
use crate::egui_app::tests::untouched_fields::{Leave, click_in_and_out, type_digits};
use crate::state::{CommandKind, State};

use super::{heights_tab, opened, pocket};

fn run(state: &mut State, command: CommandKind) {
    state.pending.push_back(command);
    state.drain_actions();
}

fn zero_at(state: &mut State, z: f64) {
    run(state, CommandKind::SetWcs { pos: [0.0, 0.0, z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
}

/// The pocket's heights 25 / 9 / -10 (model Z) with the work zero at `zero`.
fn page(zero: f64) -> State {
    let mut state = opened(pocket(Height::fixed(25.0), Height::fixed(9.0), Height::fixed(-10.0)));
    zero_at(&mut state, zero);
    state
}

fn numbers(h: &Harness<'static, State>) -> Vec<f64> {
    h.query_all_by_role_and_label(Role::SpinButton, "Value").filter_map(|n| n.accesskit_node().numeric_value()).collect()
}

fn stored(state: &State) -> [Height; 3] {
    match &state.op_ui.params {
        OpParams::Pocket { clearance_z, top_z, bottom_z, .. } => [*clearance_z, *top_z, *bottom_z],
        other => panic!("pocket expected, got {other:?}"),
    }
}

/// A number that is not finite never gets to the document, whatever the
/// field gives; a shifted sum that overflows is one too.
#[test]
fn a_number_that_is_not_finite_is_not_stored() {
    for shift in [0.0, 32.0] {
        for typed in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut stored = -10.0;
            shifted_field(&mut stored, shift, |v| *v = typed);
            assert_eq!(stored, -10.0, "shift {shift}, typed {typed}");
        }
    }
    let mut stored = -10.0;
    shifted_field(&mut stored, f64::MAX, |v| *v = f64::MAX);
    assert_eq!(stored, -10.0);
}

/// The field has the number of the line under it, and the document keeps the
/// model Z.
#[test]
fn a_fixed_height_shows_the_program_z_of_the_line_under_it() {
    let mut h = heights_tab(page(32.0));
    h.run();
    assert_eq!(numbers(&h), [-7.0, -23.0, -42.0]);
    assert!(h.query_by_label("(= Z -42.000 in G54)").is_some(), "the line under the field says the same");
    assert_eq!(stored(h.state()).map(|z| z.offset), [25.0, 9.0, -10.0], "a draw converts nothing");
}

/// A typed number is a program Z; the operation gets the model Z that the
/// generator and the post read. Undo gives the first height back.
#[test]
fn a_typed_program_z_is_stored_as_the_model_z_and_undone() {
    let mut h = heights_tab(page(32.0));
    h.run();
    type_digits(&mut h, "Value", 2, "-40.5");
    assert_eq!(stored(h.state())[2], Height::fixed(-8.5));
    let bottom = |state: &State| {
        let e = camcraft_app::model::find_by_name(&state.world, "P1").expect("operation");
        match camcraft_app::model::operation_of(&state.world, &e).expect("parameters").params {
            OpParams::Pocket { bottom_z, .. } => bottom_z,
            other => panic!("pocket expected, got {other:?}"),
        }
    };
    let state = h.state_mut();
    let params = state.op_ui.params.clone();
    run(state, CommandKind::EditOperationParams { name: "P1".into(), params });
    assert_eq!(bottom(state), Height::fixed(-8.5));
    let post_z = camcraft_app::operation::resolve_height(&state.world, None, None, bottom(state)).expect("a plane");
    assert_eq!(named_z(&state.world, None, post_z), "Z -40.500 in G54", "the plane is at the typed program Z");
    state.history.undo(&state.world);
    assert_eq!(bottom(state), Height::fixed(-10.0));
}

/// Typing the shown number, or a click in and out, keeps every bit of the
/// stored height, also where the subtraction is not exact in binary.
#[test]
fn the_shown_number_typed_again_changes_no_bit() {
    for zero in [32.0, 32.1, -17.3, 0.1 + 0.2, 1.0 / 3.0] {
        let mut h = heights_tab(page(zero));
        h.run();
        let before = stored(h.state()).map(|z| z.offset.to_bits());
        for leave in [Leave::Tab, Leave::Enter, Leave::Escape] {
            click_in_and_out(&mut h, "Value", 2, leave, "");
        }
        let shown = numbers(&h)[2];
        type_digits(&mut h, "Value", 2, &shown.to_string());
        assert_eq!(stored(h.state()).map(|z| z.offset.to_bits()), before, "work zero {zero}");
    }
}

/// A number typed, shown and typed again does not drift.
#[test]
fn a_round_trip_through_the_field_does_not_drift() {
    for shift in [32.1, -17.3, 0.1 + 0.2, 1234.567] {
        let mut stored = 0.0;
        shifted_field(&mut stored, shift, |v| *v = -42.1);
        let first: f64 = stored;
        for _ in 0..100 {
            let text = shifted_field(&mut stored, shift, |v| v.to_string());
            assert_eq!(text, "-42.1", "shift {shift}");
            shifted_field(&mut stored, shift, |v| *v = 7.25);
            shifted_field(&mut stored, shift, |v| *v = -42.1);
        }
        assert_eq!(stored.to_bits(), first.to_bits(), "shift {shift}");
    }
}

/// The part turned over in a second setup with its own work zero: the field
/// reads that setup's zero, and the first setup's operation is not touched.
#[test]
fn a_part_turned_over_reads_its_own_work_zero() {
    let mut state = page(32.0);
    let w = &state.world;
    for _ in 0..2 {
        let c = camcraft_app::commands::CreateSetup::new(w, None, None).expect("a setup");
        state.history.execute(w, c);
    }
    let names: Vec<String> = camcraft_app::setup::setups(&state.world).into_iter().map(|s| s.0).collect();
    let back = names.last().expect("a second setup").clone();
    run(&mut state, CommandKind::ActivateSetup(Some(back.clone())));
    run(&mut state, CommandKind::AlignPart { setup: back.clone(), angles: [180.0, 0.0, 0.0], pivot: Default::default() });
    zero_at(&mut state, 5.0);
    let shift = field_shift(&state.world, Some(&back), None, &Height::fixed(1.0));
    assert_eq!(shift, 5.0, "the zero of the turned setup");
    let mut z = 1.0;
    shifted_field(&mut z, shift, |v| *v = -3.0);
    assert_eq!(named_z(&state.world, Some(&back), z).split(" in ").next(), Some("Z -3.000"));
}

/// Where the line under the field claims no program Z the field does not
/// either: a turned work zero, a flipped Z axis, no work zero.
#[test]
fn without_a_claimed_program_z_the_field_keeps_the_stored_number() {
    let turned = {
        let mut state = page(32.0);
        run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, 32.0], roll_deg: 0.0, pitch_deg: 20.0, yaw_deg: 0.0 });
        state
    };
    let flipped = {
        let mut state = page(32.0);
        run(&mut state, CommandKind::SetWcsFlip { flip: [false, false, true] });
        state
    };
    let none = opened(pocket(Height::fixed(25.0), Height::fixed(9.0), Height::fixed(-10.0)));
    for (case, state) in [("turned", turned), ("flipped", flipped), ("no work zero", none)] {
        let mut h = heights_tab(state);
        h.run();
        assert_eq!(numbers(&h), [25.0, 9.0, -10.0], "{case}");
        type_digits(&mut h, "Value", 2, "-11");
        assert_eq!(stored(h.state())[2].offset, -11.0, "{case}");
    }
}

/// A tilted operation: the field has the distance along the tool axis, the
/// frame of its line.
#[test]
fn a_tilted_operation_types_the_distance_along_the_tool_axis() {
    let mut state = page(32.0);
    if let OpParams::Pocket { tilt, .. } = &mut state.op_ui.params {
        *tilt = Some(Tilt { a_deg: -90.0, b_deg: 0.0, origin: [0.0, 0.0, 3.0], basis_version: 1 });
    }
    let mut h = heights_tab(state);
    h.run();
    assert_eq!(numbers(&h), [22.0, 6.0, -13.0]);
    assert!(h.query_by_label("(= -13.000 along tool axis)").is_some());
    type_digits(&mut h, "Value", 1, "4");
    assert_eq!(stored(h.state())[1].offset, 7.0);
}

/// The work zero moves: the plane stays in the part, its program Z changes.
/// An offset from a reference is a distance and never converts.
#[test]
fn a_moved_work_zero_moves_the_number_and_not_the_plane() {
    let mut h = heights_tab(page(32.0));
    h.run();
    zero_at(h.state_mut(), 30.0);
    h.run();
    assert_eq!(numbers(&h), [-5.0, -21.0, -40.0]);
    assert_eq!(stored(h.state()).map(|z| z.offset), [25.0, 9.0, -10.0]);
    assert_eq!(field_shift(&h.state().world, None, None, &Height::of(R::TopOfStock, 2.0)), 0.0);
}

/// In inches the field is still the program Z, on the micron lattice.
#[test]
fn an_inch_document_types_the_program_z_in_inches() {
    let mut state = page(25.4);
    camcraft_app::units::set(&state.world, camcraft_app::units::Unit::Inches);
    state.sync_ops_ui();
    let mut h = heights_tab(state);
    h.run();
    let bottom = |h: &Harness<'static, State>, act: &dyn Fn(&egui_kittest::Node<'_>)| {
        act(&h.query_all_by_role_and_label(Role::SpinButton, "Value").nth(2).expect("the bottom field"));
    };
    bottom(&h, &|n| n.focus());
    h.run();
    bottom(&h, &|n| n.type_text("-1.5"));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!((stored(h.state())[2].offset - (25.4 - 38.1)).abs() < 1e-9, "{:?}", stored(h.state())[2]);
}
