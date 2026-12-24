//! Protected picks for the Boundary group, from the Do not touch draft editor.
use super::*;

pub(super) fn do_not_touch_ui(ui: &mut Ui, state: &mut State, u: units::Unit, acts: &mut Vec<Act>) {
    ui.separator();
    list_row(ui, RichText::new("Do not touch").strong());
    if let Some(why) = operation::do_not_touch_unsupported(state.op_ui.params.kind()) {
        if state.boundary_pick == Some(BoundaryPick::DoNotTouch) {
            state.boundary_pick = None;
        }
        list_row(ui, RichText::new(why).small().weak());
        return;
    }
    // Keep both pick actions together on a narrow card.
    ui.horizontal(|ui| {
        let clearance = list_row(ui, "Clearance");
        named_by(ui, clearance.id, |ui| num(ui, u, &mut state.op_ui.area.do_not_touch.clearance));
        if state.op_ui.area.do_not_touch.clearance < 0.0 || !state.op_ui.area.do_not_touch.clearance.is_finite() {
            state.op_ui.area.do_not_touch.clearance = 0.0;
        }
    });
    ui.horizontal(|ui| {
        let picking = state.boundary_pick == Some(BoundaryPick::DoNotTouch);
        let label = if picking { "Picking…" } else { "Pick protected" };
        if ui
            .selectable_label(picking, label)
            .on_hover_text("click faces or edges in the viewport to keep the full tool (flutes, shank, holder) clear")
            .clicked()
        {
            acts.push(Act::Pick(if picking { None } else { Some(BoundaryPick::DoNotTouch) }));
        }
        if pick_list::clear(ui, state.op_ui.area.do_not_touch.picks.len(), "Remove all protected picks") {
            acts.push(Act::ClearProtected);
        }
    });
    let picks = &state.op_ui.area.do_not_touch.picks;
    if picks.is_empty() {
        list_row(ui, RichText::new("None - pick faces or edges the tool assembly must never touch.").small().weak());
    } else if pick_list::expanded(ui, &state.op_ui.name, picks.len(), "protected picks") {
        pick_list::rows(ui, "protected", picks.len(), |ui, range| {
            for i in range {
                let pick = &picks[i];
                let row = ui.horizontal(|ui| {
                    if small_button(ui, "×").on_hover_text("remove from Do not touch").clicked() {
                        acts.push(Act::RemoveDoNotTouch(i));
                    }
                    super::super::layout::list_row_truncated(ui, operation::describe_sel(pick));
                });
                if row.response.hovered() {
                    state.geo_hover = Some(pick.clone());
                }
            }
        });
    }
    let src = model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::operation_of(&state.world, &e))
        .map(|op| op.src);
    if let Some(why) = operation::avoid_overlap_issue(&state.world, picks, src.as_ref(), &state.op_ui.area) {
        ui.colored_label(text_inks(ui, &state.session_prefs).warn, why);
    }
}
