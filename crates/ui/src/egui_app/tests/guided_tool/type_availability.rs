//! Structural regression for loss of a mounted machine in the New tool guide.
//! Gate map: covers ui::egui_app::guided_tool, ui::egui_app::tool_settings_grid, ui::state.

use super::review_fixes::pick_type;
use super::*;
use camcraft_app::tools::ToolKind;

#[test]
fn guided_unmount_keeps_the_unavailable_type_until_explicit_replacement() {
    const NAME: &str = "Guided type recovery";
    let mut h = open();
    let fixture = machine::draft::MachineDraft::blank(machine::Kind::Waterjet);
    let mounted = machine::parse_mch(&fixture.value().to_string()).expect("waterjet parses");
    h.state_mut().state.pending.push_back(CommandKind::EditMachineApply {
        path: "guided-waterjet.mch".into(),
        machine: Box::new(mounted),
    });
    h.run_steps(3);
    click(&mut h, "Next");
    pick_type(&mut h, "Waterjet nozzle", ToolKind::Waterjet);
    let tool = &mut draft(&mut h).draft;
    tool.name = NAME.into();
    tool.diameter = 1.25;
    h.run_steps(3);
    let nozzle = draft(&mut h).draft.clone();
    assert_eq!(nozzle.rpm, 0.0);

    h.state_mut().state.pending.push_back(CommandKind::ClearMachine);
    h.run_steps(3);
    assert!(!crate::machine_modes::tool_kind_offered(
        &h.state().state.world,
        ToolKind::Waterjet,
    ));
    assert_eq!(
        h.get_by_role_and_label(Role::ComboBox, "Type")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("Waterjet nozzle")
    );
    assert_eq!(draft(&mut h).draft, nozzle);
    assert!(
        h.query_all_by_label_contains("This tool type is not available")
            .next()
            .is_some()
    );

    click(&mut h, "Next");
    click(&mut h, "Next");
    let finish_disabled = |h: &H| {
        h.get_by_role_and_label(Role::Button, "Finish")
            .accesskit_node()
            .is_disabled()
    };
    assert!(finish_disabled(&h));
    assert_eq!(draft(&mut h).draft, nozzle);

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(!finish_disabled(&h));
    assert_eq!(draft(&mut h).draft, nozzle);

    // Lose the mount while Review is open, before its queued Finish runs.
    h.state_mut()
        .state
        .pending
        .extend([CommandKind::ClearMachine, CommandKind::FinishGuidedTool]);
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, NAME).is_none());
    assert!(finish_disabled(&h));
    click(&mut h, "Back");
    click(&mut h, "Back");
    assert_eq!(draft(&mut h).draft, nozzle);

    pick_type(&mut h, "End mill", ToolKind::EndMill);
    assert_eq!(draft(&mut h).draft.rpm, 10_000.0);
    click(&mut h, "Next");
    click(&mut h, "Next");
    click(&mut h, "Finish");
    let world = &h.state().state.world;
    let entity = model::find_by_name(world, NAME).expect("added tool");
    assert_eq!(
        model::tool_of(world, &entity).expect("definition").kind,
        ToolKind::EndMill
    );
}
