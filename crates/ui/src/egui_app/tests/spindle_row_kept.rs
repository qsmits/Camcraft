//! What a typed speed keeps when the tool or the material changes; stands under
//! `spindle_row` (the 400-line law).
//! Provenance: our own tests; no vendor material.

use super::*;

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

/// A new operation on a machine that is slower than its tool: the page says
/// beside the cutting data what the machine held, and a typed feed ends it.
#[test]
fn the_page_says_that_the_machine_held_the_feed_of_the_tool() {
    use camcraft_app::machine::{AxisLimits, Machine};
    let mut h = shell_harness();
    h.run();
    let st = &mut h.state_mut().state;
    let axis = |name: &str| AxisLimits { name: name.into(), feed: Some(700.0), ..Default::default() };
    let m = Machine { model: "Slow".into(), kind: Some("mill".into()), axes: ["X", "Y", "Z"].map(axis).to_vec(), ..Default::default() };
    let load = camcraft_app::commands::LoadMachine::new(&st.world, "slow.mch".into(), Some(m)).expect("machine");
    st.history.execute(&st.world, load);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("catalog tool").1;
    let add = camcraft_app::commands::AddTool::new(&st.world, "EM-1000-4FL", tool.clone()).expect("add");
    st.history.execute(&st.world, add);
    st.doc_version += 1;
    let kind = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind");
    crate::actions::add_operation_with(st, kind, "EM-1000-4FL");
    h.run_steps(4);
    // This kind has its cutting data on the Feeds tab.
    h.get_by_label("Feeds").click();
    h.run_steps(4);
    let words = format!("tool feed {:.0} mm/min held to the machine's 700", tool.feed);
    assert!(h.query_by_label_contains(&words).is_some(), "{words}: {}", h.state().state.status);
    let st = &mut h.state_mut().state;
    assert_eq!(camcraft_app::cutting::feed_of(&st.op_ui.params), Some(700.0), "the held number is the one that is stored");
    if let camcraft_app::operation::OpParams::Pocket { feed, .. } = &mut st.op_ui.params {
        *feed = 650.0;
    }
    h.run_steps(3);
    assert!(h.query_by_label_contains(&words).is_none(), "typed now");
}

/// A number that is typed on the page between two changes of the tool is the
/// user's at the second change too, before anything is applied.
#[test]
fn a_number_typed_after_a_tool_change_stays_at_the_next_one() {
    use camcraft_app::operation::OpParams;
    let mut h = shell_harness();
    h.run();
    let st = &mut h.state_mut().state;
    let first = st.op_ui.tool.clone();
    for name in ["EM-1000-4FL", "EM-0800-4FL"] {
        let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == name).expect("catalog tool").1;
        let add = camcraft_app::commands::AddTool::new(&st.world, name, tool).expect("add");
        st.history.execute(&st.world, add);
    }
    st.put_tool_in_draft("EM-1000-4FL");
    let step = |p: &mut OpParams, v: Option<f64>| {
        let OpParams::Contour { stepdown, .. } = p else { panic!("a contour") };
        *stepdown = v.unwrap_or(*stepdown);
        *stepdown
    };
    step(&mut st.op_ui.params, Some(0.7));
    st.put_tool_in_draft("EM-0800-4FL");
    assert_eq!(step(&mut st.op_ui.params, None), 0.7, "typed on the page");
    st.put_tool_in_draft(&first);
    assert_eq!(step(&mut st.op_ui.params, None), 0.7);
}

/// A typed feed keeps its feed per tooth with a smaller tool. The page says
/// beside the cutting data what that tool states; nothing is held or stopped.
#[test]
fn the_page_says_a_typed_feed_over_the_feed_per_tooth_of_the_tool() {
    use camcraft_app::operation::OpParams;
    let mut h = shell_harness();
    h.run();
    h.get_by_label("Tool group").click();
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    let small = st.op_ui.tool.clone();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("catalog tool").1;
    let add = camcraft_app::commands::AddTool::new(&st.world, "EM-1000-4FL", tool).expect("add");
    st.history.execute(&st.world, add);
    st.doc_version += 1;
    st.put_tool_in_draft("EM-1000-4FL");
    // S5800 with four flutes: 0.125 mm per tooth, under the 0.129 of this tool.
    if let OpParams::Contour { feed, .. } = &mut st.op_ui.params {
        *feed = 2900.0;
    }
    h.run_steps(3);
    let notes = |h: &Harness<'static, ShellUi>| h.query_all_by_label_contains("mm/tooth, ").count();
    assert_eq!(notes(&h), 0, "under the tool's own");
    h.state_mut().state.put_tool_in_draft(&small);
    h.run_steps(3);
    let words = format!("0.125 mm/tooth, {small} states 0.047");
    assert_eq!(h.query_all_by_label(&words).count(), 1, "{words}: {:?}", h.state().state.op_ui.params);
    assert_eq!(camcraft_app::cutting::feed_of(&h.state().state.op_ui.params), Some(4750.0), "the typed feed per tooth stays");
    h.state_mut().state.put_tool_in_draft("EM-1000-4FL");
    h.run_steps(3);
    assert_eq!(notes(&h), 0, "back on the large tool");
}
