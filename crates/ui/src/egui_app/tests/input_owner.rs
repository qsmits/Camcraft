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

fn check_windows<const N: usize>(windows: [WindowCase; N]) {
    for (id, show) in windows {
        let mut h = shell();
        show(&mut h.state_mut().state);
        check(&mut h, Owner::Window(egui::Id::unique(id)));
    }
}

#[test]
fn every_shortcut_in_tool_library_and_editor() {
    check_windows([
        ("tool-library", State::open_tool_library),
        ("tool-library", |s| s.open_tool_in_library("EM-0600-4FL")),
    ]);
}

#[test]
fn every_shortcut_in_workholding_machine_and_post_libraries() {
    check_windows([
        ("workholding-window", |s| s.open_workholding_library(String::new())),
        ("machines-window", |s| s.open_machines_library("")),
        ("post-window", |s| s.open_post_library("")),
    ]);
}

#[test]
fn every_shortcut_in_dialogs_settings_and_post() {
    check_windows([
        ("fixture-library", |s| s.open_fixture_library_save(String::new())),
        ("my-parallels", |s| {
            s.parallel_set.refresh(Ok("no-parallels-saved.json".into()));
            s.parallel_set.edit(camcraft_app::units::Unit::Millimeters);
        }),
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
    ]);
}

/// The Post window writes the unit at once. Undo and Redo act on that step while the
/// window is open, and never on a step from before, which the window covers.
#[test]
fn a_window_undoes_its_own_steps_only() {
    use camcraft_app::units::Unit;
    let key = |cmd| panes::TABLE.iter().find(|r| r.cmd == cmd).and_then(|r| r.key).expect("a key");
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SetUnits(Unit::Inches));
    st.drain_actions();
    st.open_post_window("");
    h.run_steps(3);
    let before = h.state().state.history.done_len();
    press(&mut h, key(Cmd::Undo));
    h.run_steps(2);
    assert_eq!((h.state().state.units(), h.state().state.history.done_len()), (Unit::Inches, before), "a step from before the window stays");
    h.get_by_role_and_label(Role::Button, "Millimeters").click();
    h.run_steps(3);
    assert_eq!(h.state().state.units(), Unit::Millimeters);
    press(&mut h, key(Cmd::Undo));
    h.run_steps(2);
    assert_eq!((h.state().state.units(), h.state().state.history.done_len()), (Unit::Inches, before), "the window's own step");
    press(&mut h, key(Cmd::Undo));
    h.run_steps(2);
    assert_eq!(h.state().state.history.done_len(), before, "and no further");
    press(&mut h, key(Cmd::Redo));
    h.run_steps(2);
    assert_eq!(h.state().state.units(), Unit::Millimeters, "Redo brings it back");
    assert!(h.state().state.post_dialog.is_some(), "the window stays open");
}

#[test]
fn every_shortcut_in_questions_and_menus() {
    let mut h = shell();
    h.state_mut().state.run(CommandKind::DeleteByName("Block".into()));
    check(&mut h, Owner::Question);
    let mut h = shell();
    crate::egui_app::guided_setup::open(&mut h.state_mut().state);
    check(&mut h, Owner::Question);
    let mut h = shell();
    crate::egui_app::browser_pane::cut_recipe_dialog::open_save(&h.ctx, "Contour1");
    check(&mut h, Owner::Window(egui::Id::unique("cut-recipe-dialog")));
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
fn escape_closes_only_the_window_over_a_measure_pick() {
    let mut h = shell_harness();
    crate::measure_pick::arm(&mut h.state_mut().state);
    h.state_mut().state.tips_open = true;
    h.run_steps(4);
    let page = h.state().state.pane_target();
    h.key_press(Key::Escape);
    h.run_steps(4);
    let st = &h.state().state;
    assert!(!st.tips_open && crate::measure_pick::collecting(st));
    assert_eq!(st.pane_target(), page);
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(!crate::measure_pick::collecting(&h.state().state));
}

#[test]
fn arrows_and_page_keys_stay_with_the_window_even_over_uncovered_view() {
    let mut h = Harness::builder().with_size(Vec2::new(1920.0, 1080.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(60);
    let (lo, hi) = h.state().state.viewport_rect;
    let spot = egui::pos2(lo[0] + 60.0, (lo[1] + hi[1]) * 0.5);
    set_pos(&mut h, spot);
    let view = |h: &H| {
        let st = &h.state().state;
        (st.cam.yaw, st.cam.pitch, st.cam.dist, st.ui_scale)
    };
    let before = view(&h);
    h.key_press(Key::ArrowLeft);
    h.run_steps(2);
    assert_ne!(before, view(&h), "control press turns the model");
    h.state_mut().state.tips_open = true;
    h.run_steps(4);
    let before = view(&h);
    for k in [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight, Key::PageUp, Key::PageDown, Key::S] {
        for m in [Modifiers::NONE, Modifiers::SHIFT] {
            h.key_press_modifiers(m, k);
            h.run_steps(2);
            assert_eq!(view(&h), before, "{m:?} {k:?}");
            assert!(!h.state().state.ribbon_view.search_open);
        }
    }
    for k in [Key::Plus, Key::Equals, Key::Minus, Key::Num0] {
        h.key_press_modifiers(Modifiers::COMMAND, k);
        h.run_steps(2);
        assert_eq!(view(&h), before, "{k:?}");
    }
}

/// An egui window under a held press requests a repaint every frame.
fn primary(h: &mut H, pos: egui::Pos2, pressed: bool) {
    h.input_mut().events.push(Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
}

#[test]
fn the_view_never_picks_or_zooms_through_the_library() {
    let mut h = shell_harness();
    h.state_mut().state.open_tool_library();
    h.run_steps(60); // The camera eases into its start view.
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
    primary(&mut h, at, true);
    primary(&mut h, at, false);
    assert_eq!(camera(&h), before);
    assert_eq!(h.state().state.selected_names(), selected);
    assert!(h.state().state.tool_library.is_some());
}

#[test]
fn release_over_library_cancels_the_press_on_the_model() {
    let mut h = shell_harness();
    h.run_steps(60);
    let at = vp_center(h.state());
    let selected = h.state().state.selected_names();
    set_pos(&mut h, at);
    primary(&mut h, at, true);
    assert!(h.state().left_press.is_some(), "the viewport armed a pick");
    h.state_mut().state.open_tool_library();
    h.run_steps(4);
    assert!(super::super::tool_library_editor::library_window(&h).rect().contains(at));
    primary(&mut h, at, false);
    h.run_steps(2);
    assert_eq!(h.state().state.selected_names(), selected);
    assert!(h.state().left_press.is_none());
}

type Readers = std::collections::BTreeSet<String>;

/// These are the window constructors and the wrappers that hand a new
/// surface to the shell. Scan their call sites too: an extra window with no
/// shortcut decision must fail even when the new code never calls owner().
#[test]
fn each_new_window_requires_an_input_decision() {
    let sites = [
        "ai_chat/settings_panel", "cut_recipe_dialog", "cut_recipe_dialog",
        "cut_recipe_prompts", "cut_recipe_prompts", "delete_prompt", "dxf_units_dialog",
        "fixture_library_dialog", "fixture_library_dialog", "fixture_library_dialog",
        "gcode_view", "guided_setup", "import_failure", "kit_prompt",
        "kit_window", "kit_window", "kit_window", "library_view/frame",
        "live_approval_prompt", "machine_mode_prompt", "machines_window/actions",
        "machines_window", "machines_window", "new_setup_prompt", "op_elsewhere_prompt",
        "overwrite_prompt", "pages", "panel_setups", "parallels/editor", "post_dialog", "post_process_window/actions",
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
    let mut readers = Readers::new();
    visit(&root, &root, &mut found, &mut readers);
    found.sort();
    let mut expected = sites;
    expected.sort();
    assert_eq!(found, expected, "classify the new window and cover its keyboard owner");
    assert_eq!(readers, other_readers(), "classify the new key reader");
}

/// Keys read outside TABLE and KEYS. Repeating an existing key in its
/// own module is fine. Adding a reader or another key needs a decision.
fn other_readers() -> Readers {
    [
        ("ai_chat/panel", "Enter"),
        ("browser_kit", "F10"),
        ("browser_pane", "Enter"),
        ("fields_numeric", "ArrowDown ArrowUp Escape"),
        ("kit_prompt", "Enter"),
        ("kit_window", "Escape"),
        ("layout/field_ring", "Enter Tab"),
        ("layout/searchable_combo", "ArrowDown ArrowUp Enter"),
        ("layout/segments", "Enter"),
        // The list exposes every action on Tab. egui still owns focus traversal.
        ("layout/visible_rows", "Tab"),
        ("library_view/frame", "Enter Escape"),
        ("library_view/list", "Enter"),
        ("library_view/mod", "Escape"),
        ("machines_window", "Escape"),
        ("measure_panel", "Escape"),
        ("model_group_menu", "Enter Escape"),
        ("nav_input/keys", "ArrowDown ArrowLeft ArrowRight ArrowUp PageDown PageUp"),
        ("op_page/keys", "Escape"),
        ("op_page/menu", "Enter"),
        ("panes/input_owner", "Backspace Delete"),
        // It says that a window held the Delete; the window owns the key.
        ("panes/key_owner", "Delete"),
        ("panes/mode_button", "ArrowDown ArrowUp Escape"),
        ("panes/ribbon_search_ui", "ArrowDown ArrowUp Enter Escape S"),
        ("panes/section_drop", "Escape"),
        ("playback_card/timeline", "ArrowLeft ArrowRight"),
        ("post_script_options", "Escape"),
        ("program_info", "Escape"),
        ("program_page", "Enter"),
        ("settings_cadmpeg", "Escape"),
        ("setup_home/wire_rows", "Escape"),
        ("setup_sheet_job_row", "Escape"),
        ("shell", "Escape"),
        ("shell_window/post_timer", "Enter Q Space Tab"),
        ("sim_card/esc", "Escape"),
        ("sim_steps", "PageDown PageUp"),
        ("spindle_row", "Escape"),
        ("step_budget_row", "Enter"),
        ("tool_library_dialog/window", "Escape"),
        ("ui_scale", "Equals Minus Num0 Plus"),
        ("unsaved_prompt", "Enter"),
        ("viewport_bar_controls", "Enter"),
    ].into_iter().flat_map(|(module, keys)| {
        keys.split_whitespace().map(move |key| format!("{module} {key}"))
    }).collect()
}

fn visit(root: &std::path::Path, dir: &std::path::Path, found: &mut Vec<String>, readers: &mut Readers) {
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
                visit(root, &path, found, readers);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let source = std::fs::read_to_string(&path).expect("shell source");
            let name = path.strip_prefix(root).expect("shell file").with_extension("");
            let module = name.to_string_lossy().replace('\\', "/");
            for line in source.lines() {
                if !line.contains("::") { continue; }
                let code = line.split("//").next().unwrap_or_default();
                if !matches!(module.as_str(), "panes/table" | "panes/tree_keys")
                    && !module.contains("test") && !code.contains(".key_press(")
                {
                    for (at, _) in code.match_indices("Key::") {
                        if code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                            continue;
                        }
                        let key = code[at+5..].split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default();
                        if key.starts_with(|c: char| c.is_ascii_uppercase()) {
                            readers.insert(format!("{module} {key}"));
                        }
                    }
                }
                for call in calls {
                    if code.contains(call) {
                        found.push(module.clone());
                    }
                }
            }
        }
    }
}
