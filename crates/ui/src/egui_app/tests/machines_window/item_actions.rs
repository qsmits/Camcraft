//! Flow v2 slice 32: the start page of the Machines window, "Use for" by the
//! keyboard, and the item actions of its footer (Export..., Show the file,
//! Remove...), through the real shell.
//! Provenance: our own window law (flow v2 design 2.1 to 2.3); no HSMWorks
//! material involved.
//!
//! Gate map: covers ui::egui_app::machines_window and
//! ui::egui_app::library_view.

use camcraft_app::machine::library::MachineSource;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::library::{click_machine, label_of, library_at, mounted, off, pick_menu, selected, undrained};
use super::super::machines_edit::{act, user_dir};
use super::*;
use crate::egui_app::machines_window::{Page, actions, library as page, rows};

fn shop_file(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = user_dir(tag);
    let file = dir.join("shop.mch");
    let text = camcraft_app::posting::builtin_machine_text("Lathe").expect("shipped").replace("TURNING CENTER 2-AXIS", "SHOP LATHE");
    std::fs::write(&file, text).expect("write");
    (dir, file)
}

fn state_word(h: &H, name: &str) -> Option<String> {
    let v = h.state().state.machines_pane.rows.view();
    v.groups.iter().flat_map(|g| &g.rows).find(|r| r.cells[rows::NAME] == name).map(|r| r.cells[rows::STATE].clone())
}

/// A setup without a machine opens the library with the cursor in the search
/// box; a setup with one opens its own page; "Change..." always leads to the
/// library.
#[test]
fn the_window_opens_on_the_library_until_the_setup_has_a_machine() {
    let mut h = with_setup();
    h.state_mut().state.open_machines_window("Setup1");
    h.run_steps(4);
    assert_eq!(h.state().state.machines_pane.page, Page::Library, "no machine yet");
    assert!(h.get_by_role_and_label(Role::TextInput, page::SEARCH).accesskit_node().is_focused(), "the cursor is in the search box");
    h.get_by_role_and_label(Role::TextInput, page::SEARCH).type_text("Haas DM-1");
    h.run_steps(3);
    assert_eq!(h.state().state.machines_pane.browse.query, "Haas DM-1", "typing searches at once");

    h.state_mut().state.machines_pane.window = None;
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(3);
    h.state_mut().state.open_machines_window("Setup1");
    h.run_steps(3);
    assert_eq!(h.state().state.machines_pane.page, Page::Setup, "it has a machine");
    // An older pick does not come back: the library opens on the machine in use.
    h.state_mut().state.machines_pane.window = None;
    h.state_mut().state.machines_pane.selected = Some(0);
    h.state_mut().state.open_machines_library("Setup1");
    h.run_steps(4);
    assert_eq!(selected(&h).as_deref(), Some("Lathe"), "with the machine in use selected");
}

/// "Change..." of the setup's machine and post opens the library of each,
/// also when the setup has one.
#[test]
fn change_of_the_machine_and_the_post_opens_their_library() {
    for (label, machine) in [("Change Machine", true), ("Change Post", false)] {
        let mut sh = ShellUi::seeded();
        sh.state.machines_pane.user_dir = Some(None);
        for kind in [CommandKind::CreateSetup { name: None, datum_from: None }, CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe"))] {
            sh.state.pending.push_back(kind);
        }
        sh.state.drain_actions();
        let mut h = Harness::builder()
            .with_size(Vec2::new(500.0, 300.0))
            .build_ui_state(|ui, s: &mut State| crate::egui_app::setup_settings_page::summary_rows(ui, s, "Setup1"), sh.state);
        h.run_steps(2);
        h.get_by_label(label).click();
        h.run_steps(2);
        let st = h.state();
        let (window, page) = if machine { (&st.machines_pane.window, st.machines_pane.page) } else { (&st.post_window, st.post_pane.page) };
        assert_eq!((window.as_deref(), page), (Some("Setup1"), Page::Library), "{label}");
    }
}

/// Enter on the selected row is the double click: it mounts the machine, one
/// undo step, and the window closes. Space only selects.
#[test]
fn enter_on_the_selected_row_uses_the_machine() {
    for (key, used) in [(egui::Key::Space, false), (egui::Key::Enter, true)] {
        let mut h = undrained();
        let label = label_of(&h, "Lathe");
        h.get_by_role_and_label(Role::Button, &label).focus();
        h.run_steps(2);
        h.key_press(key);
        h.run_steps(3);
        assert_eq!(h.state().state.pending.len(), usize::from(used), "{key:?}: {:?}", h.state().state.pending);
        assert_eq!(h.state().state.machines_pane.window.is_none(), used, "{key:?}");
    }
}

/// One undo takes the machine of "Use for" back, and redo sets it again.
#[test]
fn use_for_is_one_undo_step() {
    let mut h = library_at(Vec2::new(1280.0, 720.0), None);
    super::super::machines_pane::open_groups(&mut h);
    h.run_steps(2);
    let before = mounted(&h);
    click_machine(&mut h, "Lathe");
    act(&mut h, "Use for Setup1");
    act(&mut h, "Change"); // D31: the seed's milling operation does not fit
    let lathe = camcraft_app::posting::builtin_path("Lathe");
    assert_eq!(mounted(&h), lathe);
    for (kind, want) in [(CommandKind::Undo, before), (CommandKind::Redo, lathe)] {
        h.state_mut().state.pending.push_back(kind);
        h.run_steps(3);
        assert_eq!(mounted(&h), want);
    }
}

/// A shipped machine has no file of the user: "Show the file" and "Remove..."
/// wait, Export and the default do not. An export is the file's own text.
#[test]
fn a_shipped_machine_exports_and_is_never_removed() {
    let dir = user_dir("actions_export");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    super::super::machines_pane::open_groups(&mut h);
    h.run_steps(2);
    click_machine(&mut h, "Lathe");
    h.key_press(Key::Backspace);
    h.run_steps(3);
    let pane = &h.state().state.machines_pane;
    assert!(pane.remove.is_none() && pane.note.is_some(), "a shipped item explains why it stays");
    h.get_by_role_and_label(Role::ComboBox, "More").click();
    h.run_steps(3);
    assert!(off(&h, actions::SHOW_FILE) && off(&h, actions::REMOVE));
    assert!(!off(&h, actions::EXPORT) && !off(&h, actions::SET_DEFAULT));
    let done = h.state().state.history.done_len();
    let st = &mut h.state_mut().state;
    let e = st.machines_pane.list.as_ref().and_then(|l| l.iter().find(|e| e.name == "Lathe")).cloned().expect("listed");
    let out = dir.join("out.txt");
    actions::export_to(st, &e, &out);
    assert_eq!(std::fs::read_to_string(&out).ok().as_deref(), camcraft_app::posting::builtin_machine_text("Lathe").ok());
    assert!(st.history.done_len() == done && st.pending.is_empty(), "a file action is no command");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Remove asks first; Cancel keeps the file. After it the row and the star
/// are gone, and the setup that uses the machine keeps its copy.
#[test]
fn remove_asks_then_deletes_the_users_file_and_the_setup_keeps_its_copy() {
    let (dir, file) = shop_file("actions_remove");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::File(file.clone())));
    h.run_steps(4);
    let id = file.display().to_string();
    assert_eq!(mounted(&h), id, "status: {}", h.state().state.status);
    assert!(h.state().state.session_prefs.library.machine_is_favorite(&id));
    let machine = |h: &H| camcraft_app::machine::of(&h.state().state.world).1;
    let had = machine(&h);
    let done = h.state().state.history.done_len();
    click_machine(&mut h, "SHOP LATHE");
    h.key_press(Key::Delete);
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Remove SHOP LATHE");
    assert!(file.exists(), "it asks first");
    act(&mut h, "Cancel");
    assert!(file.exists() && h.state().state.machines_pane.remove.is_none(), "Cancel keeps it");
    pick_menu(&mut h, "More", actions::REMOVE);
    let ok = crate::egui_app::kit_prompt::named("Remove", &["SHOP LATHE".to_owned()]);
    act(&mut h, &ok);
    assert!(!file.exists(), "the file is gone");
    assert!(!h.state().state.session_prefs.library.machine_is_favorite(&id), "and its star");
    assert!(had.is_some() && machine(&h) == had, "the setup keeps its copy");
    assert_eq!(state_word(&h, "shop.mch").as_deref(), Some("file missing"), "the setup's row says that the file is gone");
    assert!(h.state().state.history.done_len() == done, "no command ran for the file");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A machine that another setup uses reads "in project", the active setup's
/// "in use".
#[test]
fn a_machine_of_another_setup_reads_in_project() {
    let mut h = library_at(Vec2::new(1280.0, 720.0), None);
    for kind in [
        CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")),
        CommandKind::SetupOwnMachine { setup: "Setup1".into(), own: true },
        CommandKind::CreateSetup { name: None, datum_from: None },
        CommandKind::SetupOwnMachine { setup: "Setup2".into(), own: true },
        CommandKind::UseCatalogueMachine(MachineSource::Builtin("Haas DM-1")),
    ] {
        h.state_mut().state.pending.push_back(kind);
        h.run_steps(4);
    }
    assert_eq!(state_word(&h, "Haas DM-1").as_deref(), Some("in use"), "status: {}", h.state().state.status);
    assert_eq!(state_word(&h, "Lathe").as_deref(), Some("in project"));
}

/// A draft opens in the detail's place; the actions that would replace it
/// wait, and the list with "Use for" stays.
#[test]
fn an_open_draft_stands_in_the_details_place_and_shuts_the_file_actions() {
    let mut h = library_at(Vec2::new(1280.0, 720.0), None);
    click_machine(&mut h, "Haas DM-1");
    act(&mut h, "Duplicate");
    assert!(h.state().state.machines_pane.editor.is_some());
    assert!(off(&h, "Duplicate") && off(&h, "Edit..."));
    assert!(h.query_by_role_and_label(Role::Button, "Use for Setup1").is_none(), "the footer is the editor's");
    assert!(h.query_all_by_role_and_label(Role::Button, "Close editor").count() == 1, "one Close editor, in the footer");
    assert!(h.get_by_role_and_label(Role::ComboBox, "New...").accesskit_node().is_disabled());
    assert!(h.query_by_label("Valid machine").is_none(), "the editor has the detail's place");
}

/// The footer asks while the editor is scrolled down: the question comes into
/// view, for each of the three that ask.
#[test]
fn a_question_of_the_footer_comes_into_view() {
    for (button, answer) in [("Save machine as...", "Write file"), ("Save machine", "Write file"), ("Close editor", "Keep editing")] {
        let mut h = library_at(Vec2::new(1366.0, 768.0), None);
        click_machine(&mut h, "Haas DM-1");
        act(&mut h, "Duplicate");
        super::super::machines_edit::type_into(&mut h, "Z travel max", "10");
        act(&mut h, button);
        h.run_steps(20);
        let at = h.get_by_role_and_label(Role::Button, answer).rect();
        let foot = h.get_by_role_and_label(Role::Button, "Close editor").rect();
        assert!(at.top() > 130.0 && at.bottom() < foot.top(), "{button}: {answer} at {at:?}, footer {foot:?}");
    }
}

/// Save as gives the machine the typed name, so the copy is not in the list
/// under the name of the shipped one. A name typed in the Model field stays,
/// and an accepted file name reads as Duplicate's: "<name> copy" (the shipped
/// file calls itself "HAAS DM-1").
#[test]
fn save_as_names_the_machine_and_never_replaces_a_typed_name() {
    use super::super::machines_edit::{read_json, type_into};
    for (model, file, want) in [(None, Some("shop-haas"), "shop-haas"), (Some("Shop mill"), Some("shop-2"), "Shop mill"), (None, None, "HAAS DM-1 copy")] {
        let dir = user_dir("save_as_name");
        let mut h = library_at(Vec2::new(1366.0, 768.0), Some(dir.clone()));
        click_machine(&mut h, "Haas DM-1");
        act(&mut h, "Edit...");
        if let Some(text) = model {
            type_into(&mut h, "Model", text);
        }
        act(&mut h, "Save machine as...");
        if let Some(text) = file {
            type_into(&mut h, "File name", text);
        }
        act(&mut h, "Write file");
        let files: Vec<_> = std::fs::read_dir(&dir).expect("folder").flatten().filter(|e| e.path().extension().is_none_or(|x| x != "lock")).map(|e| e.path()).collect();
        assert_eq!(files.len(), 1, "{want}: {files:?}");
        assert_eq!(read_json(&files[0]).pointer("/general/model").and_then(|v| v.as_str()), Some(want));
        let names: Vec<String> = h.state().state.machines_pane.list.iter().flat_map(|l| l.iter().map(|e| e.name.clone())).collect();
        assert_eq!(names.iter().filter(|n| *n == "Haas DM-1").count(), 1, "{want}: the shipped one stays, once");
        assert!(names.iter().any(|n| n == want), "{want} is in the list");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A file name that is taken asks first; "Cancel" leaves the machine's name.
#[test]
fn a_save_as_that_writes_nothing_keeps_the_name() {
    let dir = user_dir("save_as_taken");
    std::fs::write(dir.join("taken.mch"), "{}").expect("write");
    let mut h = library_at(Vec2::new(1366.0, 768.0), Some(dir.clone()));
    // A file of the user is starred, so the page starts on Favourites.
    act(&mut h, "All");
    super::super::machines_pane::open_groups(&mut h);
    h.run_steps(5);
    click_machine(&mut h, "Haas DM-1");
    act(&mut h, "Edit...");
    act(&mut h, "Save machine as...");
    super::super::machines_edit::type_into(&mut h, "File name", "taken");
    act(&mut h, "Write file");
    let model = |h: &H| h.state().state.machines_pane.editor.as_ref().map(|e| e.draft.model());
    assert_eq!(model(&h).as_deref(), Some("HAAS DM-1"));
    assert_eq!(std::fs::read_to_string(dir.join("taken.mch")).ok().as_deref(), Some("{}"), "nothing was written");
    act(&mut h, "Replace file");
    assert_eq!(model(&h).as_deref(), Some("taken"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The user's own names are long: the Setup page cuts a machine, a post and a
/// tool, and what stands at the end of their rows stays in the pane, also in
/// the narrowest one.
#[test]
fn long_own_names_leave_the_end_of_their_rows_in_the_setup_page() {
    let long = "copy of the shop ".repeat(5);
    let dir = user_dir("long-names");
    let (post, machine) = (dir.join(format!("Haas {long}2.cps")), dir.join("long.mch"));
    std::fs::write(&post, camcraft_app::posting::builtin_post_text("Haas").expect("shipped")).expect("write");
    let mch = camcraft_app::posting::builtin_machine_text("Haas DM-1").expect("shipped");
    let mut mch: serde_json::Value = serde_json::from_str(mch).expect("json");
    mch["general"]["model"] = format!("Mill {long}3").into();
    std::fs::write(&machine, mch.to_string()).expect("write");
    let tool_name = format!("Cutter {long}4");
    let (_, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").expect("shipped");
    for size in [Vec2::new(1366.0, 768.0), Vec2::new(730.0, 720.0)] {
        let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::File(machine.clone())));
        st.pending.push_back(CommandKind::SelectPostFile(post.clone()));
        st.pending.push_back(CommandKind::AddCatalogTool { name: tool_name.clone(), tool: tool.clone() });
        h.run_steps(5);
        // The table lists the tools that the operations of the setup use.
        crate::actions::add_operation_with(&mut h.state_mut().state, 1, &tool_name);
        h.run_steps(5);
        let used = crate::egui_app::tool_list_page::table_rows(&h.state().state, Some("Setup1"));
        assert!(used.iter().any(|(t, n)| *t == tool_name && *n == 1), "{used:?} {}", h.state().state.status);
        h.state_mut().state.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Settings);
        h.run_steps(4);
        let w = &h.state().state.world;
        assert_eq!(camcraft_app::setup_mount::post_of(w, Some("Setup1")), camcraft_app::schema::PostRef::File(post.display().to_string()), "{}", h.state().state.status);
        let menu = crate::egui_app::tool_list_page::menu_name(&tool_name);
        for (group, labels) in [("Tools group", vec![menu.as_str()]), ("Machine group", vec!["Change Machine", "Change Post"])] {
            if h.query_by_label(labels[0]).is_none() {
                // An open group can push the header of another out of sight.
                h.get_by_label(group).scroll_to_me();
                h.run_steps(8);
                h.get_by_label(group).click();
                h.run_steps(4);
            }
            assert!(h.query_by_label(labels[0]).is_some(), "{size:?}: {group} is open, its header is at {:?}", h.get_by_label(group).rect());
            let props = h.state().dock.body_of(&Tab::Properties).expect("the properties leaf");
            for label in labels {
                let r = h.get_by_label(label).rect();
                assert!((props.left()..=props.right()).contains(&r.left()) && r.right() <= props.right(), "{size:?}: {label} at {r:?} in {props:?}");
            }
            if group == "Machine group" {
                let texts = super::super::tool_shape_size::texts(&h);
                for (start, end) in [("Mill", "3"), ("Haas", "2.cps")] {
                    let cut = texts.iter().find(|(t, r, ..)| t.starts_with(start) && t.ends_with(end) && t.contains('\u{2026}') && props.contains(r.center()));
                    let (t, r, ..) = cut.unwrap_or_else(|| panic!("{size:?}: {start} is cut in the middle"));
                    assert!((props.left()..=props.right()).contains(&r.left()) && r.right() <= props.right(), "{size:?}: {t} at {r:?}");
                }
            }
        }
        h.get_by_label("Change Post").click();
        h.run_steps(3);
        assert!(h.state().state.post_window.is_some(), "{size:?}: it opens the Post window");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn remove_keeps_the_machine_saved_after_the_question() {
    let (dir, file) = shop_file("remove_changed");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    click_machine(&mut h, "SHOP LATHE");
    pick_menu(&mut h, "More", actions::REMOVE);
    let ok = crate::egui_app::kit_prompt::named("Remove", &["SHOP LATHE".to_owned()]);
    let other = camcraft_app::posting::builtin_machine_text("Lathe").unwrap();
    std::fs::write(&file, other).unwrap();
    act(&mut h, &ok);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), other);
    let _ = std::fs::remove_dir_all(&dir);
}
