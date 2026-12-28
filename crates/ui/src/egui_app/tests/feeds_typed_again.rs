//! #9636: each page of a kind that can have an open feed takes the shown number, typed again, as a
//! given one: its feed, its plunge feed and the two feeds per tooth. The operation graph too.
//! Structural only: no golden PNG.
//! Provenance: our own shell harness tests over the app's feed rule.

use camcraft_app::commands::{AddTool, FaceToSize, FaceToSizeSpec};
use camcraft_app::open_feeds::{self, OpenFeeds, pair, put};
use camcraft_app::operation::{KindInfo, seed_params};
use camcraft_app::tools::Tool;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::egui_app::op_tabs::{SEC_FEEDS, adv};
use crate::state::State;

type Page = Harness<'static, State>;

/// A document with an open face to size on a mill of S2500 F400: it runs F400 and F100, and stores
/// 1200 and 300. The feeds per tooth are 0.040 and 0.010.
fn document() -> State {
    let mut st = State::new();
    let mill = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    let mill = Tool { rpm: 2500.0, feed: 400.0, cutting: Vec::new(), ..mill };
    st.history.execute(&st.world, AddTool::new(&st.world, "MILL", mill).expect("tool"));
    let spec = FaceToSizeSpec::new(Some("F".into()), "MILL".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, None, None);
    st.history.execute(&st.world, FaceToSize::new(&st.world, &spec).expect("face"));
    st.doc_version += 1;
    st.pending.push_back(CommandKind::Select(Some("F".into())));
    st.ui_target = UiTarget::Operation("F".into());
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!((st.op_ui.name.as_str(), pair(&st.op_ui.params)), ("F", Some((400.0, 100.0))));
    st
}

/// The feed rows of the page over the draft of `st`, as the page draws them.
fn feeds_group(st: State) -> Page {
    let mut h = Harness::builder().with_size(egui::Vec2::new(700.0, 2400.0)).build_ui_state(
        |ui, st: &mut State| {
            crate::egui_app::params_page::params_fields(ui, st, SEC_FEEDS);
            crate::egui_app::params_page::params_fields(ui, st, adv(SEC_FEEDS));
            if matches!(st.op_ui.params, OpParams::Face { .. }) {
                crate::egui_app::feeds_page::cutting_group(ui, st, "F");
            }
            crate::egui_app::feeds_page::take_typed_feed(ui, st);
        },
        st,
    );
    h.run_steps(3);
    h
}

fn type_in(h: &mut Page, label: &str, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, label).click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    h.get_by_role_and_label(Role::SpinButton, label).type_text(text);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

#[test]
fn each_page_takes_the_shown_number_as_a_given_feed() {
    let open = OpenFeeds { feed: true, plunge_feed: true };
    let mut kinds = 0;
    let mut wrong = Vec::new();
    for (i, kind) in KindInfo::ALL.iter().enumerate() {
        let mut params = seed_params(i);
        if pair(&params).is_none() {
            continue;
        }
        kinds += 1;
        put(&mut params, (1200.0, 300.0));
        for (labels, text, want) in [
            (["Feed", "Cutting feed"], "400", ((400.0, 300.0), OpenFeeds { feed: false, plunge_feed: true })),
            (["Plunge feed", "Plunge feed"], "100", ((1200.0, 100.0), OpenFeeds { feed: true, plunge_feed: false })),
        ] {
            let mut st = document();
            (st.op_ui.params, st.op_ui.open, st.op_ui.shown) = (params.clone(), open, None);
            st.show_running_feeds();
            assert_eq!(pair(&st.op_ui.params), Some((400.0, 100.0)));
            let mut h = feeds_group(st);
            let Some(label) = labels.into_iter().find(|l| h.query_by_role_and_label(Role::SpinButton, l).is_some()) else {
                wrong.push(format!("{}: no field {labels:?}", kind.label));
                continue;
            };
            let untouched = h.state().op_ui.to_store();
            if (pair(&untouched.0), untouched.1) != (Some((1200.0, 300.0)), open) {
                wrong.push(format!("{}: drawn only, {untouched:?}", kind.label));
            }
            type_in(&mut h, label, text);
            let (stored, left) = h.state().op_ui.to_store();
            if (pair(&stored), left) != (Some(want.0), want.1) {
                wrong.push(format!("{} {label}: {:?} {left:?}", kind.label, pair(&stored)));
            }
        }
    }
    assert!(wrong.is_empty() && kinds > 20, "{kinds} kinds: {wrong:#?}");
}

#[test]
fn a_feed_per_tooth_typed_again_gives_its_feed() {
    for (label, text, want) in [("Feed per tooth (fz)", "0.040", (400.0, 300.0)), ("Plunge fz", "0.010", (1200.0, 100.0))] {
        let mut h = feeds_group(document());
        type_in(&mut h, label, text);
        let (stored, left) = h.state().op_ui.to_store();
        assert_eq!(pair(&stored), Some(want), "{label}");
        assert_eq!(left, OpenFeeds { feed: label != "Feed per tooth (fz)", plunge_feed: label != "Plunge fz" }, "{label}");
    }
}

/// The text of a rounded number is what the user typed, not the number behind it.
#[test]
fn a_rounded_text_gives_its_own_number() {
    let mut st = document();
    let e = model::find_by_name(&st.world, "MILL").expect("tool");
    let tool = Tool { feed: 404.8, ..model::tool_of(&st.world, &e).expect("tool") };
    st.history.execute(&st.world, camcraft_app::commands::ChangeTool::new(&st.world, "MILL", tool).expect("edit"));
    st.doc_version += 1;
    st.sync_ops_ui();
    let mut h = feeds_group(st);
    type_in(&mut h, "Feed per tooth (fz)", "0.040");
    assert_eq!(pair(&h.state().op_ui.to_store().0), Some((400.0, 300.0)), "0.040 is F400, and F404.8 ran");
}

/// The graph knows its port: that feed is given, with the number that runs, the stored one or
/// another one. The other feed keeps its mark, and so does each feed under an edit beside them.
#[test]
fn the_operation_graph_gives_the_feed_of_its_port() {
    let port = |feed, plunge_feed| OpenFeeds { feed, plunge_feed };
    for (number, given, want, left) in [
        ((400.0, 100.0), port(true, false), (400.0, 300.0), port(false, true)),
        ((1200.0, 100.0), port(true, false), (1200.0, 300.0), port(false, true)),
        ((400.0, 300.0), port(false, true), (1200.0, 300.0), port(true, false)),
        ((400.0, 100.0), port(false, false), (1200.0, 300.0), port(true, true)),
    ] {
        let mut st = document();
        let e = model::find_by_name(&st.world, "F").expect("F");
        let mut params = model::operation_of(&st.world, &e).expect("F").params;
        put(&mut params, number);
        let command = st.graph_edit("F".into(), params, open_feeds::of(&st.world, &e), given);
        st.pending.push_back(command);
        st.drain_actions();
        let stored = model::stored_operation_of(&st.world, &e).expect("F").params;
        assert_eq!((pair(&stored), open_feeds::of(&st.world, &e)), (Some(want), left), "{number:?} {given:?}");
    }
}
