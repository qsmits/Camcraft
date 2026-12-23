//! #8143 in the tool library of the flow redesign: each road that puts a tool
//! on an operation reads the tool's row for the material of the setup's
//! stock. "Use for a new <kind>", "Use for <operation>" on an open page, and a
//! tool of the user's own library. They took the place of the New tool guide,
//! which read the same material (`stock_material::in_force`).
//! Gate map: covers ui::state_tool_use, ui::op_draft and app::cutting_rows.
//! Provenance: our own tests over our own commands; no HSMWorks material
//! involved.

use camcraft_app::operation::{KindInfo, OpType};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial};
use camcraft_app::{cutting, model, posting, stock_material};

use super::*;
use crate::state::{CommandKind, ToolUse, UiTarget};

type H = Harness<'static, ShellUi>;

const TOOL: &str = "Rows";
const STEEL: CuttingRow = CuttingRow::plain(Some(WorkMaterial::MildSteel), 3000.0, 333.0);
const BRASS: CuttingRow = CuttingRow::plain(Some(WorkMaterial::Brass), 7000.0, 777.0);

/// A 10 mm end mill with a row for steel and one for brass.
fn mill() -> Tool {
    let (_, t) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("shipped");
    Tool { cutting: vec![STEEL, BRASS], ..t }
}

/// A stock of mild steel in a document whose own material is brass: only the
/// stock's row is right.
fn steel_stock_in_a_brass_document(seeded: bool) -> H {
    let shell = if seeded { ShellUi::seeded() } else { ShellUi::blank() };
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, shell);
    let st = &mut h.state_mut().state;
    if !seeded {
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    }
    st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, pos: [0.0, 0.0, 0.0], yaw_deg: 0.0 });
    st.pending.push_back(CommandKind::SetWorkMaterial(Some(WorkMaterial::Brass)));
    st.pending.push_back(CommandKind::SetStockMaterial(Some(WorkMaterial::MildSteel)));
    h.run_steps(5);
    let w = &h.state().state.world;
    let active = camcraft_app::setup::active(w);
    assert_eq!((cutting::material_of(w), stock_material::in_force(w, active.as_deref())), (Some(WorkMaterial::Brass), Some(WorkMaterial::MildSteel)), "{}", h.state().state.status);
    h
}

fn use_tool(h: &mut H, to: ToolUse, add: CommandKind) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::UseTool { at: st.doc_version, to, tool: TOOL.to_owned(), add: Some(Box::new(add)) });
    h.run_steps(5);
}

/// The feed of `op` and the speed that posts.
fn numbers(h: &H, op: &Operation) -> (Option<f64>, f64) {
    let w = &h.state().state.world;
    let tool = model::find_by_name(w, &op.tool).and_then(|e| model::tool_of(w, &e)).expect("the tool");
    (cutting::feed_of(&op.params), posting::posted_rpm_in(w, op, &tool))
}

fn the_new_operation(h: &H) -> Operation {
    let st = &h.state().state;
    let UiTarget::Operation(name) = &st.ui_target else { panic!("its page is open: {}", st.status) };
    model::find_by_name(&st.world, name).and_then(|e| model::operation_of(&st.world, &e)).expect("the operation")
}

fn face() -> ToolUse {
    ToolUse::New(KindInfo::ALL.iter().position(|k| k.ty == OpType::Face).expect("a kind of the table"))
}

#[test]
fn use_for_a_new_operation_takes_the_row_of_the_stock() {
    let mut h = steel_stock_in_a_brass_document(false);
    use_tool(&mut h, face(), CommandKind::AddCatalogTool { name: TOOL.to_owned(), tool: mill() });
    let op = the_new_operation(&h);
    assert_eq!(numbers(&h, &op), (Some(STEEL.feed), STEEL.rpm), "the steel row, not brass");
}

#[test]
fn a_tool_of_my_tools_keeps_its_rows_and_the_operation_takes_the_stocks() {
    let dir = std::env::temp_dir().join(format!("camcraft-ui-stock-row-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = steel_stock_in_a_brass_document(false);
    let mine = camcraft_app::tool_library::LibraryTool::bare(TOOL, mill());
    camcraft_app::my_tools::add(mine, &camcraft_app::my_tools::library_path(&dir)).expect("saved");
    let st = &mut h.state_mut().state;
    st.tool_list.mine.dir = Some(Some(dir.clone()));
    st.reload_my_tools();
    use_tool(&mut h, face(), CommandKind::AddMyTool(TOOL.to_owned()));
    let op = the_new_operation(&h);
    assert_eq!(numbers(&h, &op), (Some(STEEL.feed), STEEL.rpm));
    let _ = std::fs::remove_dir_all(&dir);
}

/// "Choose from library…" on an open page: the draft takes the feed of the
/// stock's row; the operation waits for Apply.
#[test]
fn use_for_the_open_page_puts_the_row_of_the_stock_into_the_draft() {
    let mut h = steel_stock_in_a_brass_document(true);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    use_tool(&mut h, ToolUse::Operation("Contour1".into()), CommandKind::AddCatalogTool { name: TOOL.to_owned(), tool: mill() });
    let st = &h.state().state;
    assert_eq!(st.op_ui.tool, TOOL, "{}", st.status);
    let stored = model::find_by_name(&st.world, "Contour1").and_then(|e| model::operation_of(&st.world, &e)).expect("the operation");
    assert_ne!(stored.tool, TOOL, "it waits for Apply");
    let draft = st.drafted_operation("Contour1", stored);
    assert_eq!(numbers(&h, &draft), (Some(STEEL.feed), STEEL.rpm), "the steel row, not brass");
}

/// The New tool guide refused a copy whose running speeds the material in
/// force would change. "Duplicate" is the one door to a copy now, and it keeps
/// each number and row: the copy posts what its source posts.
#[test]
fn a_duplicate_keeps_the_speeds_whatever_the_stock_is() {
    let mut h = steel_stock_in_a_brass_document(false);
    h.state_mut().state.pending.push_back(CommandKind::AddCatalogTool { name: TOOL.to_owned(), tool: mill() });
    h.run_steps(3);
    let before = h.state().state.tool_names();
    h.state_mut().state.pending.push_back(CommandKind::DuplicateTool(TOOL.to_owned()));
    h.run_steps(3);
    let st = &h.state().state;
    let copy = st.tool_names().into_iter().find(|n| !before.contains(n)).unwrap_or_else(|| panic!("a copy: {}", st.status));
    let read = |n: &str| model::find_by_name(&st.world, n).and_then(|e| model::tool_of(&st.world, &e)).expect("a tool");
    let (source, copy) = (read(TOOL), read(&copy));
    assert_eq!((source.rpm, source.feed, &source.cutting), (copy.rpm, copy.feed, &copy.cutting));
    let active = camcraft_app::setup::active(&st.world);
    let posts = |t: &Tool| camcraft_app::cutting_rows::rpm_in(&st.world, active.as_deref(), t);
    assert_eq!((posts(&source), posts(&copy)), (STEEL.rpm, STEEL.rpm));
}

/// The page shows the picked tool before Apply, and each row of it speaks of
/// that tool: the data row, the flutes, the feed per tooth and the suggestion.
#[test]
fn the_cutting_data_of_the_page_is_that_of_the_tool_it_shows() {
    let mut h = steel_stock_in_a_brass_document(true);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    if h.query_all_by_label(crate::egui_app::cutting_record::RECORD).next().is_none() {
        h.get_by_label("Tool group").click();
        h.run_steps(4);
    }
    let sees = |h: &H, words: &str| h.query_all_by_label_contains(words).next().is_some();
    // Shop words (coordinator, 23 Dec): the seeded tool is a shipped one without
    // values for steel, so the operation has the suggestion or its numbers.
    assert!(!sees(&h, "Mild steel (this tool)"), "the seeded tool has none");
    let tool = Tool { flutes: Some(3), ..mill() };
    use_tool(&mut h, ToolUse::Operation("Contour1".into()), CommandKind::AddCatalogTool { name: TOOL.to_owned(), tool });
    assert!(!sees(&h, "This tool has no values for mild steel") && sees(&h, "Mild steel (this tool)"), "the steel row of the new tool");
    let flutes = h.query_all_by_label("Flutes").find_map(|n| egui_kittest::kittest::NodeT::accesskit_node(&n).value());
    assert_eq!(flutes.as_deref(), Some("3"), "its flutes");
    let suggested = |h: &H| {
        let st = &h.state().state;
        let stored = model::find_by_name(&st.world, "Contour1").and_then(|e| model::operation_of(&st.world, &e)).expect("the operation");
        let before = camcraft_app::cutting::suggest(&st.world, "Contour1").expect("a suggestion");
        let shown = camcraft_app::cutting::suggest_for(&st.world, &st.drafted_operation("Contour1", stored)).expect("a suggestion");
        (format!("Suggested S{:.0} ", before.rpm), format!("Suggested S{:.0} ", shown.rpm))
    };
    let (before, shown) = suggested(&h);
    assert_ne!(before, shown, "the two tools differ");
    assert!(sees(&h, &shown) && !sees(&h, &before), "the suggestion of the tool on the page");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Apply").click();
    h.run_steps(5);
    assert_eq!(suggested(&h).0, shown, "Apply changes nothing in it: {}", h.state().state.status);
    assert!(sees(&h, &shown) && sees(&h, "Mild steel (this tool)"));
}
