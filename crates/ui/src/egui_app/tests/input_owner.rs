//! Input ownership over the actual shell, including inactive document pages.
//! Gate map: covers ui::egui_app::panes, ui::egui_app::shell and ui::egui_app::kit_window.
//! Provenance: CamCraft's keyboard policy, tested with egui_kittest.

use super::*;
use panes::input_owner::{Owner, owner};

type WindowCase = (&'static str, fn(&mut State));

/// The documented bindings. A new key or alias needs an explicit decision.
#[test]
fn no_shortcut_without_a_policy() {
    let keys: Vec<_> = panes::TABLE.iter().flat_map(|r| r.keys().map(move |k| (r.cmd, k.key))).collect();
    assert_eq!(keys, [
        (Cmd::New, Key::N), (Cmd::Model, Key::I), (Cmd::Project, Key::O),
        (Cmd::Save, Key::S), (Cmd::SaveAs, Key::S), (Cmd::Post, Key::P), (Cmd::Quit, Key::Q),
        (Cmd::Undo, Key::Z), (Cmd::Redo, Key::Y), (Cmd::Redo, Key::Z),
        (Cmd::Run, Key::G), (Cmd::Copy, Key::C), (Cmd::Paste, Key::V),
        (Cmd::Delete, Key::Delete), (Cmd::Delete, Key::Backspace), (Cmd::Frame, Key::F),
        (Cmd::Simulate, Key::M), (Cmd::Projection, Key::P), (Cmd::Measure, Key::I),
    ]);
    use panes::tree_keys::{KEYS, TreeKey};
    assert_eq!(KEYS.map(|(verb, k)| (verb, k.key)), [
        (TreeKey::Rename, Key::F2), (TreeKey::Duplicate, Key::D),
        (TreeKey::Up, Key::ArrowUp), (TreeKey::Down, Key::ArrowDown),
    ]);
}

fn press(h: &mut H, k: panes::table::Shortcut) {
    let mut m = Modifiers::NONE;
    if k.command == Some(true) { m |= Modifiers::COMMAND; }
    if k.alt == Some(true) { m |= Modifiers::ALT; }
    if k.shift == Some(true) { m |= Modifiers::SHIFT; }
    let events = &mut h.input_mut().events;
    events.push(Event::ModifiersChanged(m));
    for pressed in [true, false] {
        events.push(Event::Key { key: k.key, physical_key: None, pressed, repeat: false, modifiers: m });
    }
    h.step();
}

/// File shortcuts may request native dialogs. Use the real shell without a
/// queue drain, so we can inspect requests without opening any native picker.
fn shell() -> H {
    let mut sh = ShellUi::seeded();
    sh.state.post_pane.user_dir = Some(None);
    sh.state.pending.push_back(CommandKind::Select(Some("Contour1".into())));
    sh.state.drain_actions();
    Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame_undrained, sh)
}

fn check(h: &mut H, expected: Owner) {
    h.run_steps(3);
    let st = &h.state().state;
    let before = (st.pane_target(), st.selected_names(), st.cam.projection, st.history.done_len());
    for r in panes::TABLE {
        for k in r.keys() {
            let actual = owner(&h.ctx, &h.state().state);
            assert_eq!(actual, expected, "owner before {k:?}");
            let global = matches!(r.cmd, Cmd::Save | Cmd::Quit);
            assert_eq!(actual.allows(r.cmd), global, "{actual:?} {k:?}");
            h.state_mut().state.pending.clear();
            press(h, k);
            let st = &h.state().state;
            let queued = &st.pending;
            match r.cmd {
                Cmd::Save => assert!(queued.iter().any(|c| matches!(c, CommandKind::SaveProjectDialog)), "{actual:?} Save"),
                Cmd::Quit => assert!(queued.iter().any(|c| matches!(c, CommandKind::Quit)), "{actual:?} Quit"),
                _ => assert!(queued.is_empty(), "{actual:?} {k:?} reached the document: {queued:?}"),
            }
            assert_eq!((st.pane_target(), st.selected_names(), st.cam.projection, st.history.done_len()), before, "{actual:?} {k:?}");
            assert!(st.sim.is_none() && !st.ribbon_view.search_open, "{actual:?} {k:?}");
        }
    }
    for (_, k) in panes::tree_keys::KEYS {
        h.state_mut().state.pending.clear();
        press(h, k);
        let st = &h.state().state;
        assert!(st.pending.is_empty() && st.rename_draft.is_none(), "{expected:?} {k:?}");
    }
}

#[test]
fn every_shortcut_in_each_library_and_editor() {
    let windows: [WindowCase; 5] = [
        ("tool-library", State::open_tool_library),
        ("tool-library", |s| s.open_tool_in_library("EM-0600-4FL")),
        ("workholding-window", |s| s.open_workholding_library(String::new())),
        ("machines-window", |s| s.open_machines_library("")),
        ("post-window", |s| s.open_post_library("")),
    ];
    for (id, show) in windows {
        let mut h = shell();
        show(&mut h.state_mut().state);
        check(&mut h, Owner::Window(egui::Id::unique(id)));
    }
}

#[test]
fn every_shortcut_in_dialogs_settings_and_post() {
    let windows: [WindowCase; 8] = [
        ("settings-window", crate::egui_app::settings_window::open),
        ("post-dialog", |s| s.open_post_window("")),
        ("help-tips", |s| s.tips_open = true),
        ("help-shortcuts", |s| s.shortcuts_open = true),
        ("panel-setups", |s| s.panel_setups_open = true),
        ("report-issue", |s| s.report_open = true),
        ("tool-shape-editor", |s| crate::actions::open_tool_shape_editor(s, "EM-0600-4FL")),
        ("gcode-viewer", |s| s.post_view = Some(PostView {
            path: "job.nc".into(), program: "M30".into(), line_pos: vec![None],
            open: true, line: 0, blocks: Vec::new(), trace: false, not_judged: None, record: None,
        })),
    ];
    for (id, show) in windows {
        let mut h = shell();
        show(&mut h.state_mut().state);
        check(&mut h, Owner::Window(egui::Id::unique(id)));
    }
}

#[test]
fn every_shortcut_in_questions_and_menus() {
    let mut h = shell();
    h.state_mut().state.unsaved_prompt = Some(CommandKind::NewDocument);
    check(&mut h, Owner::Question);
    let mut h = shell();
    h.state_mut().state.save_guard.held = Some("job.camproj".into());
    check(&mut h, Owner::Question);
    let mut h = shell();
    open_menu(&mut h, "File");
    check(&mut h, Owner::Menu);
}

#[test]
fn the_view_never_picks_or_zooms_through_the_library() {
    let mut h = shell_harness();
    h.state_mut().state.open_tool_library();
    h.run_steps(4);
    let at = vp_center(h.state());
    let card = super::super::tool_library_editor::library_window(&h).rect();
    assert!(card.contains(at), "the library covers the ray to Block");
    let camera = |h: &H| {
        let c = &h.state().state.cam;
        (c.target, c.dist, c.yaw, c.pitch)
    };
    let before = camera(&h);
    let selected = h.state().state.selected_names();
    wheel(&mut h, at, 60.0);
    click_viewport(&mut h, at);
    assert_eq!(camera(&h), before);
    assert_eq!(h.state().state.selected_names(), selected);
    assert!(h.state().state.tool_library.is_some());
}

/// These are the window constructors and the wrappers that hand a new
/// surface to the shell. Scan their call sites too: an extra window with no
/// shortcut decision must fail even when the new code never calls owner().
#[test]
fn each_new_window_requires_an_input_decision() {
    let sites = [
        "ai_chat/settings_panel", "cut_recipe_dialog", "cut_recipe_dialog",
        "cut_recipe_prompts", "cut_recipe_prompts", "dxf_units_dialog",
        "fixture_library_dialog", "fixture_library_dialog", "fixture_library_dialog",
        "gcode_view", "guided_setup", "import_failure", "kit_prompt",
        "kit_window", "kit_window", "kit_window", "library_view/frame",
        "live_approval_prompt", "machine_mode_prompt", "machines_window/actions",
        "machines_window", "machines_window", "new_setup_prompt", "op_elsewhere_prompt",
        "overwrite_prompt", "pages", "panel_setups", "post_dialog", "post_process_window/actions",
        "post_process_window", "post_refusal", "report", "settings_window",
        "step_units_prompt", "tips", "tips", "tool_library_dialog/delete_prompt",
        "tool_library_dialog/delete_prompt", "tool_library_dialog/indexable_mill",
        "tool_library_dialog/library_diff", "tool_library_dialog/my_tools",
        "tool_library_dialog/pick", "tool_library_dialog/remove_unused", "tool_library_dialog/window",
        "unsaved_prompt", "unsaved_prompt", "window_chrome", "window_chrome", "window_chrome",
        "workholding_window/actions", "workholding_window",
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/egui_app");
    let mut found = Vec::new();
    visit(&root, &root, &mut found);
    found.sort();
    let mut expected = sites;
    expected.sort();
    assert_eq!(found, expected, "classify the new window and cover its keyboard owner");
}

fn visit(root: &std::path::Path, dir: &std::path::Path, found: &mut Vec<String>) {
    let calls = [
        "Window::new(", "Modal::new(", "Confirm::new(", "kit_window::closable(",
        "kit_window::dialog(", "kit_window::resizable_editor(", "kit_window::library(",
        "kit_prompt::ask(", "frame::window(", "window_chrome::modal(",
        "window_chrome::window(", "prefs_window::show(", "super::ask(ctx,",
    ];
    for entry in std::fs::read_dir(dir).expect("shell source directory") {
        let path = entry.expect("shell source entry").path();
        if path.is_dir() {
            if !path.ends_with("tests") {
                visit(root, &path, found);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let source = std::fs::read_to_string(&path).expect("shell source");
            for line in source.lines() {
                if !line.contains("::") { continue; }
                let code = line.split("//").next().unwrap_or_default();
                for call in calls {
                    if code.contains(call) {
                        let name = path.strip_prefix(root).expect("shell file").with_extension("");
                        found.push(name.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
    }
}
