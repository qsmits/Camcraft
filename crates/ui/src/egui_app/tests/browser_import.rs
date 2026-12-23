//! Model import in the Browser and viewport. Provenance: CamCraft shell gestures.
//! Gate map: covers ui::egui_app::browser_pane, ui::egui_app::shell.

use super::*;
use crate::egui_app::browser_tree::BrowserSection::Models;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

const IMPORT: &str = "Import model…";

fn plus_label() -> String {
    format!("{IMPORT} ({})", crate::shortcut_keys::chord("I"))
}

fn add_model(st: &mut State) {
    use camcraft_app::commands::ImportModel;
    use camcraft_app::geometry::{Point3, cube};
    let part = cube(Point3::ZERO, Point3::new(50.0, 40.0, 18.0));
    st.history.execute(&st.world, ImportModel::from_mesh("Bracket", part));
}

fn document(populated: bool, narrow: bool) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::fresh();
    if populated {
        add_model(&mut sh.state);
        sh.state.doc_version += 1;
        sh.state.pending.push_back(CommandKind::FrameAll);
        sh.state.drain_actions();
    }
    theme_set(&mut sh.state.session_prefs, &ThemeRef::Dark);
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame_undrained, sh);
    if narrow {
        h.state_mut().dock.set_width(&Tab::Browser, 160.0);
    }
    h.run_steps(5);
    h
}

#[test]
#[ignore = "manual capture of the three import controls"]
fn capture_import_controls() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let mut h = document(false, false);
    h.render().expect("shell").save("import-1.png").expect("save");
    for (name, narrow) in [("import-2.png", false), ("import-3.png", true)] {
        let mut h = document(true, narrow);
        std::fs::write(name, super::guide_images::paint_and_capture(&mut h)).expect("save");
    }
}

fn dialogs(h: &Harness<'static, ShellUi>) -> usize {
    h.state().state.pending.iter().filter(|cmd| matches!(cmd, CommandKind::OpenModelDialog)).count()
}

fn click_empty_import(h: &mut Harness<'static, ShellUi>, tab: Tab) {
    let area = h.state().dock.rect_of(&tab).expect("live layout");
    h.query_all_by_role_and_label(Role::Button, IMPORT)
        .find(|button| area.contains(button.rect().center()))
        .expect("named import button in the requested pane")
        .click();
    h.run_steps(3);
    assert_eq!(dialogs(h), 1);
}

#[test]
fn empty_models_has_an_import_row_even_when_folded() {
    let mut h = document(false, false);
    h.state_mut().state.set_section_open(Models, false);
    h.run_steps(3);
    click_empty_import(&mut h, Tab::Browser);
}

#[test]
fn empty_view_opens_the_same_picker() {
    let mut h = document(false, false);
    click_empty_import(&mut h, Tab::Viewport);
}

#[test]
fn plus_imports_independently_of_the_heading_fold() {
    let mut h = document(true, false);
    assert!(h.query_by_role_and_label(Role::Button, IMPORT).is_none(), "no empty view button");
    for open in [true, false] {
        assert_eq!(h.state().state.section_open(Models), open);
        h.get_by_label(&plus_label()).click();
        h.run_steps(3);
        assert_eq!(dialogs(&h), 1);
        assert_eq!(h.state().state.section_open(Models), open);
        h.state_mut().state.pending.clear();
        h.get_by_label("Browser: MODELS").click();
        h.run_steps(3);
        assert_eq!(dialogs(&h), 0);
        assert_ne!(h.state().state.section_open(Models), open);
    }
}

#[test]
fn layout_models_action_stays_in_the_browser_at_default_and_minimum_width() {
    for narrow in [false, true] {
        let h = document(true, narrow);
        let card = h.state().dock.rect_of(&Tab::Browser).expect("Browser card");
        let plus = h.get_by_label(&plus_label()).rect();
        let heading = h.get_by_label("Browser: MODELS").rect();
        assert!(card.contains_rect(plus), "{plus:?} inside {card:?}");
        assert!(heading.y_range().contains(plus.center().y));
        assert!(plus.left() > card.center().x);
    }
}

#[test]
fn still_frames_reuse_model_presence_and_a_landing_refreshes_it() {
    let mut h = document(false, false);
    let count = h.state().state.model_presence_builds();
    h.run_steps(3);
    assert_eq!(h.state().state.model_presence_builds(), count);
    // Keep the document version unchanged. The model revision alone must invalidate.
    add_model(&mut h.state_mut().state);
    h.run_steps(3);
    assert_eq!(h.state().state.model_presence_builds(), count + 1);
    assert!(h.query_by_label(&plus_label()).is_some());
}

#[test]
fn the_running_import_disables_each_button_like_the_menu() {
    for populated in [false, true] {
        let mut h = document(populated, false);
        let (_tx, rx) = std::sync::mpsc::channel();
        h.state_mut().state.import_with_for_test("next.step".into(), rx);
        h.run_steps(3);
        assert_eq!(panes::disabled_reason(Cmd::Model, &h.state().state), Some("Import in progress"));
        let name = if populated { plus_label() } else { IMPORT.into() };
        let buttons = h.query_all_by_label(&name).collect::<Vec<_>>();
        assert_eq!(buttons.len(), if populated { 1 } else { 2 });
        for button in buttons {
            assert!(button.accesskit_node().is_disabled());
        }
    }
}

#[test]
fn tab_can_return_to_every_import_button() {
    for populated in [false, true] {
        let mut h = document(populated, false);
        let name = if populated { plus_label() } else { IMPORT.into() };
        let count = if populated { 1 } else { 2 };
        for i in 0..count {
            h.query_all_by_label(&name).nth(i).expect("named action").focus();
            h.run_steps(2);
            h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
            h.run_steps(2);
            assert!(!h.query_all_by_label(&name).nth(i).expect("action").is_focused());
            h.key_press(Key::Tab);
            h.run_steps(2);
            assert!(h.query_all_by_label(&name).nth(i).expect("action").is_focused(), "{name} #{i}");
        }
    }
}

#[test]
fn layout_empty_view_import_clears_the_setup_notice() {
    let h = document(false, false);
    let view = h.state().dock.rect_of(&Tab::Viewport).expect("viewport");
    let button = h.query_all_by_role_and_label(Role::Button, IMPORT)
        .map(|node| node.rect())
        .find(|rect| view.contains_rect(*rect))
        .expect("viewport action");
    let painted = super::structural::painted(&h);
    let note = painted.iter().find(|(s, _)| s == "STEP, STL or OBJ, or drop the file here").expect("format hint").1;
    let covered = |at| super::super::view_notices::covers(&h.ctx, at);
    assert!(painted.iter().any(|(s, pos)| s.contains("Setup1") && covered(*pos)), "startup notice showing");
    assert!(!covered(button.right_bottom()), "the notice leaves the button clear");
    let note_right = egui::pos2(2.0 * button.center().x - note.x, note.y);
    assert!(!covered(note_right), "the notice leaves the drop hint clear");
}
