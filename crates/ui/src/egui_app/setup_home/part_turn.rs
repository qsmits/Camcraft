//! Owner test 22 Dec (10): the part's turn about Z belongs before the vise.
//! The Stock group of the Setup page shows "Part turned 0° / 90° / 180° /
//! 270°" (kit segmented), usable before any workholding exists. A choice
//! turns the part (and the stock that follows it) about its centre from
//! where it stands to the chosen quarter, and a vise of the setup closes
//! on it again: one undoable `TurnPart`. A part that is also tilted, or
//! turned by another angle, shows its turn in words and no choice.
//! "Flip part" stands under it: a second setup starts with turning the part
//! over (flow v2 4.1). Over X or Y turns the part by 180° about its centre from
//! where it lies: the same part alignment as under Work zero > Advanced.
//! Provenance: our own UI over this repo's part turn; turning a part to
//! suit the vise is public shop practice.

use egui::Ui;

use camcraft_app::commands::vise_turn_place::part_lies;
use camcraft_app::setup_turn::TurnPivot;

use crate::state::{CommandKind, State};

use super::super::layout::{Look, Seg, button, grammar, kit_segments, prop_row};

/// The row's label.
pub(in crate::egui_app) const PART_TURNED: &str = "Part turned";

/// The label of the flip row.
pub(in crate::egui_app) const FLIP: &str = "Flip part";
/// Its two buttons: the words, the accessible name, and the turn.
const FLIPS: [(&str, &str, [f64; 3]); 2] = [("Over X", "Flip over X", [180.0, 0.0, 0.0]), ("Over Y", "Flip over Y", [0.0, 180.0, 0.0])];
/// What the row says of a part that lies on its top.
const UPSIDE_DOWN: &str = "The part lies upside down";

/// The two rows in the Stock group of `setup`.
pub(super) fn row(ui: &mut Ui, state: &mut State, setup: &str) {
    turn_row(ui, state, setup);
    let down = part_lies(&state.world, setup).is_some_and(|(down, _)| down);
    let mut by = None;
    prop_row(ui, FLIP, |ui| {
        ui.horizontal(|ui| {
            for (label, name, angles) in FLIPS {
                let r = button(ui, label).on_hover_text(format!("{name}: turns the part by 180\u{b0} about its centre, from where it lies."));
                r.ctx.accesskit_node_builder(r.id, |b| b.set_label(name));
                if r.clicked() {
                    by = Some(angles);
                }
            }
        });
    });
    // On its own line: beside the buttons it ran out of the card.
    if down {
        grammar::result(ui, UPSIDE_DOWN);
    }
    if let Some(angles) = by {
        state.pending.push_back(CommandKind::TurnPart { setup: setup.to_owned(), angles, pivot: TurnPivot::PartCentre });
    }
}

fn turn_row(ui: &mut Ui, state: &mut State, setup: &str) {
    let Some((_, now)) = part_lies(&state.world, setup) else {
        let words = camcraft_app::setup_align::describe(camcraft_app::setup_align::stored(&state.world, setup));
        prop_row(ui, PART_TURNED, |ui| ui.label(words));
        return;
    };
    let mut want = now;
    let opts = [Seg::new(0u16, "0°"), Seg::new(90, "90°"), Seg::new(180, "180°"), Seg::new(270, "270°")];
    let changed = prop_row(ui, PART_TURNED, |ui| kit_segments(ui, PART_TURNED, &mut want, &opts, Look::Inline));
    if changed && want != now {
        let by = f64::from((want + 360 - now) % 360);
        let by = if by > 180.0 { by - 360.0 } else { by };
        state.pending.push_back(CommandKind::TurnPart { setup: setup.to_owned(), angles: [0.0, 0.0, by], pivot: TurnPivot::PartCentre });
    }
}

#[cfg(test)]
mod tests {
    use egui::Vec2;
    use egui_kittest::kittest::Queryable;

    use camcraft_app::commands::vise_turn_place::part_turn;
    use camcraft_app::commands::{CreateSetup, ImportModel, SetStock};
    use camcraft_app::geometry::{Point3, cube};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;

    use crate::egui_app::test_harness::Harness;
    use crate::state::State;

    /// Owner test 10: the turn is chosen in the Stock group before any vise;
    /// 90° then 270° turn the part from where it stands, each one undo step.
    #[test]
    fn the_stock_group_turns_the_part_before_any_vise() {
        let mut state = State::new();
        let w = &state.world;
        state.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(100.0, 180.0, 30.0))));
        state.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
        state.history.execute(w, SetStock::new(w, StockShape::Box { dx: 100.0, dy: 180.0, dz: 30.0 }, Location::default()).expect("stock"));
        let mut h = Harness::builder().with_size(Vec2::new(600.0, 200.0)).build_ui_state(
            |ui, st: &mut State| {
                st.drain_actions();
                super::row(ui, st, "Setup1");
            },
            state,
        );
        h.run();
        assert!(h.query_by_label(super::PART_TURNED).is_some() || h.query_by_label("0°").is_some(), "the row is drawn");
        h.get_by_label("90°").click();
        h.run_steps(3);
        assert_eq!(part_turn(&h.state().world, "Setup1"), Some(90));
        h.get_by_label("270°").click();
        h.run_steps(3);
        assert_eq!(part_turn(&h.state().world, "Setup1"), Some(270), "from 90 a turn of -180 lands at 270");
        let st = h.state_mut();
        assert!(st.history.undo(&st.world), "one undo step");
        assert_eq!(part_turn(&st.world, "Setup1"), Some(90));
    }

    /// Flow v2 4.1: the part is turned over in the Stock group by a click, in
    /// one undo step, and it can still be turned in quarters then.
    #[test]
    fn the_stock_group_flips_the_part_and_turns_it_then() {
        use camcraft_app::commands::vise_turn_place::part_lies;
        let mut state = State::new();
        let w = &state.world;
        state.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(100.0, 60.0, 30.0))));
        state.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
        let draw = |ui: &mut egui::Ui, st: &mut State| {
            st.drain_actions();
            super::row(ui, st, "Setup1");
        };
        let mut h = Harness::builder().with_size(Vec2::new(600.0, 200.0)).build_ui_state(draw, state);
        h.run();
        assert_eq!(part_lies(&h.state().world, "Setup1"), Some((false, 0)));
        assert!(h.query_by_label(super::UPSIDE_DOWN).is_none());
        let width = |h: &Harness<'_, State>| h.get_by_label("Flip over Y").rect().right();
        let before = width(&h);
        for (button, lies) in [("Flip over X", (true, 0)), ("90\u{b0}", (true, 90)), ("Flip over Y", (false, 90))] {
            h.get_by_label(button).click();
            h.run_steps(3);
            assert_eq!(part_lies(&h.state().world, "Setup1"), Some(lies), "after {button}");
            assert_eq!(h.query_by_label_contains(super::UPSIDE_DOWN).is_some(), lies.0, "after {button}");
            assert!((width(&h) - before).abs() < 0.5, "the row keeps its place");
            if let Some(words) = h.query_by_label_contains(super::UPSIDE_DOWN) {
                assert!(words.rect().top() >= h.get_by_label("Flip over Y").rect().bottom(), "the words stand under the buttons");
            }
        }
        let st = h.state_mut();
        for want in [(true, 90), (true, 0), (false, 0)] {
            assert!(st.history.undo(&st.world), "each click is one undo step");
            assert_eq!(part_lies(&st.world, "Setup1"), Some(want));
        }
        let turn = camcraft_app::commands::AlignPartToSetup::angles(&st.world, "Setup1", camcraft_app::setup_align::AlignPreset::FlipX.angles()).expect("preset");
        st.history.execute(&st.world, turn);
        assert_eq!(part_lies(&st.world, "Setup1"), Some((true, 0)), "the preset of Part alignment is the same turn");
    }
}
