//! #6570: the hover words of the primary action in the Machines window.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window and ui::egui_app::machines_pane.

use super::*;
use crate::shortcut_keys::chord;

/// The words that the last frame painted.
fn painted(h: &H) -> Vec<String> {
    let (mut texts, mut todo) = (Vec::new(), h.output().shapes.iter().map(|s| s.shape.clone()).collect::<Vec<_>>());
    while let Some(s) = todo.pop() {
        match s {
            egui::Shape::Vec(v) => todo.extend(v),
            egui::Shape::Text(t) => texts.push(t.galley.text().to_owned()),
            _ => {}
        }
    }
    texts
}

/// Hover the button `label` and read whether `words` show.
fn hover_shows(h: &mut H, label: &str, words: &str) {
    let at = h.get_by_role_and_label(Role::Button, label).rect().center();
    h.input_mut().events.push(Event::PointerMoved(at + Vec2::new(3.0, 0.0)));
    h.run_steps(2);
    h.input_mut().events.push(Event::PointerMoved(at));
    h.run_steps(90);
    let texts = painted(h);
    assert!(texts.iter().any(|t| t == words), "{label}: {words:?} not in the hover");
    h.input_mut().events.push(Event::PointerMoved(egui::pos2(2.0, 2.0)));
    h.run_steps(30);
    let texts = painted(h);
    assert!(!words.starts_with("Make") || !texts.iter().any(|t| t == words), "{words:?} shows on the hover only (a reason stands beside the button too)");
}

/// The primary action says on hover why it is shut, or that an undo takes it
/// back.
#[test]
fn the_primary_action_says_its_reason_or_its_undo_on_hover() {
    let undo = format!("Make this the setup's machine ({} undoes it)", chord("Z"));
    {
        let mut h = library_page();
        open_groups(&mut h);
        let done = h.state().state.history.done_len();
        hover_shows(&mut h, "Use for Setup1", library::PICK_FIRST);
        click_machine(&mut h, "Lathe");
        hover_shows(&mut h, "Use for Setup1", &undo);
        // The hover layer does not take the click.
        let at = h.get_by_role_and_label(Role::Button, "Use for Setup1").rect().center();
        click_steps(&mut h, at);
        h.get_by_label("Change").click(); // D31: the seed's operation does not fit a lathe
        h.run_steps(3);
        assert_eq!(mounted(&h), camcraft_app::posting::builtin_path("Lathe"), "the window");
        assert!(h.state().state.machines_pane.window.is_none(), "the machine is set: the window closes");
        to_library(&mut h);
        hover_shows(&mut h, "Use for Setup1", "Setup1 uses this machine");
        click_steps(&mut h, at);
        assert_eq!(h.state().state.history.done_len(), done + 1, "one mount, and a shut button takes no click");
    }
}

/// Flow v2 slice 41: while a draft has the detail's place, the footer is the
/// editor's (Save machine, Save machine as..., Close editor). "Use for" comes
/// back with the detail card, with the reason that shuts it.
#[test]
fn the_footer_is_the_editors_while_a_draft_is_open() {
    let mut h = library_at(Vec2::new(1280.0, 720.0), None);
    open_groups(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(3);
    click_machine(&mut h, "Lathe");
    act(&mut h, "Duplicate");
    for label in ["Save machine", "Save machine as...", "Close editor"] {
        assert_eq!(h.query_all_by_role_and_label(Role::Button, label).count(), 1, "{label} stands once");
    }
    assert!(h.query_by_role_and_label(Role::Button, "Use for Setup1").is_none());
    act(&mut h, "Close editor");
    if h.query_by_label("Discard edits").is_some() {
        act(&mut h, "Discard edits");
    }
    assert!(h.state().state.machines_pane.editor.is_none(), "it closes");
    assert!(off(&h, "Use for Setup1"));
    h.get_by_label("Setup1 uses this machine");
}

/// The detail card names where the machine comes from: shipped, or a file.
#[test]
fn the_detail_names_the_source() {
    let mut h = library_page();
    click_machine(&mut h, "Haas DM-1");
    h.get_by_label("built-in");
}
