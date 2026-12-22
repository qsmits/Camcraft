//! Owner test 22 Dec (10): the part's turn about Z belongs before the vise.
//! The Stock group of the Setup page shows "Part turned 0° / 90° / 180° /
//! 270°" (kit segmented), usable before any workholding exists. A choice
//! turns the part (and the stock that follows it) about its centre from
//! where it stands to the chosen quarter, and a vise of the setup closes
//! on it again: one undoable `TurnPart`. A part that is also tilted, or
//! turned by another angle, shows its turn in words and no choice.
//! Provenance: our own UI over this repo's part turn; turning a part to
//! suit the vise is public shop practice.

use egui::Ui;

use camcraft_app::commands::vise_turn_place::part_turn;
use camcraft_app::setup_turn::TurnPivot;

use crate::state::{CommandKind, State};

use super::super::layout::{Look, Seg, kit_segments, prop_row};

/// The row's label.
pub(in crate::egui_app) const PART_TURNED: &str = "Part turned";

/// The row in the Stock group of `setup`.
pub(super) fn row(ui: &mut Ui, state: &mut State, setup: &str) {
    let Some(now) = part_turn(&state.world, setup) else {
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
}
