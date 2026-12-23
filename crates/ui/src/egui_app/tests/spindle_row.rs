//! #225: the Feeds tab shows the op tool's spindle speed in an editable
//! row with an rpm / surface speed switch. Provenance: our own page law.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use super::*;

#[test]
fn the_feeds_tab_offers_the_spindle_speed_and_its_unit_switch() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Tool group").click();
    harness.run();
    assert!(harness.query_by_label("Spindle speed").is_some(), "the row stands on the Feeds tab");
    assert!(!harness.state().state.spindle_as_vc);
    // By AccessKit, not by place: the row can sit under the fold (#4484).
    harness.get_by_label("rpm").click_accesskit();
    harness.run();
    assert!(harness.state().state.spindle_as_vc, "the switch shows surface speed");
    assert!(harness.query_by_label("surface").is_some(), "the switch now reads 'surface'");
}

#[test]
fn operation_spindle_speed_is_blank_by_default_edits_and_clears() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Tool group").click();
    harness.run();
    let op_name = harness.state().state.op_ui.name.clone();
    assert!(harness.query_by_label("Operation spindle speed").is_some(), "op override row on Feeds tab");
    let op_before = camcraft_app::model::find_by_name(&harness.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&harness.state().state.world, &e))
        .expect("live op");
    assert_eq!(op_before.spindle_rpm, None, "blank by default");

    // Typing a speed is an edit of the page; Apply commits it without changing Tool::rpm.
    let tool_rpm_before = camcraft_app::model::find_by_name(&harness.state().state.world, &op_before.tool)
        .and_then(|e| camcraft_app::model::tool_of(&harness.state().state.world, &e))
        .expect("tool")
        .rpm;
    let field = harness.get_by_label("Operation spindle speed");
    field.focus();
    field.type_text("4800");
    harness.key_press(egui::Key::Enter);
    harness.run();
    apply(&mut harness);

    let op_after = camcraft_app::model::find_by_name(&harness.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&harness.state().state.world, &e))
        .expect("live op after edit");
    assert_eq!(op_after.spindle_rpm, Some(4800.0));
    let tool_rpm_after = camcraft_app::model::find_by_name(&harness.state().state.world, &op_after.tool)
        .and_then(|e| camcraft_app::model::tool_of(&harness.state().state.world, &e))
        .expect("tool")
        .rpm;
    assert_eq!(tool_rpm_after, tool_rpm_before, "tool speed stays unchanged for other operations");

    // Clear button restores None.
    let row_y = harness.get_by_label("Operation spindle speed").rect().center().y;
    let clear = harness
        .get_all_by_label("Clear")
        .min_by(|a, b| (a.rect().center().y - row_y).abs().total_cmp(&(b.rect().center().y - row_y).abs()))
        .expect("spindle clear button");
    clear.click_accesskit();
    harness.run_steps(3);
    apply(&mut harness);
    let op_cleared = camcraft_app::model::find_by_name(&harness.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&harness.state().state.world, &e))
        .expect("live op after clear");
    assert_eq!(op_cleared.spindle_rpm, None);
}

/// Apply of the operation page (flow slice 19: the speed is an edit of it).
fn apply(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Apply").click();
    h.run_steps(3);
}

#[test]
fn operation_spindle_speed_left_untouched_sends_no_command() {
    for override_rpm in [None, Some(4800.0)] {
        for as_vc in [false, true] {
            let mut h = shell_harness();
            h.run();
            let op_name = h.state().state.op_ui.name.clone();
            if let Some(r) = override_rpm {
                let s = &mut h.state_mut().state;
                let cmd = camcraft_app::commands::EditOperationParams::with_spindle_rpm(
                    &s.world,
                    &op_name,
                    Some(r),
                )
                .expect("seed override");
                s.history.execute(&s.world, cmd);
            }
            h.state_mut().state.spindle_as_vc = as_vc;
            h.get_by_label("Tool group").click();
            h.run_steps(3);

            for key in [Some(egui::Key::Enter), Some(egui::Key::Tab), Some(egui::Key::Escape), None] {
                let before_len = h.state().state.history.done_len();
                let n = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Operation spindle speed");
                n.scroll_to_me();
                h.run_steps(2);
                let n = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Operation spindle speed");
                n.focus();
                h.run();
                if let Some(k) = key {
                    h.key_press(k);
                } else {
                    h.get_by_label("Spindle speed").focus();
                }
                h.run_steps(3);
                assert_eq!(h.state().state.history.done_len(), before_len, "no command queued for {override_rpm:?} vc={as_vc} key={key:?}");
                let cur = camcraft_app::model::find_by_name(&h.state().state.world, &op_name)
                    .and_then(|e| camcraft_app::model::operation_of(&h.state().state.world, &e))
                    .expect("op");
                assert_eq!(cur.spindle_rpm.map(f64::to_bits), override_rpm.map(f64::to_bits));
            }
        }
    }
}

#[test]
fn clamped_operation_spindle_speed_keeps_note_and_skips_noop_undo() {
    let mut h = shell_harness();
    h.run();
    let op_name = h.state().state.op_ui.name.clone();
    let machine = camcraft_app::machine::Machine {
        model: "ClampMill".into(),
        vendor: "Test".into(),
        spindle_min: Some(500.0),
        spindle_max: Some(6000.0),
        ..Default::default()
    };
    {
        let s = &mut h.state_mut().state;
        let cmd = camcraft_app::commands::LoadMachine::new(&s.world, "clamp.mch".into(), Some(machine)).expect("machine");
        s.history.execute(&s.world, cmd);
    }
    h.get_by_label("Tool group").click();
    h.run_steps(3);

    let done_before = h.state().state.history.done_len();
    let field = h.get_by_label("Operation spindle speed");
    field.focus();
    field.type_text("9000");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(
        h.state().state.status.contains("held to the machine's maximum 6000"),
        "the clamp note is said at the edit: {}",
        h.state().state.status
    );
    apply(&mut h);
    assert_eq!(h.state().state.history.done_len(), done_before + 1, "one command for the edit");
    let op = camcraft_app::model::find_by_name(&h.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&h.state().state.world, &e))
        .expect("op");
    assert_eq!(op.spindle_rpm, Some(6000.0));

    // Re-entering another over-max value that clamps to the already-held 6000
    // queues no no-op undo entry and keeps the clamp note.
    let done_after_clamp = h.state().state.history.done_len();
    let field2 = h.get_by_label("Operation spindle speed");
    field2.focus();
    field2.type_text("9500");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().state.history.done_len(), done_after_clamp, "no-op clamp skips history entry");
    assert!(
        h.state().state.status.contains("held to the machine's maximum 6000"),
        "clamp note stays on no-op clamp: {}",
        h.state().state.status
    );
}

/// A typed surface speed stays with another tool; the rpm that the operation
/// stores follows the new diameter, and the page says so. A speed typed again
/// after that is the operation's, also the old number.
#[test]
fn a_typed_surface_speed_survives_a_tool_change() {
    let mut h = shell_harness();
    h.run();
    h.get_by_label("Tool group").click();
    h.run_steps(3);
    let live = |h: &Harness<'static, ShellUi>| {
        let st = &h.state().state;
        model::find_by_name(&st.world, &st.op_ui.name).and_then(|e| model::operation_of(&st.world, &e)).expect("op")
    };
    let first = h.state().state.op_ui.tool.clone();
    let d = {
        let w = &h.state().state.world;
        model::find_by_name(w, &first).and_then(|e| model::tool_of(w, &e)).expect("tool").diameter
    };
    let rpm = (150.0 * 1000.0 / (std::f64::consts::PI * d)).round();
    h.state_mut().state.op_ui.spindle_rpm = Some(rpm);
    let other = "EM-1000-4FL".to_owned();
    {
        let st = &mut h.state_mut().state;
        let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == other).expect("catalog tool").1;
        let add = camcraft_app::commands::AddTool::new(&st.world, other.as_str(), tool).expect("add");
        st.history.execute(&st.world, add);
        st.put_tool_in_draft(&other);
    }
    h.run_steps(3);
    let kept = (rpm * d / 10.0).round();
    assert_eq!(h.state().state.op_ui.spindle_rpm, Some(kept), "Vc 150 on 10 mm");
    let words = format!("Vc 150 kept: {kept:.0} rpm");
    assert!(h.query_by_label_contains(&words).is_some(), "the page says what stayed: {words}, {:?}", h.state().state.kept_words());
    // The document gets the page's numbers, one step, not calculated twice.
    apply(&mut h);
    let op = live(&h);
    assert_eq!((op.tool.as_str(), op.spindle_rpm), (other.as_str(), Some(kept)));
    // Back to the first tool, and the first rpm typed again: it is what lands.
    h.state_mut().state.put_tool_in_draft(&first);
    h.state_mut().state.op_ui.spindle_rpm = Some(kept);
    h.run_steps(2);
    assert!(h.query_by_label_contains("kept:").is_none(), "a typed speed ends the words");
    apply(&mut h);
    assert_eq!(live(&h).spindle_rpm, Some(kept), "the number of the page, not a speed calculated over it");
}

/// Under a typed speed another material gives its feed
/// per tooth, and the page says so; an undo takes the words away.
#[test]
fn the_page_says_what_another_material_did_under_a_typed_speed() {
    use camcraft_app::tool_cutting_rows::CuttingRow;
    use camcraft_app::tools::WorkMaterial;
    let mut h = shell_harness();
    h.run();
    h.get_by_label("Tool group").click();
    h.run_steps(3);
    let name = h.state().state.op_ui.name.clone();
    {
        let st = &mut h.state_mut().state;
        let used = st.op_ui.tool.clone();
        let t = model::find_by_name(&st.world, &used).and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
        let rows = [(WorkMaterial::MildSteel, 1500.0, 120.0), (WorkMaterial::Aluminium6061, 12000.0, 2400.0)];
        let t = camcraft_app::tools::Tool { flutes: Some(4), cutting: rows.iter().map(|(m, s, f)| CuttingRow::plain(Some(*m), *s, *f)).collect(), ..t };
        st.pending.push_back(CommandKind::ChangeTool { name: used, tool: t });
        st.pending.push_back(CommandKind::SetWorkMaterial(Some(WorkMaterial::MildSteel)));
        st.drain_actions();
    }
    h.run_steps(3);
    h.state_mut().state.op_ui.spindle_rpm = Some(1500.0);
    h.run_steps(2);
    apply(&mut h);
    let material = |h: &mut Harness<'static, ShellUi>, m| {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::SetWorkMaterial(Some(m)));
        st.drain_actions();
        h.run_steps(4);
    };
    material(&mut h, WorkMaterial::Aluminium6061);
    let st = &h.state().state;
    let op = model::find_by_name(&st.world, &name).and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    assert_eq!(op.spindle_rpm, Some(1500.0));
    let words = "S1500 kept: 0.050 mm/tooth of Aluminium 6061, F300";
    assert_eq!(h.state().state.kept_words(), Some(words), "{}", *h.state().state.status);
    // The page's own line, and the status line with the operation's name.
    assert_eq!(h.query_all_by_label(words).count(), 1, "the line under Tool");
    let st = &mut h.state_mut().state;
    st.history.undo(&st.world);
    st.doc_version += 1;
    h.run_steps(4);
    assert_eq!(h.query_all_by_label(words).count(), 0, "undone");
}

#[test]
fn the_feeds_tab_shows_surface_speed_and_chip_load_for_operation() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Tool group").click();
    harness.run();
    assert!(harness.query_by_label("Surface speed (Vc)").is_some(), "Vc row is shown");
    assert!(
        harness.query_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)").is_some(),
        "fz spin button is shown"
    );
    assert!(
        harness.query_by_role_and_label(Role::SpinButton, "Plunge fz").is_some(),
        "plunge fz spin button is shown"
    );
    // When flutes are missing, the fz field is disabled rather than dividing by zero.
    {
        let st = &mut harness.state_mut().state;
        let op = model::find_by_name(&st.world, "Contour1")
            .and_then(|e| model::operation_of(&st.world, &e))
            .expect("op");
        let tool = model::find_by_name(&st.world, &op.tool)
            .and_then(|t| model::tool_of(&st.world, &t))
            .expect("tool");
        let cmd = camcraft_app::commands::ChangeTool::new(
            &st.world,
            &op.tool,
            camcraft_app::tools::Tool { flutes: None, ..tool },
        )
        .expect("change tool");
        st.history.execute(&st.world, cmd);
    }
    harness.run();
    let fz_node = harness.get_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)");
    assert!(fz_node.accesskit_node().is_disabled(), "fz must be disabled when flutes are not stated");
}

#[test]
fn operation_surface_speed_reads_the_operation_spindle_speed() {
    // #5172 with the chip-load rows: an operation that states its own
    // spindle speed shows Vc (and edits fz) at that speed, not the tool's.
    use crate::egui_app::tool_library_dialog::{recipes_derived, recipes_fill};
    let mut h = shell_harness();
    h.run();
    let op_name = h.state().state.op_ui.name.clone();
    let (d, tool_rpm) = {
        let w = &h.state().state.world;
        let op = model::find_by_name(w, &op_name).and_then(|e| model::operation_of(w, &e)).expect("op");
        let t = model::find_by_name(w, &op.tool).and_then(|e| model::tool_of(w, &e)).expect("tool");
        (t.diameter, t.rpm)
    };
    let override_rpm = (tool_rpm * 2.0).max(1000.0);
    {
        let s = &mut h.state_mut().state;
        let cmd = camcraft_app::commands::EditOperationParams::with_spindle_rpm(&s.world, &op_name, Some(override_rpm))
            .expect("seed override");
        s.history.execute(&s.world, cmd);
        s.doc_version += 1;
    }
    h.get_by_label("Tool group").click();
    h.run_steps(3);
    let u = h.state().state.units();
    let at_op = recipes_derived::vc_text(recipes_fill::surface_speed(d, override_rpm).expect("vc at op speed"), u);
    assert!(h.query_by_label(&at_op).is_some(), "Vc row reads the operation speed: {at_op}");
    if let Some(vc_tool) = recipes_fill::surface_speed(d, tool_rpm) {
        let at_tool = recipes_derived::vc_text(vc_tool, u);
        assert!(at_tool == at_op || h.query_by_label(&at_tool).is_none(), "Vc row must not read the tool speed: {at_tool}");
    }
}

/// #7569 SF1: the tool row's held-speed note shows without a history
/// entry when the edit lands on the tool's current speed: re-entering an
/// over-max value that holds to the speed the tool already runs adds no
/// undo entry, and the note stays in the status line.
#[test]
fn clamped_tool_spindle_speed_keeps_note_and_skips_noop_undo() {
    let mut h = shell_harness();
    h.run();
    let op_name = h.state().state.op_ui.name.clone();
    {
        let s = &mut h.state_mut().state;
        // The operation states its own speed: the tool edit serves the
        // other operations, and this one is not in the way.
        let cmd = camcraft_app::commands::EditOperationParams::with_spindle_rpm(&s.world, &op_name, Some(4800.0))
            .expect("seed override");
        s.history.execute(&s.world, cmd);
        let machine = camcraft_app::machine::Machine {
            model: "ClampMill".into(),
            vendor: "Test".into(),
            spindle_min: Some(500.0),
            spindle_max: Some(6000.0),
            ..Default::default()
        };
        let cmd = camcraft_app::commands::LoadMachine::new(&s.world, "clamp.mch".into(), Some(machine)).expect("machine");
        s.history.execute(&s.world, cmd);
    }
    h.get_by_label("Tool group").click();
    h.run_steps(3);

    let done_before = h.state().state.history.done_len();
    let field = h.get_by_label("Spindle speed");
    field.focus();
    field.type_text("9000");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);

    assert_eq!(h.state().state.history.done_len(), done_before + 1, "one ChangeTool command");
    assert!(
        h.state().state.status.contains("held to the machine's maximum 6000"),
        "the hold note must stay in status after the command drains: {}",
        h.state().state.status
    );
    let tool_name = camcraft_app::model::find_by_name(&h.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&h.state().state.world, &e))
        .expect("op")
        .tool;
    let tool_rpm = camcraft_app::model::find_by_name(&h.state().state.world, &tool_name)
        .and_then(|e| camcraft_app::model::tool_of(&h.state().state.world, &e))
        .expect("tool")
        .rpm;
    assert_eq!(tool_rpm, 6000.0, "the tool row stores the held speed");

    // Re-entering another over-max value that lands on the held 6000: the
    // tool does not change, so no undo entry is added and the note stays.
    let done_after_clamp = h.state().state.history.done_len();
    let field2 = h.get_by_label("Spindle speed");
    field2.focus();
    field2.type_text("9500");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().state.history.done_len(), done_after_clamp, "an unchanged tool edit adds no history entry");
    assert!(
        h.state().state.status.contains("held to the machine's maximum 6000"),
        "the note stays on the unchanged edit: {}",
        h.state().state.status
    );
}
