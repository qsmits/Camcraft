//! Who gave the numbers of the open page: the typing is the mark, the page's numbers are
//! those that land, and the first tool gives back everything that a try changed.
//! Provenance: our own tests; F = fz z n of any machining handbook.

use camcraft_app::commands::{AddTool, CreateOperation, SetStock};
use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{Height, HeightReference, OpParams, OpType, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};

use super::{live, open};
use crate::state::State;

fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool");
    Tool { diameter: d, flutes: Some(z), rpm, feed, flute_len: 2.0 * d, shank_d: d, cutting: Vec::new(), ..t }
}

/// The page of a new operation with the first of `tools`: nobody typed a number of it.
fn page(kind: OpType, tools: &[(&str, Tool)]) -> State {
    let mut state = State::new();
    for (name, tool) in tools {
        state.history.execute(&state.world, AddTool::new(&state.world, name, tool.clone()).expect("tool"));
    }
    state.history.execute(&state.world, SetStock::new(&state.world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 40.0 }, Default::default()).expect("stock"));
    let mut p = seed_params(kind.ordinal());
    seed_for_tool(&state.world, &mut p, &tools[0].1);
    if let OpParams::Pocket { top_z, bottom_z, .. } = &mut p {
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::TopOfStock, -5.0);
    }
    state.history.execute(&state.world, CreateOperation::new(&state.world, "Op", tools[0].0, SrcRef::Stock, p).expect("operation"));
    state.doc_version += 1;
    open(&mut state, "Op");
    state
}

/// What the row `label` does when its field took the typed number `v`.
fn type_in(state: &mut State, label: &str, v: f64) {
    let mut typing = state.op_ui.by_user();
    let (OpParams::Pocket { feed, stepover, stepdown, .. } | OpParams::Face { feed, stepover, stepdown: Some(stepdown), .. }) = &mut *typing else { panic!("a Pocket or a Face") };
    let field = match label {
        "Feed" => feed,
        "Stepover" => stepover,
        _ => stepdown,
    };
    *field = v;
    let place = std::ptr::from_ref(field).addr();
    typing.took(&[place]);
}

fn feeds(p: &OpParams) -> (f64, f64) {
    let (OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Face { feed, plunge_feed, .. }) = p else { panic!("{p:?}") };
    (*feed, *plunge_feed)
}

fn steps(p: &OpParams) -> (f64, f64) {
    let (OpParams::Pocket { stepover, stepdown, .. } | OpParams::Face { stepover, stepdown: Some(stepdown), .. }) = p else { panic!("{p:?}") };
    (*stepover, *stepdown)
}

fn apply(state: &mut State) -> Operation {
    state.apply_operation_params("Op");
    state.drain_actions();
    state.sync_ops_ui();
    assert!(!state.has_page_edits(), "{}", *state.status);
    live(state, "Op")
}

/// S8000 takes the feed of the page to F2400, and then F1200 is typed, the number that the
/// document has: it lands, and it is the user's.
#[test]
fn a_feed_typed_back_to_the_number_of_before_lands_as_typed() {
    let mut state = page(OpType::Pocket, &[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    state.put_speed_in_draft(Some(8000.0));
    assert_eq!(feeds(&state.op_ui.params), (2400.0, 600.0));
    type_in(&mut state, "Feed", 1200.0);
    state.sync_ops_ui();
    let shown = (state.op_ui.spindle_rpm, state.op_ui.params.clone());
    let op = apply(&mut state);
    assert_eq!((op.spindle_rpm, op.params.clone()), shown, "what the page shows");
    assert_eq!((op.spindle_rpm, feeds(&op.params)), (Some(8000.0), (1200.0, 300.0)));
    assert_eq!((op.origins.of(Number::Feed), op.origins.of(Number::Plunge)), (Origin::Typed, Origin::Given));
}

/// The number that stands in the field, typed again: an edit, because it is the user's now.
/// It moves no number, so the path stays good. A second time there is nothing to say.
#[test]
fn the_number_that_stands_typed_again_is_the_users() {
    let mut state = page(OpType::Pocket, &[("T", mill(10.0, 4, 4000.0, 1200.0)), ("U", mill(10.0, 4, 4000.0, 3000.0))]);
    state.execute_edit(camcraft_app::commands::GenerateOperation::new(&state.world, "Op").expect("path"));
    state.sync_ops_ui();
    let before = live(&state, "Op");
    for (label, number) in [("Feed", Number::Feed), ("Stepover", Number::Stepover)] {
        let (feed, over) = (feeds(&state.op_ui.params).0, steps(&state.op_ui.params).0);
        type_in(&mut state, label, if label == "Feed" { feed } else { over });
        assert!(state.has_page_edits(), "{label}");
        assert_eq!(state.page_edits().iter().map(|m| m.label).collect::<Vec<_>>(), [Some(label)]);
        let op = apply(&mut state);
        assert_eq!((op.origins.of(number), &op.params, op.stamp), (Origin::Typed, &before.params, before.stamp), "{label}");
        type_in(&mut state, label, if label == "Feed" { feed } else { over });
        assert!(!state.has_page_edits(), "{label} once more");
    }
    state.put_tool_in_draft("U");
    assert_eq!(feeds(&state.op_ui.params).0, 1200.0, "it does not follow the tool");
    // The same for the speed of the operation.
    state.discard_page_edits();
    state.put_speed_in_draft(Some(4000.0));
    assert_eq!(apply(&mut state).spindle_rpm, Some(4000.0));
    state.history.undo(&state.world);
    state.doc_version += 1;
    state.sync_ops_ui();
    assert_eq!((live(&state, "Op").spindle_rpm, state.op_ui.spindle_rpm), (None, None));
}

/// An edit that waits on the page stays the user's while the document changes beside it.
#[test]
fn a_typed_number_waits_on_the_page_over_a_change_of_the_document() {
    let mut state = page(OpType::Pocket, &[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    type_in(&mut state, "Feed", 1200.0);
    let faster = Tool { feed: 2000.0, ..mill(10.0, 4, 4000.0, 1200.0) };
    state.execute_edit(camcraft_app::commands::ChangeTool::new(&state.world, "T", faster).expect("tool"));
    state.sync_ops_ui();
    assert_eq!(feeds(&live(&state, "Op").params), (2000.0, 500.0), "nobody typed the one of the document: it follows the tool");
    assert_eq!(feeds(&state.op_ui.params), (1200.0, 300.0), "the page keeps what was typed");
    let op = apply(&mut state);
    assert_eq!((feeds(&op.params), op.origins.of(Number::Feed)), ((1200.0, 300.0), Origin::Typed));
}

/// The first tool gives back all of its numbers, also after three others: the stepover of a
/// Face, which goes with the size of the cutter, the depth that a short tool cannot take,
/// the speed and the feeds. Each try is worked out from the first tool, not from the last one.
#[test]
fn the_first_tool_gives_back_the_steps_too() {
    let short = Tool { flute_len: 1.0, ..mill(20.0, 4, 2000.0, 800.0) };
    let tools = [("D10", mill(10.0, 4, 4000.0, 1440.0)), ("D20", mill(20.0, 4, 2000.0, 800.0)), ("SHORT", short), ("D3", mill(3.0, 2, 9000.0, 300.0))];
    for kind in [OpType::Face, OpType::Pocket] {
        let mut state = page(kind, &tools);
        if let OpParams::Face { stepdown, .. } = &mut *state.op_ui.by_user() {
            *stepdown = Some(1.0);
        }
        type_in(&mut state, "Stepover", 2.0);
        type_in(&mut state, "Stepdown", 1.5);
        type_in(&mut state, "Feed", 1440.0);
        let first = (state.op_ui.spindle_rpm, state.op_ui.params.clone());
        state.put_tool_in_draft("D3");
        state.put_tool_in_draft("D20");
        let share = if kind == OpType::Face { 4.0 } else { 2.0 };
        assert_eq!(steps(&state.op_ui.params), (share, 1.5));
        for tool in ["SHORT", "D3", "D20"] {
            state.put_tool_in_draft(tool);
        }
        assert_eq!(steps(&state.op_ui.params), (share, 1.5), "{kind:?}: from the first tool, not from the last try");
        state.put_tool_in_draft("D10");
        assert_eq!((state.op_ui.spindle_rpm, state.op_ui.params.clone()), first, "{kind:?}");
        // A step that is typed on a try is the user's there and on the first tool.
        state.put_tool_in_draft("D20");
        type_in(&mut state, "Stepdown", 0.7);
        state.put_tool_in_draft("D10");
        assert_eq!(steps(&state.op_ui.params), (2.0, 0.7), "{kind:?}");
        let shown = state.op_ui.params.clone();
        assert_eq!(apply(&mut state).params, shown, "{kind:?}");
    }
}

/// A feed that was typed over the limit of an axis stands as it was typed, on the page too:
/// a try of another tool and the way back do not hold it.
#[test]
fn a_try_does_not_hold_a_number_of_the_first_tool() {
    use camcraft_app::machine::{AxisLimits, Machine};
    let mut state = page(OpType::Pocket, &[("T", mill(10.0, 4, 4000.0, 1200.0)), ("U", mill(12.0, 4, 3000.0, 900.0))]);
    let axis = |n: &str| AxisLimits { name: n.into(), feed: Some(1500.0), ..Default::default() };
    let slow = Machine { model: "S".into(), kind: Some("mill".into()), axes: ["X", "Y", "Z"].map(axis).to_vec(), ..Default::default() };
    state.execute_edit(camcraft_app::commands::LoadMachine::new(&state.world, "s.mch".into(), Some(slow)).expect("machine"));
    state.sync_ops_ui();
    type_in(&mut state, "Feed", 2000.0);
    state.put_tool_in_draft("U");
    assert_eq!(feeds(&state.op_ui.params).0, 1500.0);
    state.put_tool_in_draft("T");
    assert_eq!(feeds(&state.op_ui.params).0, 2000.0, "the post names it");
    // Also where another number was typed on the try.
    state.put_tool_in_draft("U");
    type_in(&mut state, "Stepover", 1.25);
    state.put_tool_in_draft("T");
    assert_eq!((feeds(&state.op_ui.params).0, steps(&state.op_ui.params).0), (2000.0, 1.25));
    // A change of the document beside the tool and the material works no number out again.
    state.execute_edit(AddTool::new(&state.world, "V", mill(8.0, 4, 5000.0, 900.0)).expect("tool"));
    state.sync_ops_ui();
    assert_eq!(feeds(&state.op_ui.params).0, 2000.0);
}

fn agent(state: &mut State, patch: &serde_json::Value) {
    state.execute_edit(camcraft_app::commands::EditOperationParams::with_params_patch(&state.world, "Op", patch).expect("patch"));
    state.sync_ops_ui();
}

fn tool_edit(state: &mut State, name: &str, edit: impl FnOnce(&mut Tool)) {
    let mut t = camcraft_app::model::find_by_name(&state.world, name).and_then(|e| camcraft_app::model::tool_of(&state.world, &e)).expect("tool");
    edit(&mut t);
    state.execute_edit(camcraft_app::commands::ChangeTool::new(&state.world, name, t).expect("tool edit"));
    state.sync_ops_ui();
}

/// An agent gives the operation other numbers while a tool is tried on its page: they stand,
/// and the tool that was tried is dropped, with a line. A number of nobody comes back.
#[test]
fn another_edit_of_the_operation_ends_the_tries() {
    let mut state = page(OpType::Pocket, &[("A", mill(10.0, 4, 4000.0, 1200.0)), ("B", mill(10.0, 4, 4000.0, 2400.0))]);
    type_in(&mut state, "Feed", 1100.0);
    state.put_tool_in_draft("B");
    agent(&mut state, &serde_json::json!({ "spindle_rpm": 1000.0, "feed": 300.0 }));
    assert_eq!((state.op_ui.tool.as_str(), state.op_ui.spindle_rpm, feeds(&state.op_ui.params).0), ("A", Some(1000.0), 300.0));
    assert!(state.status.contains("the tool that was tried is dropped") && !state.has_page_edits(), "{}", *state.status);
    // An edit beside the numbers leaves the tries.
    state.put_tool_in_draft("B");
    agent(&mut state, &serde_json::json!({ "stock_to_leave": 0.2 }));
    assert_eq!(state.op_ui.tool, "B");
    let op = apply(&mut state);
    assert_eq!((op.tool.as_str(), op.spindle_rpm, feeds(&op.params).0), ("B", Some(1000.0), 300.0));
}

/// Each try is worked out from the tools of now: a tool that was tried, and that got a lower
/// feed or a maximum after that, gives the lower number, on the page and in the document.
#[test]
fn a_tool_that_is_tried_again_gives_the_numbers_of_now() {
    for maximum in [false, true] {
        for wait in [false, true] {
            let mut state = page(OpType::Pocket, &[("A", mill(10.0, 4, 4000.0, 1200.0)), ("B", mill(10.0, 4, 4000.0, 2400.0)), ("C", mill(8.0, 4, 5000.0, 900.0))]);
            state.put_tool_in_draft("B");
            assert_eq!(feeds(&state.op_ui.params), (2400.0, 600.0));
            if !wait {
                state.put_tool_in_draft("C");
            }
            tool_edit(&mut state, "B", |t| if maximum { t.max_chip_load = Some(0.075) } else { t.feed = 1200.0 });
            state.put_tool_in_draft("B");
            assert_eq!(feeds(&state.op_ui.params).0, 1200.0, "maximum {maximum}, still on the page {wait}");
            assert_eq!(feeds(&apply(&mut state).params).0, 1200.0);
        }
    }
}

/// A feed that was typed counts from the speed and the tool that it was typed for: it goes
/// down with a lower speed that is typed after it, comes back with the first one, and never
/// goes over what was typed.
#[test]
fn a_typed_feed_never_goes_over_what_was_typed() {
    let mut state = page(OpType::Pocket, &[("T", mill(10.0, 4, 4000.0, 1200.0)), ("U", mill(10.0, 2, 4000.0, 1200.0))]);
    type_in(&mut state, "Feed", 1200.0);
    for (speed, feed) in [(8000.0, 1200.0), (2000.0, 600.0), (4000.0, 1200.0)] {
        state.put_speed_in_draft(Some(speed));
        assert_eq!(feeds(&state.op_ui.params).0, feed, "S{speed}");
    }
    state.put_tool_in_draft("U");
    assert_eq!(feeds(&state.op_ui.params).0, 600.0, "0.075 mm for each of two teeth");
    type_in(&mut state, "Feed", 700.0);
    state.put_tool_in_draft("T");
    assert_eq!(feeds(&state.op_ui.params).0, 700.0, "typed on two teeth, and never over it");
}

/// The plunge feed that nobody typed goes with the feed that is typed on the page, before
/// Apply and up and down: a quarter of it, and never more than the tool gives. What was
/// typed itself stands.
#[test]
fn the_plunge_feed_follows_the_typed_feed_on_the_page() {
    let mut state = page(OpType::Pocket, &[("T", mill(10.0, 4, 5800.0, 3000.0)), ("U", mill(10.0, 4, 5800.0, 1000.0))]);
    for (feed, plunge) in [(200.0, 50.0), (1002.0, 250.0), (8000.0, 750.0), (203.0, 50.0)] {
        type_in(&mut state, "Feed", feed);
        state.sync_ops_ui();
        assert_eq!(feeds(&state.op_ui.params), (feed, plunge));
    }
    state.put_tool_in_draft("U");
    assert_eq!(feeds(&state.op_ui.params), (203.0, 50.0), "another tool");
    state.put_tool_in_draft("T");
    let op = apply(&mut state);
    assert_eq!((feeds(&op.params), op.origins.of(Number::Plunge)), ((203.0, 50.0), Origin::Given), "what the page shows");
    // The document has F203 and 50 now: the page goes up with a higher number, and Esc back.
    type_in(&mut state, "Feed", 1000.0);
    state.sync_ops_ui();
    assert_eq!(feeds(&state.op_ui.params), (1000.0, 250.0));
    state.discard_page_edits();
    assert_eq!(feeds(&state.op_ui.params), (203.0, 50.0));
    if let OpParams::Pocket { plunge_feed, .. } = &mut *state.op_ui.by_user() {
        *plunge_feed = 600.0;
    }
    type_in(&mut state, "Feed", 100.0);
    state.sync_ops_ui();
    assert_eq!(feeds(&apply(&mut state).params), (100.0, 600.0), "typed");
    state.history.undo(&state.world);
    assert_eq!(feeds(&live(&state, "Op").params), (203.0, 50.0));
}

/// A number that is typed after Apply was clicked, and before the document has it, is an
/// edit of the page, and it is the user's.
#[test]
fn a_number_typed_after_apply_was_sent_stays() {
    let mut state = page(OpType::Pocket, &[("T", mill(10.0, 4, 4000.0, 1200.0)), ("U", mill(10.0, 4, 4000.0, 3000.0))]);
    type_in(&mut state, "Feed", 1100.0);
    state.apply_operation_params("Op");
    type_in(&mut state, "Feed", 900.0);
    state.drain_actions();
    state.sync_ops_ui();
    assert_eq!((feeds(&live(&state, "Op").params).0, feeds(&state.op_ui.params).0), (1100.0, 900.0));
    state.put_tool_in_draft("U");
    assert_eq!(feeds(&state.op_ui.params).0, 900.0, "it does not follow the tool");
    state.put_tool_in_draft("T");
    let op = apply(&mut state);
    assert_eq!((feeds(&op.params).0, op.origins.of(Number::Feed)), (900.0, Origin::Typed));
}

/// The feed that stands, typed for a lower speed: Apply stores it as the page shows it, and
/// does not take it down with the speed again.
#[test]
fn apply_stores_the_feed_that_was_typed_for_the_speed_of_the_page() {
    let mut state = page(OpType::Pocket, &[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    state.put_speed_in_draft(Some(2000.0));
    assert_eq!(feeds(&state.op_ui.params).0, 600.0);
    type_in(&mut state, "Feed", 1200.0);
    state.sync_ops_ui();
    let shown = feeds(&state.op_ui.params);
    assert_eq!(shown, (1200.0, 150.0), "the tool gives 150 at S2000");
    let op = apply(&mut state);
    assert_eq!((op.spindle_rpm, feeds(&op.params)), (Some(2000.0), shown));
}

/// The page says beside the cutting data what the tool gives more, so the line on a change of
/// the material does not say it again.
#[test]
fn the_line_on_a_material_does_not_say_what_the_tool_gives_more() {
    let steel = Some(camcraft_app::tools::WorkMaterial::MildSteel);
    let rows = vec![camcraft_app::tool_cutting_rows::CuttingRow::plain(steel, 6000.0, 1800.0)];
    let mut state = page(OpType::Pocket, &[("T", Tool { cutting: rows, ..mill(10.0, 4, 4000.0, 1200.0) })]);
    type_in(&mut state, "Feed", 1000.0);
    apply(&mut state);
    state.pending.push_back(crate::state::CommandKind::SetStockMaterial(steel));
    state.drain_actions();
    state.sync_ops_ui();
    assert_eq!(*state.status, "Stock is now mild steel. Op: the speed went from S4000 to S6000, and your F1000 stays.");
    assert!(state.kept_words().is_none_or(|w| !w.contains("the tool gives")), "{:?}", state.kept_words());
    let op = live(&state, "Op");
    assert!(state.feed_notes("Op", &op).iter().any(|w| w.contains("the tool gives feed 1800")));
}

/// The return feed of a Trochoidal slot follows a speed and a feed that are typed on the page.
#[test]
fn the_return_feed_follows_on_the_page() {
    let mut state = page(OpType::TrochoidalSlot, &[("T", mill(6.0, 4, 9500.0, 1800.0))]);
    let numbers = |state: &State| if let OpParams::TrochoidalSlot { feed, plunge_feed, return_feed, .. } = &state.op_ui.params { (*feed, *plunge_feed, *return_feed) } else { panic!("a Trochoidal slot") };
    for (speed, want) in [(2000.0, (378.0, 94.0, 756.0)), (9500.0, (1800.0, 450.0, 2400.0)), (1000.0, (189.0, 47.0, 378.0))] {
        state.put_speed_in_draft(Some(speed));
        assert_eq!(numbers(&state), want, "S{speed}");
    }
    if let OpParams::TrochoidalSlot { feed, .. } = &mut *state.op_ui.by_user() {
        *feed = 80.0;
    }
    state.sync_ops_ui();
    assert_eq!(numbers(&state), (80.0, 20.0, 160.0));
}

/// A shipped tool that is tried on steel runs the suggestion. A feed that is typed there stands
/// as it is typed, beside that speed.
#[test]
fn a_feed_typed_beside_a_suggested_speed_leaves_it() {
    let em = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    let mut state = page(OpType::Pocket, &[("OWN", mill(8.0, 4, 4000.0, 1200.0)), ("EM", em)]);
    state.pending.push_back(crate::state::CommandKind::SetStockMaterial(Some(camcraft_app::tools::WorkMaterial::MildSteel)));
    state.drain_actions();
    state.sync_ops_ui();
    state.put_tool_in_draft("EM");
    assert_eq!((state.op_ui.spindle_rpm, feeds(&state.op_ui.params)), (Some(5889.0), (1413.0, 353.0)));
    type_in(&mut state, "Feed", 1000.0);
    state.sync_ops_ui();
    assert_eq!((state.op_ui.spindle_rpm, feeds(&state.op_ui.params)), (Some(5889.0), (1000.0, 250.0)));
    let op = apply(&mut state);
    assert_eq!((op.spindle_rpm, feeds(&op.params)), (Some(5889.0), (1000.0, 250.0)));
}

/// The file marks a feed as the tool's that is not: it counts as typed on the page too. So the
/// same number typed again is no edit, and a newer number of an agent is shown.
#[test]
fn a_wrong_mark_of_the_file_makes_no_edit_of_the_same_number() {
    let mut state = page(OpType::Pocket, &[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    let e = camcraft_app::model::find_by_name(&state.world, "Op").expect("operation");
    let mut op = live(&state, "Op");
    camcraft_app::operation::origins::set_feed(&mut op.params, "feed", 300.0);
    assert_eq!(op.origins.of(Number::Feed), Origin::Given);
    e.entity_view(&state.world).set(op);
    state.doc_version += 1;
    state.sync_ops_ui();
    type_in(&mut state, "Feed", 300.0);
    assert!(!state.has_page_edits());
    let patch = camcraft_app::commands::EditOperationParams::with_params_patch(&state.world, "Op", &serde_json::json!({ "feed": 100.0 })).expect("patch");
    state.execute_edit(patch);
    state.sync_ops_ui();
    assert_eq!((feeds(&live(&state, "Op").params).0, feeds(&state.op_ui.params).0), (100.0, 100.0));
}
