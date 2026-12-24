//! Gate map: covers ui::egui_app::issues_card and ui::egui_app::layout::visible_rows.
//! Provenance: keyboard traversal of CamCraft's grouped warning actions.

use super::{Fix, IssueRow, Level, State, causes::Group, draw_row, say::Say};
use crate::egui_app::test_harness::Harness;
use egui::{Key, Modifiers, ScrollArea, vec2};
use egui_kittest::kittest::Queryable;

#[test]
fn visible_rows_tab_reaches_every_show_move_in_both_directions() {
    let groups = (0..25).map(|i| Group {
        sentence: format!("Warning {i}"),
        remedy: "".into(),
        field: None,
        count: 1,
        first: i + 10,
        stops: false,
        kind: "warning",
        at: vec![i + 10],
        more: String::new(),
    }).collect::<Vec<_>>();
    let row = IssueRow {
        level: Level::Review,
        cause: "Check Drill1".into(),
        op: Some("Drill1".into()),
        fix: Fix::Open("Drill1".into()),
        say: Say { groups: groups.into(), ..Say::default() },
    };
    let mut h = Harness::builder().with_size(vec2(640.0, 275.0)).build_ui_state(
        move |ui, (state, asked): &mut (State, Option<Fix>)| {
            ScrollArea::vertical().animated(false).show(ui, |ui| {
                let key = ui.make_persistent_id(("issue-row-open", row.key().as_str()));
                ui.data_mut(|d| d.insert_temp(key, true));
                draw_row(ui, state, &row, asked);
            });
        },
        (State::new(), None),
    );
    h.run_steps(3);
    h.get_by_label("Copy the operation name").focus();
    h.run_steps(2);
    for i in (0..25).chain((0..24).rev()) {
        let reverse = h.state().1.as_ref().is_some_and(|f| matches!(f, Fix::ShowMove(_, n) if *n > i + 10));
        h.state_mut().1 = None;
        h.key_press_modifiers(if reverse { Modifiers::SHIFT } else { Modifiers::NONE }, Key::Tab);
        h.run_steps(3);
        h.key_press(Key::Enter);
        h.run_steps(2);
        assert_eq!(h.state().1, Some(Fix::ShowMove("Drill1".into(), i + 10)), "group {i}");
    }
}
