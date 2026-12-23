//! #1440: the setup's Tool list page follows the WCS page's layout -
//! titled groups, the readout as a table, the exports last - and keeps
//! what it said with no tools. Provenance: our own page law.

use super::*;
use crate::egui_app::tool_list_page as page;
use crate::state::SetupPage;

fn open_tools(harness: &mut Harness<'static, ShellUi>) {
    harness.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    harness.run_steps(2);
    crate::actions::target(&mut harness.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Tools));
    harness.run_steps(2);
}

#[test]
fn the_tool_list_page_is_laid_out_in_groups_like_the_wcs_page() {
    let mut harness = shell_harness();
    open_tools(&mut harness);
    let rect = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect();
    let groups = ["Tools group", "Time and travel", "Export"];
    let tops: Vec<f32> = groups.iter().map(|g| rect(&harness, g).top()).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "groups stack top to bottom: {tops:?}");
    // The tools table sits in the first group, the readout's table in the
    // second.
    assert_header_row(&harness, &["T", "Tool", "\u{d8} mm"], tops[0], tops[1]);
    assert_header_row(&harness, &["Tool", "Ops", "Changes", "Cut", "Rapid", "Est (min)"], tops[1], tops[2]);
    assert!(harness.query_by_label_contains("Setup total: est").is_some(), "total line");
    // The exports come last, in order, one row each.
    let (t, s) = (rect(&harness, "Export tool list…"), rect(&harness, "Export setup sheets…"));
    assert!(t.top() > tops[2] && s.top() > t.top(), "export rows under the Export title: {t:?} {s:?}");
    // #6191: the "shared left edge" pixel pin left; the exports stay
    // reachable at 1280 x 720.
    super::fit_rule::reachable_at_min_window(&mut harness, "Tool list page", super::fit_rule::Room::Leaf(Tab::Properties), &["Export tool list…", "Export setup sheets…"]);
}

/// Every header of a table, once each between two group titles, in order
/// left to right - so dropping or moving any column is red. #6191: the
/// "one row within 2 px" pin left.
fn assert_header_row(h: &Harness<'static, ShellUi>, headers: &[&str], lo: f32, hi: f32) {
    let rects: Vec<egui::Rect> = headers
        .iter()
        .map(|l| {
            let found: Vec<egui::Rect> =
                h.query_all_by_label(l).map(|n| n.rect()).filter(|r| r.top() > lo && r.top() < hi).collect();
            assert_eq!(found.len(), 1, "header {l:?} once between {lo} and {hi}: {found:?}");
            found[0]
        })
        .collect();
    assert!(rects.windows(2).all(|w| w[0].left() < w[1].left()), "{headers:?} left to right: {rects:?}");
}

/// With no operation in the setup, the page says what it said before the
/// tidy, in the same places, and still offers the exports.
#[test]
fn the_tool_list_page_keeps_its_empty_messages_with_no_tools() {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    open_tools(&mut harness);
    let top = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect().top();
    let none_t = top(&harness, "No operation in this setup uses a tool yet.");
    let none_r = top(&harness, "Tool list: no generated operation in this setup yet.");
    assert!(top(&harness, "Tools group") < none_t, "tools message under its group");
    assert!(none_t < top(&harness, "Time and travel") && top(&harness, "Time and travel") < none_r);
    assert!(none_r < top(&harness, "Export tool list…"), "exports last");
    assert!(harness.query_by_label("Est (min)").is_none(), "no table header with no rows");
}

const TOOL: &str = "EM-0600-4FL";

fn open_tool<'a>(h: &'a Harness<'static, ShellUi>) -> Option<&'a str> {
    h.state().state.tool_library.as_ref().and_then(|v| v.open_tool())
}

/// Click the entry `entry` of the row menu of `tool`.
fn pick(h: &mut Harness<'static, ShellUi>, tool: &str, entry: &str) {
    h.get_by_label(&page::menu_name(tool)).scroll_to_me();
    h.run_steps(6);
    h.get_by_label(&page::menu_name(tool)).click();
    h.run_steps(3);
    h.get_by_label(entry).click();
    h.run_steps(3);
}

/// #1992, flow v2 slice 37: at 1280 x 720 each column of the tools table is in
/// the Properties leaf, with no scroll across, and the menu of a row opens the
/// tool in the tool library's editor. The setup stays the subject.
#[test]
fn the_tools_table_fits_the_properties_leaf_and_edit_opens_the_editor() {
    let mut harness = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::seeded());
    open_tools(&mut harness);
    let leaf = super::layout::leaf_rect(&harness.state().dock, &Tab::Properties).unwrap_or_else(|| panic!("the Properties leaf is laid out"));
    for label in ["T".to_owned(), "\u{d8} mm".to_owned(), page::menu_name(TOOL)] {
        let r = harness.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties").query_all_by_label(&label).next().unwrap_or_else(|| panic!("no {label}")).rect();
        assert!(r.left() >= leaf.left() && r.right() <= leaf.right(), "{label} {r:?} is inside the leaf {leaf:?}");
    }
    let (before, done) = (harness.state().state.ui_target.clone(), harness.state().state.history.done_len());
    pick(&mut harness, TOOL, page::EDIT);
    assert_eq!(open_tool(&harness), Some(TOOL), "Edit opens the tool in the editor");
    assert_eq!(harness.state().state.ui_target, before, "Properties keeps the setup");
    assert_eq!(harness.state().state.history.done_len(), done, "a look is no command");
}

/// #5960: the row takes the keyboard, and Enter on it opens the tool.
#[test]
fn enter_on_a_focused_tools_row_opens_the_tool() {
    let mut harness = shell_harness();
    open_tools(&mut harness);
    let done = harness.state().state.history.done_len();
    let Some(row) = harness
        .get_by_role_and_label(egui::accesskit::Role::Pane, "Properties")
        .query_all_by_role_and_label(egui::accesskit::Role::Button, TOOL)
        .next()
    else {
        panic!("the tools table has the row {TOOL}");
    };
    row.focus();
    harness.run_steps(2);
    harness.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    harness.run_steps(3);
    assert_eq!(open_tool(&harness), Some(TOOL), "Enter opens the tool");
    assert_eq!(harness.state().state.history.done_len(), done, "opening the tool lands no command");
}

/// Remove is shut while an operation uses the tool, and is one undo step for
/// a tool that none uses.
#[test]
fn remove_waits_until_no_operation_uses_the_tool() {
    let mut harness = shell_harness();
    open_tools(&mut harness);
    pick(&mut harness, TOOL, page::REMOVE);
    assert!(model::find_by_name(&harness.state().state.world, TOOL).is_some(), "Contour1 uses it");
    let mut blank = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    open_tools(&mut blank);
    let (name, tool) = camcraft_app::tools::catalog().into_iter().next().expect("a tool");
    blank.state_mut().state.pending.push_back(CommandKind::AddTool { name: name.to_owned(), tool });
    blank.run_steps(3);
    let done = blank.state().state.history.done_len();
    pick(&mut blank, name, page::REMOVE);
    assert!(model::find_by_name(&blank.state().state.world, name).is_none(), "the unused tool is gone");
    assert_eq!(blank.state().state.history.done_len(), done + 1, "one undo step");
}

/// #6108: the time table breaks each tool down by operation - one row per
/// operation under its tool, cut and rapid minutes apart - and names the
/// tool-change allowance on its own line, so the lines add up to the row.
#[test]
fn the_time_table_breaks_each_tool_down_by_operation() {
    let mut harness = shell_harness();
    open_tools(&mut harness);
    let top = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect().top();
    let (lo, hi) = (top(&harness, "Time and travel"), top(&harness, "Export tool list…"));
    assert_header_row(&harness, &["Tool", "Ops", "Changes", "Cut", "Rapid", "Cut (min)", "Rapid (min)", "Est (min)"], lo, hi);
    let between = |h: &Harness<'static, ShellUi>, needle: &str| {
        h.query_all_by_label_contains(needle).any(|n| n.rect().top() > lo && n.rect().top() < hi)
    };
    assert!(between(&harness, "Contour1"), "an operation row under its tool");
    assert!(between(&harness, "tool change(s)"), "the allowance line");
}

/// The walk of 22 Dec: three tools added in the Tool library while no
/// operation uses one show on the setup page at once, and both the setup
/// page and the library's Document list run T1 first, not newest first.
#[test]
fn the_jobs_tools_show_on_the_setup_page_and_in_the_library_t1_first() {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    open_tools(&mut harness);
    let st = &mut harness.state_mut().state;
    for (name, tool) in camcraft_app::tools::catalog().into_iter().take(3) {
        let world = &st.world;
        st.history.execute(world, camcraft_app::commands::AddTool::new(world, name, tool).expect("tool"));
    }
    let numbers = camcraft_app::tool_numbers::numbers(&st.world).expect("numbers");
    let number = |t: &str| numbers.iter().find(|(n, _)| n == t).map(|(_, n)| *n);
    let page: Vec<Option<u32>> = crate::egui_app::tool_list_page::table_rows(st, Some("Setup1")).iter().map(|(t, ops)| {
        assert_eq!(*ops, 0, "no operation uses {t} yet");
        number(t)
    }).collect();
    assert_eq!(page.len(), 3, "every tool of the job is listed: {page:?}");
    assert!(page.windows(2).all(|w| w[0] < w[1]), "the setup page runs T1 first: {page:?}");
    let hits = st.tool_hits(crate::state::ToolSource::Document, "");
    let listed: Vec<Option<u32>> = hits.rows.iter().map(|r| r.number).collect();
    assert!(listed.windows(2).all(|w| w[0] < w[1]), "the library's Document list runs T1 first: {listed:?}");
    harness.run_steps(2);
    let first = camcraft_app::tools::catalog().into_iter().next().map(|(n, _)| n.to_owned()).unwrap_or_default();
    assert!(harness.query_all_by_label(&first).next().is_some(), "the page shows {first} before any operation uses it");
}
