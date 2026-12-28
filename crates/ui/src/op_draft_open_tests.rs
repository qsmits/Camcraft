//! #9636 with #9629: an open page with a pending place and a feed that nobody gave, while the part
//! turns, the tool changes and an agent gives a feed. The place follows the part, and the feed keeps
//! its stored number and its mark, or it is the given one.
//! Gate map: covers ui::op_draft, ui::op_draft_open, ui::op_draft_merge.
//! Provenance: our own page law; the turned points are by hand.

use camcraft_app::commands::{AddTool, EditOperationParams};
use camcraft_app::model;
use camcraft_app::open_feeds::{self, OpenFeeds, pair, put};
use camcraft_app::operation::OpType;
use camcraft_app::tools::Tool;
use serde_json::json;

use super::live;
use super::new_source::{A, agent, edit, frames, job, places, plate};
use crate::state::State;

const BOTH: OpenFeeds = OpenFeeds { feed: true, plunge_feed: true };

/// A slot on plate A whose feeds nobody gave: F1200 and F300 are stored, and its tool gives F400.
/// OTHER gives F240.
fn slot() -> State {
    let mut st = job(OpType::Slot, plate(A, (0.0, 40.0)));
    let e = model::find_by_name(&st.world, "EM-0600-4FL").expect("tool");
    let tool = Tool { feed: 400.0, cutting: Vec::new(), ..model::tool_of(&st.world, &e).expect("tool") };
    st.execute_edit(camcraft_app::commands::ChangeTool::new(&st.world, "EM-0600-4FL", tool.clone()).expect("edit"));
    st.execute_edit(AddTool::new(&st.world, "OTHER", Tool { feed: 240.0, ..tool }).expect("tool"));
    let mut params = live(&st, "Cut").params;
    put(&mut params, (1200.0, 300.0));
    st.execute_edit(EditOperationParams::new(&st.world, "Cut", params).expect("feeds"));
    let e = model::find_by_name(&st.world, "Cut").expect("Cut");
    open_feeds::set(&st.world, &e, BOTH);
    st.doc_version += 1;
    frames(&mut st, 1);
    assert_eq!((pair(&st.op_ui.params), st.has_page_edits()), (Some((400.0, 100.0)), false));
    st
}

fn stored(st: &State) -> (Option<(f64, f64)>, OpenFeeds) {
    let e = model::find_by_name(&st.world, "Cut").expect("Cut");
    (pair(&model::stored_operation_of(&st.world, &e).expect("Cut").params), open_feeds::of(&st.world, &e))
}

#[test]
fn a_pending_place_follows_the_part_and_an_open_feed_the_tool() {
    // What an agent gives while the page is open, and the feeds that are stored and that run then.
    for (given, want, open, runs) in [
        (json!({}), (1200.0, 300.0), BOTH, (240.0, 60.0)),
        (json!({ "feed": 333.0 }), (333.0, 300.0), OpenFeeds { feed: false, plunge_feed: true }, (333.0, 60.0)),
        (json!({ "feed": 1200.0, "plunge_feed": 300.0 }), (1200.0, 300.0), OpenFeeds::default(), (1200.0, 300.0)),
    ] {
        for tool_first in [false, true] {
            let mut st = slot();
            edit(OpType::Slot, &mut st.op_ui.params);
            assert_eq!(places(&st.op_ui.params), [(-10.0, 6.0), (20.0, 6.0)]);
            if tool_first {
                st.put_tool_in_draft("OTHER");
            }
            assert!(agent(&mut st, "turn_part", json!({ "setup": "Setup1", "deg": [0.0, 0.0, 90.0] })), "{}", *st.status);
            if given.as_object().is_some_and(|g| !g.is_empty()) {
                assert!(agent(&mut st, "edit_operation", json!({ "name": "Cut", "params": given })));
            }
            frames(&mut st, 2);
            if !tool_first {
                st.put_tool_in_draft("OTHER");
            }
            let what = format!("{given}, the tool first: {tool_first}");
            // A quarter turn: x, y is -y, x.
            let turned = vec![(-6.0, -10.0), (-6.0, 20.0)];
            assert_eq!((places(&st.op_ui.params), pair(&st.op_ui.params)), (turned.clone(), Some(runs)), "{what}: the page");
            st.apply_operation_params("Cut");
            frames(&mut st, 2);
            assert_eq!((places(&live(&st, "Cut").params), pair(&live(&st, "Cut").params)), (turned, Some(runs)), "{what}: it runs");
            assert_eq!(stored(&st), (Some(want), open), "{what}: it is stored");
            assert!(!st.has_page_edits(), "{what}");
        }
    }
}
