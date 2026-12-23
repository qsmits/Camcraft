//! #225 and #5172 under the card grammar (owner rule of 22 Dec, the
//! coordinator's order of 22 Dec): the Tool group of every milling kind has
//! ONE Spindle speed row. The operation runs its tool's speed unless it
//! states its own; a typed speed is the operation's own (stored as rpm, as
//! on main) and the field menu's "Back to automatic" gives the tool's back.
//! The row shows rpm or surface speed (#225's switch, now a small "rpm" /
//! "Vc" choice in the row); the other is the dim word in the field. The
//! operation page no longer edits the tool's own speed (the Tool page and
//! the library do). Clamp notes stay in view. Provenance: our own page law.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use super::*;

const SPINDLE: &str = "Spindle speed";

/// Open the Tool group (it may already stand open: flow v1 design 2.4).
fn open_tool(h: &mut Harness<'static, ShellUi>) {
    let st = &h.state().state;
    if !st.op_groups.is_open(st.op_ui.params.kind(), super::super::op_tabs::SEC_FEEDS) {
        h.get_by_label("Tool group").click();
        h.run_steps(3);
    }
}

fn live_op(h: &Harness<'static, ShellUi>, name: &str) -> camcraft_app::schema::Operation {
    let w = &h.state().state.world;
    model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("live op")
}

fn tool_rpm(h: &Harness<'static, ShellUi>, tool: &str) -> f64 {
    let w = &h.state().state.world;
    model::find_by_name(w, tool).and_then(|e| model::tool_of(w, &e)).expect("tool").rpm
}

fn draft_diameter(h: &Harness<'static, ShellUi>) -> f64 {
    let st = &h.state().state;
    model::find_by_name(&st.world, &st.op_ui.tool).and_then(|e| model::tool_of(&st.world, &e)).expect("tool").diameter
}

/// Type `text` into the Spindle speed field and press Enter.
fn type_speed(h: &mut Harness<'static, ShellUi>, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, SPINDLE).scroll_to_me();
    h.run_steps(2);
    let f = h.get_by_role_and_label(Role::SpinButton, SPINDLE);
    f.focus();
    f.type_text(text);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

/// Apply of the operation page (flow slice 19: the speed is an edit of it).
fn apply(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
}

/// Pick `item` from the Spindle speed field's menu (a right-click).
fn field_menu(h: &mut Harness<'static, ShellUi>, item: &str) {
    let p = h.get_by_role_and_label(Role::SpinButton, SPINDLE).rect().center();
    super::button_at(h, egui::PointerButton::Secondary, p, true);
    super::button_at(h, egui::PointerButton::Secondary, p, false);
    h.run_steps(2);
    h.get_by_label(item).click();
    h.run_steps(3);
}

/// #225 (replaced: the rpm / surface switch is in the field's menu, R1).
#[test]
fn the_tool_group_offers_one_spindle_speed_and_its_unit_choice() {
    let mut h = shell_harness();
    h.run();
    open_tool(&mut h);
    assert!(h.query_by_role_and_label(Role::SpinButton, SPINDLE).is_some(), "the row stands in the Tool group");
    assert!(h.query_by_label("Operation spindle speed").is_none(), "one row for one concept (R3)");
    assert!(!h.state().state.spindle_as_vc);
    field_menu(&mut h, super::super::op_page::SHOW_VC);
    assert!(h.state().state.spindle_as_vc, "the menu shows surface speed");
    let v = h.get_by_role_and_label(Role::SpinButton, SPINDLE).value().unwrap_or_default();
    assert!(v.ends_with("m/min"), "the field shows the surface speed: {v}");
}

/// #5172 (replaced: the operation's own speed is the one row's typed value;
/// "Back to automatic" in the field menu takes the place of Clear).
#[test]
fn a_typed_speed_is_the_operations_own_and_back_to_automatic_clears_it() {
    let mut h = shell_harness();
    h.run();
    open_tool(&mut h);
    let name = h.state().state.op_ui.name.clone();
    let before = live_op(&h, &name);
    assert_eq!(before.spindle_rpm, None, "the tool's speed by default");
    let tool_before = tool_rpm(&h, &before.tool);
    type_speed(&mut h, "4800");
    apply(&mut h);
    let after = live_op(&h, &name);
    assert_eq!(after.spindle_rpm, Some(4800.0));
    assert_eq!(tool_rpm(&h, &after.tool), tool_before, "the tool's speed stays for its other operations");
    // The field menu: Back to automatic.
    field_menu(&mut h, super::super::vise_card::BACK);
    apply(&mut h);
    assert_eq!(live_op(&h, &name).spindle_rpm, None, "the tool's speed again");
}

/// #5268 / #5038 (kept): focus and leave without typing writes nothing.
#[test]
fn a_speed_left_untouched_sends_no_command() {
    for own in [None, Some(4800.0)] {
        for as_vc in [false, true] {
            let mut h = shell_harness();
            h.run();
            let name = h.state().state.op_ui.name.clone();
            if let Some(r) = own {
                let s = &mut h.state_mut().state;
                let cmd = camcraft_app::commands::EditOperationParams::with_spindle_rpm(&s.world, &name, Some(r)).expect("seed");
                s.execute_edit(cmd);
                s.sync_ops_ui();
                h.run_steps(3);
            }
            h.state_mut().state.spindle_as_vc = as_vc;
            open_tool(&mut h);
            for key in [Some(egui::Key::Enter), Some(egui::Key::Tab), Some(egui::Key::Escape), None] {
                let before = h.state().state.history.done_len();
                let draft = h.state().state.op_ui.spindle_rpm;
                assert!(h.query_by_role_and_label(Role::SpinButton, SPINDLE).is_some(), "the field is there: {own:?} vc={as_vc} key={key:?}, {}", *h.state().state.status);
                let f = h.get_by_role_and_label(Role::SpinButton, SPINDLE);
                f.focus();
                h.run();
                match key {
                    Some(k) => h.key_press(k),
                    None => h.get_by_label("Tool group").focus(),
                }
                h.run_steps(3);
                assert_eq!(h.state().state.history.done_len(), before, "no command for {own:?} vc={as_vc} key={key:?}");
                assert_eq!(h.state().state.op_ui.spindle_rpm.map(f64::to_bits), draft.map(f64::to_bits), "the draft keeps its bits");
            }
        }
    }
}

/// #6878 (kept): a speed over the machine's maximum is held to it, and the
/// page says so where the speed is typed.
#[test]
fn a_typed_speed_over_the_machine_maximum_is_held_and_said() {
    let mut h = shell_harness();
    h.run();
    let name = h.state().state.op_ui.name.clone();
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
    open_tool(&mut h);
    type_speed(&mut h, "9000");
    assert!(h.state().state.status.contains("held to the machine's maximum 6000"), "said at the edit: {}", h.state().state.status);
    apply(&mut h);
    assert_eq!(live_op(&h, &name).spindle_rpm, Some(6000.0));
}

/// Owner, 23 Dec: a typed surface speed stays with another tool; the rpm that
/// the operation stores follows the new diameter, and the page says so. A
/// speed typed again after that is the operation's, also the old number.
#[test]
fn a_typed_surface_speed_survives_a_tool_change() {
    let mut h = shell_harness();
    h.run();
    open_tool(&mut h);
    h.state_mut().state.spindle_as_vc = true;
    h.run_steps(2);
    let d = draft_diameter(&h);
    type_speed(&mut h, "150");
    let rpm = h.state().state.op_ui.spindle_rpm.expect("a typed surface speed is the operation's own");
    let want = 150.0 * 1000.0 / (std::f64::consts::PI * d);
    assert!((rpm - want).abs() < 1.0, "Vc 150 on Ø{d} is {want:.0} rpm, got {rpm:.0}");
    {
        let st = &mut h.state_mut().state;
        let (n, t) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("catalog tool");
        let add = camcraft_app::commands::AddTool::new(&st.world, n, t).expect("add");
        st.history.execute(&st.world, add);
    }
    let other = "EM-1000-4FL".to_owned();
    h.state_mut().state.put_tool_in_draft(&other);
    h.run_steps(3);
    let kept = (rpm * d / 10.0).round();
    assert_eq!(h.state().state.op_ui.spindle_rpm, Some(kept), "Vc 150 on 10 mm");
    let words = format!("Vc 150 kept: {kept:.0} rpm");
    assert!(h.query_by_label_contains(&words).is_some(), "the page says what stayed: {words}, {:?}", h.state().state.kept_words());
    // The document gets the page's numbers, one step, not calculated twice.
    apply(&mut h);
    let name = h.state().state.op_ui.name.clone();
    let op = live_op(&h, &name);
    assert_eq!((op.tool.as_str(), op.spindle_rpm), (other.as_str(), Some(kept)));
    // Back to the first tool, and the first rpm typed again: it is what lands.
    let first = h.state().state.tool_names().into_iter().find(|n| *n != other).expect("the first tool");
    h.state_mut().state.put_tool_in_draft(&first);
    h.state_mut().state.op_ui.spindle_rpm = Some(kept);
    h.run_steps(2);
    assert!(h.query_by_label_contains("kept:").is_none(), "a typed speed ends the words");
    apply(&mut h);
    assert_eq!(live_op(&h, &name).spindle_rpm, Some(kept), "the number of the page, not a speed calculated over it");
}

/// Coordinator, 23 Dec: under a typed speed another material gives its feed
/// per tooth, and the page says so; an undo takes the words away.
#[test]
fn the_page_says_what_another_material_did_under_a_typed_speed() {
    use camcraft_app::tool_cutting_rows::CuttingRow;
    use camcraft_app::tools::WorkMaterial;
    let mut h = shell_harness();
    h.run();
    open_tool(&mut h);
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
    type_speed(&mut h, "1500");
    apply(&mut h);
    let material = |h: &mut Harness<'static, ShellUi>, m| {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::SetWorkMaterial(Some(m)));
        st.drain_actions();
        h.run_steps(4);
    };
    material(&mut h, WorkMaterial::Aluminium6061);
    assert_eq!(live_op(&h, &name).spindle_rpm, Some(1500.0));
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

/// Coordinator, 23 Dec: a typed speed moves the feed that nobody typed, and
/// the page says so before Apply; a feed that the user typed stays, silently.
#[test]
fn the_page_says_that_the_feed_went_with_a_typed_speed() {
    for typed_feed in [false, true] {
        let mut h = shell_harness();
        h.run();
        open_tool(&mut h);
        let name = h.state().state.op_ui.name.clone();
        {
            let st = &mut h.state_mut().state;
            let used = st.op_ui.tool.clone();
            let t = model::find_by_name(&st.world, &used).and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
            let t = camcraft_app::tools::Tool { flutes: Some(4), rpm: 12000.0, feed: 2400.0, cutting: Vec::new(), ..t };
            st.pending.push_back(CommandKind::ChangeTool { name: used, tool: t });
            st.drain_actions();
            if typed_feed {
                let c = camcraft_app::commands::EditOperationParams::with_params_patch(&st.world, &name, &serde_json::json!({ "feed": 900.0 })).expect("typed");
                st.execute_edit(c);
            }
        }
        h.run_steps(3);
        type_speed(&mut h, "1500");
        let words = "the feed goes with the speed: F300 at S1500, 0.050 mm/tooth";
        let want = if typed_feed { (900.0, 0) } else { (300.0, 1) };
        assert_eq!(camcraft_app::cutting::feed_of(&h.state().state.op_ui.params), Some(want.0));
        assert_eq!(h.query_all_by_label(words).count(), want.1, "typed feed {typed_feed}: {:?}", h.state().state.kept_words());
        apply(&mut h);
        let op = live_op(&h, &name);
        assert_eq!((op.spindle_rpm, camcraft_app::cutting::feed_of(&op.params)), (Some(1500.0), Some(want.0)), "the document has what the page showed");
    }
}

/// #5172 (kept): the surface speed and the feed per tooth read the speed the
/// operation runs at; fz is disabled when the tool states no flutes.
#[test]
fn surface_speed_and_chip_load_read_the_operations_speed() {
    let mut h = shell_harness();
    h.run();
    open_tool(&mut h);
    type_speed(&mut h, "4800");
    let vc = 4800.0 * std::f64::consts::PI * draft_diameter(&h) / 1000.0;
    assert!(h.query_by_label(&format!("Vc {vc:.0}")).is_some(), "the derived word reads the operation's speed: Vc {vc:.0}");
    assert!(h.query_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)").is_some(), "fz field");
    assert!(h.query_by_role_and_label(Role::SpinButton, "Plunge fz").is_some(), "plunge fz field");
    {
        let st = &mut h.state_mut().state;
        let tool_name = st.op_ui.tool.clone();
        let tool = model::find_by_name(&st.world, &tool_name).and_then(|t| model::tool_of(&st.world, &t)).expect("tool");
        let cmd = camcraft_app::commands::ChangeTool::new(&st.world, &tool_name, camcraft_app::tools::Tool { flutes: None, ..tool }).expect("change tool");
        st.history.execute(&st.world, cmd);
    }
    h.run_steps(3);
    let fz = h.get_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)");
    assert!(fz.accesskit_node().is_disabled(), "fz is disabled when flutes are not stated");
}
