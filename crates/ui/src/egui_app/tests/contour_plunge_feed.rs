//! #4603: baseline behavior of the native Contour Plunge feed control.
//! Provenance: Camcraft's shell harness and unit-lens tests.

use egui::accesskit::Role;

use super::*;

const OP: &str = "Contour1";
const FIELD: &str = "Plunge feed";
const ORIGINAL: f64 = 123.456_789_123;

fn plunge_feed(params: &OpParams) -> f64 {
    match params {
        OpParams::Contour { plunge_feed, .. } => *plunge_feed,
        _ => panic!("expected Contour parameters"),
    }
}

fn live_params(h: &Harness<'static, ShellUi>) -> OpParams {
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, OP).expect("seeded Contour");
    model::operation_of(&st.world, &entity)
        .expect("Contour operation")
        .params
}

fn assert_native_plunge_feed(unit: Unit, entered: &str, expected_mm_per_min: f64) {
    let mut h = shell_harness();
    let mut params = live_params(&h);
    let OpParams::Contour {
        plunge_feed: rate, ..
    } = &mut params
    else {
        panic!("expected Contour parameters");
    };
    *rate = ORIGINAL;
    let pending = &mut h.state_mut().state.pending;
    pending.push_back(CommandKind::EditOperationParams {
        name: OP.into(),
        params,
    });
    pending.push_back(CommandKind::SetUnits(unit));
    h.run();
    assert_eq!(h.state().state.units(), unit);

    h.get_by_label("Feeds").click();
    h.run();
    h.get_by_role_and_label(Role::SpinButton, FIELD)
        .scroll_to_me();
    h.run_steps(3);
    let original_bits = ORIGINAL.to_bits();
    let history_before = h.state().state.history.done_len();
    let spin = h.get_by_role_and_label(Role::SpinButton, FIELD);
    assert!(
        spin.value()
            .is_some_and(|value| value.ends_with(unit.feed_suffix()))
    );
    assert_eq!(plunge_feed(&live_params(&h)).to_bits(), original_bits);
    assert_eq!(
        plunge_feed(&h.state().state.op_ui.params).to_bits(),
        original_bits
    );

    spin.click();
    h.run();
    let spin = h.get_by_role_and_label(Role::SpinButton, FIELD);
    assert!(spin.is_focused());
    spin.type_text("not a number");
    h.run();
    assert_eq!(
        plunge_feed(&h.state().state.op_ui.params).to_bits(),
        original_bits
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_role_and_label(Role::SpinButton, FIELD)
        .type_text(entered);
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(
        plunge_feed(&h.state().state.op_ui.params).to_bits(),
        expected_mm_per_min.to_bits()
    );
    assert_eq!(plunge_feed(&live_params(&h)).to_bits(), original_bits);
    assert_eq!(h.state().state.history.done_len(), history_before);

    h.get_by_label("Apply").scroll_to_me();
    h.run();
    h.get_by_label("Apply").click();
    h.run();
    assert_eq!(
        plunge_feed(&live_params(&h)).to_bits(),
        expected_mm_per_min.to_bits()
    );
    assert_eq!(h.state().state.history.done_len(), history_before + 1);

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(plunge_feed(&live_params(&h)).to_bits(), original_bits);
    assert_eq!(h.state().state.history.done_len(), history_before);
}

#[test]
fn native_contour_plunge_feed_preserves_and_edits_metric_values() {
    assert_native_plunge_feed(Unit::Millimeters, "125.5", 125.5);
}

#[test]
fn native_contour_plunge_feed_preserves_and_edits_imperial_values() {
    assert_native_plunge_feed(Unit::Inches, "5.5", 139.7);
}
