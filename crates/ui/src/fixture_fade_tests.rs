//! The fixtures fade while an operation is selected (flow walk 4).
//! Provenance: our own tests over our own scene.

use egui_kittest::kittest::Queryable;

use super::FADED_CLASS;
use crate::egui_app::test_harness::Harness;
use crate::egui_app::world;
use crate::state::{CommandKind, State};

/// A seeded demo document (stock, one selected Contour) with the built-in
/// vise placed through its dialog.
pub(crate) fn with_vise() -> State {
    let mut state = State::new();
    world::seed(&mut state);
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    let mut h = Harness::builder().with_size(egui::Vec2::new(900.0, 1000.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            crate::egui_app::fixture_library_dialog::window(ui.ctx(), st);
        },
        state,
    );
    h.run();
    h.run();
    h.get_by_label("Place").click();
    h.run();
    h.run();
    std::mem::take(h.state_mut())
}

fn vise_part(state: &State) -> Option<crate::viewport::GpuPart> {
    let scene = world::collect(state);
    let names: Vec<String> = camcraft_app::model::model_entities(&state.world).into_iter().map(|(n, _)| n).collect();
    let at = names.iter().position(|n| n.starts_with("Vise"))?;
    scene.parts.into_iter().nth(at)
}

#[test]
fn with_an_operation_selected_the_vise_is_drawn_faded_and_translucent() {
    let state = with_vise();
    assert!(crate::stock_as_left::operation(&state).is_some(), "the demo's operation is selected");
    let part = vise_part(&state).expect("the vise part");
    assert!(part.stock, "the vise draws in the translucent pass");
    assert!(!part.verts.is_empty() && part.classes.iter().all(|c| *c == FADED_CLASS));
    assert!(crate::viewport::is_overlay(&part), "after the stock, never replaced by the traced stock");
}

#[test]
fn with_nothing_selected_the_vise_stays_opaque() {
    let mut state = with_vise();
    state.pending.push_back(CommandKind::Select(None));
    state.settle();
    state.ui_target = crate::state::UiTarget::None;
    assert!(crate::stock_as_left::operation(&state).is_none(), "no operation selected");
    let part = vise_part(&state).expect("the vise part");
    assert!(!part.stock && part.classes.is_empty(), "an opaque model part");
}
