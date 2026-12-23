//! #6571: the Library page of the Post process window through the real
//! shell: its layout at the two small screens, the state words, the commands
//! behind its controls, the stars and the default, and its frame cost.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::post_process_window and
//! app::post_library.

use camcraft_app::machine::Kind;
use camcraft_app::posting::{self, BUILTINS};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::machines_pane::click_steps;
use super::super::post_picker::undisturbed;
use super::*;
use crate::egui_app::post_pick::SHOW_ALL_LABEL;
use crate::egui_app::post_process_window::library as lib;
use crate::egui_app::post_process_window::rows::{IN_USE, MISSING, REFUSED, SOURCES, STATE, USED, WRITES};

#[path = "library/item_actions.rs"]
mod item_actions;
#[path = "library/second_action.rs"]
mod second_action;

fn page_at(size: Vec2, undrained: bool) -> H {
    let mut sh = ShellUi::seeded();
    let build = Harness::builder().with_size(size).with_step_dt(1.0 / 60.0);
    sh.state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    let mut h = if undrained { build.build_ui_state(frame_undrained, sh) } else { build.build_ui_state(frame, sh) };
    if undrained {
        h.state_mut().state.drain_actions();
    }
    h.run_steps(2);
    h.state_mut().state.open_post_window("Setup1");
    h.run_steps(3);
    let at = h.get_by_role_and_label(Role::Tab, "Library").rect().center();
    click_steps(&mut h, at);
    assert_eq!(h.state().state.post_pane.page, crate::egui_app::machines_window::Page::Library);
    h
}

fn queue(h: &H) -> String {
    format!("{:?}", h.state().state.pending)
}

/// Pick `entry` in the footer's menu `menu`.
fn pick_menu(h: &mut H, menu: &str, entry: &str) {
    h.get_by_role_and_label(Role::ComboBox, menu).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, entry).click();
    h.run_steps(3);
}

fn off(h: &H, label: &str) -> bool {
    h.get_by_role_and_label(Role::Button, label).accesskit_node().is_disabled()
}

fn click_post(h: &mut H, id: &str) {
    h.get_by_role_and_label(Role::Button, id).scroll_to_me();
    h.run_steps(10);
    let at = h.get_by_role_and_label(Role::Button, id).rect().center();
    click_steps(h, at);
}

fn double_click(h: &mut H, id: &str) {
    h.get_by_role_and_label(Role::Button, id).scroll_to_me();
    h.run_steps(60); // an earlier click is old, so the next two are a double click
    let at = h.get_by_role_and_label(Role::Button, id).rect().center();
    for pressed in [true, false, true, false] {
        h.input_mut().events.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
    }
}

/// A shipped post that serves a mill and is not the setup's, and one that does not serve a mill.
fn shipped(h: &H) -> (&'static str, &'static str) {
    let current = posting::post_name(&posting::post_of(&h.state().state.world)).map(str::to_owned);
    let mill = BUILTINS.iter().map(|(n, _)| *n).find(|n| posting::post_serves(n, Kind::Mill) && current.as_deref() != Some(*n)).expect("a second mill post");
    let other = BUILTINS.iter().map(|(n, _)| *n).find(|n| !posting::post_serves(n, Kind::Mill)).expect("a post for another kind");
    (mill, other)
}

fn view(h: &H) -> std::sync::Arc<crate::egui_app::post_process_window::rows::View> {
    h.state().state.post_pane.rows.view()
}

/// The window law's layout check at both small screens.
#[test]
fn layout_window_post_library() {
    let _g = snapshot_guard();
    for size in [Vec2::new(1366.0, 768.0), Vec2::new(1280.0, 720.0)] {
        let mut h = page_at(size, false);
        let room = crate::egui_app::machines_window::card(h.ctx.content_rect());
        let row = |names: &[(Role, &str)]| {
            let rects: Vec<egui::Rect> = {
                let y = h.query_all_by_role_and_label(names[0].0, names[0].1).next().unwrap_or_else(|| panic!("no {:?}", names[0].1)).rect().center().y;
                names.iter().map(|(role, n)| super::machines_window::library::in_row(&h, *role, n, y)).collect()
            };
            for (pair, (_, name)) in rects.windows(2).zip(&names[1..]) {
                assert!(pair[0].right() <= pair[1].left() + 1.0, "{size:?}: {name} right of the one before it: {pair:?}");
                assert!((pair[0].center().y - pair[1].center().y).abs() < 4.0, "{size:?}: {name} in one row: {pair:?}");
            }
            rects.iter().for_each(|r| assert!(room.contains_rect(*r), "{size:?}: {r:?} in the card {room:?}"));
            rects[0]
        };
        let pages = row(&[(Role::Tab, "This setup"), (Role::Tab, "Library")]);
        let head = row(&[
            (Role::TextInput, lib::SEARCH), (Role::Button, "All"), (Role::Button, "Shipped"), (Role::Button, "My posts"), (Role::Button, "In project"), (Role::Button, "Favourites"),
            (Role::ComboBox, lib::USE_FOR), (Role::Button, "Refresh"),
        ]);
        let heads = row(&["Name", "Writes", "Units", "Used by", "State"].map(|n| (Role::Button, n)));
        let foot = row(&[
            (Role::ComboBox, "New..."), (Role::Button, "Duplicate"), (Role::Button, "Edit..."), (Role::ComboBox, "Import..."), (Role::ComboBox, "More"),
            (Role::Button, "Close"), (Role::Button, "Use for Setup1"),
        ]);
        assert!(pages.bottom() <= head.top() && head.bottom() <= heads.top() && heads.bottom() < foot.top(), "{size:?}: top to bottom");
        let state = h.get_by_role_and_label(Role::Button, "State").rect();
        let tab = h.get_by_label("Shipped with CamCraft: its script loads").rect();
        assert!(tab.left() > state.right() && tab.top() > head.bottom(), "{size:?}: the detail right of the table: {tab:?}");
        let show_all = h.get_by_role_and_label(Role::CheckBox, SHOW_ALL_LABEL).rect();
        assert!(show_all.top() > heads.bottom() && show_all.bottom() <= foot.top() && show_all.right() < tab.left(), "{size:?}: under the list: {show_all:?}");
        let reach = ["New...", "Import...", "More", "Use for Setup1", lib::SEARCH, "Refresh", SHOW_ALL_LABEL];
        super::super::fit_rule::assert_reachable(&mut h, "Post library", room, &reach);
    }
}

/// A post says only what is true of it, in the words of each library window;
/// never "ready" or "proven".
#[test]
fn a_state_is_a_true_word_and_nothing_says_ready_or_proven() {
    let mut h = page_at(Vec2::new(1280.0, 720.0), false);
    h.state_mut().state.post_pane.browse.open = Some((0..10).collect());
    h.run_steps(3);
    let view = view(&h);
    let rows: Vec<_> = view.groups.iter().flat_map(|g| g.rows.iter()).collect();
    assert!(rows.len() >= BUILTINS.len().min(1));
    for r in &rows {
        assert!(["", IN_USE, "in project", "default", REFUSED, MISSING, "this session"].contains(&r.cells[STATE].as_str()), "{}: {}", r.id, r.cells[STATE]);
        for cell in &r.cells {
            let lower = cell.to_lowercase();
            assert!(!lower.contains("ready") && !lower.contains("proven") && !lower.contains("verified"), "{}: {cell}", r.id);
        }
    }
    assert_eq!(rows.iter().filter(|r| r.cells[STATE] == IN_USE).count(), 1, "one post is the active setup's");
    assert_eq!(SOURCES, ["All", "Shipped", "My posts", "In project", "Favourites"], "the sources of the Machines window");
}

/// Without a machine each post stands in the group of the kind it serves; the
/// card says what it writes and which kinds it serves.
#[test]
fn a_post_stands_in_the_group_of_its_kind_and_the_card_says_what_it_writes() {
    let mut h = page_at(Vec2::new(1366.0, 768.0), false);
    let wire = posting::agie::POST;
    let rows = view(&h);
    let group = |id: &str| rows.row(id).map(|(slot, _)| crate::egui_app::post_process_window::rows::GROUPS[slot]);
    assert_eq!((group(wire), group("Fanuc"), group("Fanuc Lathe")), (Some("Wire EDM"), Some("Mill"), Some("Lathe")));
    assert_eq!(rows.row(wire).map(|(_, r)| (r.cells[WRITES].as_str(), r.serves.as_str())), Some(("Job folder", "wire EDM")));
    assert_eq!(rows.row("Fanuc").map(|(_, r)| (r.cells[WRITES].as_str(), r.serves.as_str())), Some((".nc file", "milling, mill-turning")));
    h.state_mut().state.post_pane.browse.open = Some((0..10).collect());
    h.run_steps(2);
    click_post(&mut h, wire);
    for words in ["Output", "Serves", "wire EDM", "Job folder"] {
        assert!(h.query_all_by_label(words).count() > 0, "the card says {words}");
    }
}

/// "Use for" and a double click queue the command that the picker queued.
#[test]
fn use_for_and_a_double_click_queue_the_one_command_of_the_old_picker() {
    let mut h = page_at(Vec2::new(1280.0, 720.0), true);
    let (mill, _) = shipped(&h);
    h.state_mut().state.pending.clear();
    click_post(&mut h, mill);
    assert_eq!(queue(&h), "[]", "a pick of a row queues nothing");
    assert_eq!(h.state().state.post_pane.selected.as_deref(), Some(mill));
    h.get_by_role_and_label(Role::Button, "Use for Setup1").click();
    h.run_steps(3);
    assert_eq!(queue(&h), format!("{:?}", [CommandKind::SelectPostNamed(mill.to_owned())]));
    let mut h = page_at(Vec2::new(1280.0, 720.0), true);
    h.state_mut().state.pending.clear();
    double_click(&mut h, mill);
    assert_eq!(queue(&h), format!("{:?}", [CommandKind::SelectPostNamed(mill.to_owned())]), "a double click");
}

/// A post that does not serve the machine kind says so, and stays usable: the
/// post picker of #6077 reached every post, and the post gate judges the program.
#[test]
fn a_post_for_another_kind_is_named_and_stays_usable() {
    let mut h = page_at(Vec2::new(1280.0, 720.0), true);
    let (_, other) = shipped(&h);
    h.state_mut().state.pending.clear();
    h.state_mut().state.post_pane.browse.open = Some((0..10).collect());
    h.run_steps(2);
    click_post(&mut h, other);
    assert!(!off(&h, "Use for Setup1"));
    assert!(h.query_by_label_contains("Does not serve milling machines").is_some(), "the card names why");
    assert_eq!(queue(&h), "[]", "a pick of a row queues nothing");
    double_click(&mut h, other);
    assert_eq!(queue(&h), format!("{:?}", [CommandKind::SelectPostNamed(other.to_owned())]));
}

/// The page opens on the setup's post, and "Used by" names the setup.
#[test]
fn the_page_opens_on_the_setups_post_which_a_setup_uses() {
    let h = page_at(Vec2::new(1280.0, 720.0), false);
    let id = posting::post_name(&posting::post_of(&h.state().state.world)).expect("a named default").to_owned();
    assert_eq!(h.state().state.post_pane.selected.as_deref(), Some(id.as_str()));
    let v = view(&h);
    assert_eq!(v.row(&id).map(|(_, r)| r.used_by.clone()), Some(vec!["Setup1".to_owned()]));
    assert_eq!(v.row(&id).map(|(_, r)| (r.cells[USED].as_str(), r.cells[STATE].as_str())), Some(("Setup1", IN_USE)));
}

/// A script that does not load is a refused row, shut for "Use for"; a good
/// script of the folder is a user script, used through `SelectPostFile`.
#[test]
fn a_user_script_loads_or_is_refused_by_name() {
    let dir = std::env::temp_dir().join(format!("camcraft-postlib-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let (bad, good) = (dir.join("bad.cps"), dir.join("good.cps"));
    std::fs::write(&bad, "this is not a post script (").expect("write");
    std::fs::write(&good, posting::builtin_post_text(BUILTINS[0].0).expect("shipped text")).expect("write");
    let mut scan = posting::post_scan();
    scan.extra = vec![("bad.cps".into(), bad.clone()), ("good.cps".into(), good.clone())];
    crate::egui_app::post_pick::SCAN_FOR_TEST.with(|s| *s.borrow_mut() = Some(scan));
    let mut h = page_at(Vec2::new(1280.0, 720.0), true);
    h.state_mut().state.pending.clear();
    let word = |h: &H, id: &std::path::Path| view(h).row(&id.display().to_string()).map(|(_, r)| r.cells[STATE].clone());
    assert_eq!(word(&h, &bad).as_deref(), Some(REFUSED));
    assert_eq!(word(&h, &good).as_deref(), Some(""), "a script that loads and no setup uses");
    let id = |p: &std::path::Path| p.display().to_string();
    h.state_mut().state.post_pane.browse.open = Some((0..10).collect());
    h.state_mut().state.post_pane.selected = Some(id(&bad));
    h.run_steps(3);
    assert!(off(&h, "Use for Setup1"), "a refused script cannot be used");
    assert!(h.query_all_by_label_contains(REFUSED).count() >= 1, "the card and the row say {REFUSED}");
    h.state_mut().state.post_pane.selected = Some(id(&good));
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Use for Setup1").click();
    h.run_steps(3);
    assert_eq!(queue(&h), format!("{:?}", [CommandKind::SelectPostFile(good.clone())]));
    crate::egui_app::post_pick::SCAN_FOR_TEST.with(|s| *s.borrow_mut() = None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A post that a setup names and the library lacks is a row that says so.
#[test]
fn a_post_whose_file_is_gone_is_a_row_that_says_file_missing() {
    let mut h = page_at(Vec2::new(1280.0, 720.0), false);
    posting::post_set(&h.state().state.world, &camcraft_app::schema::PostRef::File("/nowhere/gone.cps".into()));
    h.run_steps(4);
    let v = view(&h);
    assert_eq!(v.row("/nowhere/gone.cps").map(|(_, r)| (r.cells[STATE].clone(), r.refused)), Some((MISSING.to_owned(), true)));
}

/// A still frame builds no row and reads no script; Refresh reads them again.
#[test]
fn a_still_frame_reads_nothing_and_refresh_reads_again() {
    let mut h = page_at(Vec2::new(1280.0, 720.0), false);
    h.run_steps(5);
    let seen = |h: &H| (camcraft_app::post_store::library_reads(), h.state().state.post_pane.rows.builds);
    let (before, after) = undisturbed(&mut h, seen, |h, _| h.run_steps(20));
    assert_eq!(after, before, "a still frame");
    let (before, after) = undisturbed(&mut h, seen, |h, time| {
        h.state_mut().state.post_pane.browse.query = ["fanuc", "haas"][time % 2].to_owned();
        h.run_steps(4);
    });
    assert_eq!(after, (before.0, before.1 + 1), "a search builds the rows, reads no script");
    let reads = after.0;
    h.get_by_role_and_label(Role::Button, "Refresh").click();
    h.run_steps(4);
    assert!(seen(&h).0 > reads, "Refresh reads the scripts again");
}

/// A star writes the preferences and queues no command; the Favourites
/// segment shows the starred; "Set as default" marks one.
#[test]
fn a_star_and_the_default_are_marks_not_commands() {
    let dir = std::env::temp_dir().join(format!("camcraft-postmarks-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let store = dir.join(camcraft_app::prefs::FILE_NAME);
    let mut h = page_at(Vec2::new(1280.0, 720.0), true);
    h.state_mut().state.load_prefs_from(store.clone());
    let (mill, _) = shipped(&h);
    h.state_mut().state.pending.clear();
    h.get_by_role_and_label(Role::Button, mill).scroll_to_me();
    h.run_steps(10);
    let row = h.get_by_role_and_label(Role::Button, mill).rect();
    click_steps(&mut h, egui::pos2(row.left() + 22.0, row.center().y));
    assert_eq!(h.state().state.session_prefs.library.favorite_posts, [mill.to_owned()]);
    assert_eq!(camcraft_app::prefs::load(&store).0.library.favorite_posts, [mill.to_owned()], "and in the file");
    assert_eq!(queue(&h), "[]");
    assert_ne!(h.state().state.post_pane.selected.as_deref(), Some(mill), "a star does not pick the row");
    let at = h.get_by_label("Favourites").rect().center();
    click_steps(&mut h, at);
    let v = view(&h);
    let own = posting::post_name(&posting::post_of(&h.state().state.world)).expect("named").to_owned();
    let mut shown: Vec<String> = v.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.id.clone())).collect();
    shown.retain(|id| *id != own);
    assert_eq!(shown, [mill.to_owned()], "the starred post, beside the setup's own");
    click_post(&mut h, mill);
    pick_menu(&mut h, "More", "Set as default");
    assert_eq!(camcraft_app::prefs::load(&store).0.library.default_post.as_deref(), Some(mill));
    h.get_by_role_and_label(Role::ComboBox, "More").click();
    h.run_steps(3);
    assert!(off(&h, "Set as default"));
    assert_eq!(queue(&h), "[]");
    assert!(view(&h).row(mill).is_some_and(|(_, r)| r.cells[STATE] == "default"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #6571: the post of the setup is one summary line on "This setup"; its
/// "Change..." brings the Library page to the front with the setup's post
/// picked, and queues no command. The picker, Refresh, Load and Built-in are
/// not on the setup page any more.
#[test]
fn change_brings_the_library_page_to_the_front_and_the_picker_is_gone() {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame_undrained, ShellUi::seeded());
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.state_mut().state.drain_actions();
    h.state_mut().state.open_post_window("Setup1");
    h.run_steps(3);
    let id = posting::post_name(&posting::post_of(&h.state().state.world)).expect("a default post").to_owned();
    assert!(h.query_by_label(&format!("{id} (built-in)")).is_some(), "the line names the post");
    for gone in ["Refresh", "Import...", "Duplicate", "Refresh post list"] {
        assert!(h.query_by_role_and_label(Role::Button, gone).is_none(), "{gone} is a library action");
    }
    assert!(h.query_all_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some("Post")).next().is_none(), "no post combo");
    h.get_by_label("Change...").click();
    h.run_steps(3);
    assert_eq!(h.state().state.post_pane.page, crate::egui_app::machines_window::Page::Library);
    assert_eq!(h.state().state.post_pane.selected.as_deref(), Some(id.as_str()), "the setup's post is picked");
    assert!(h.query_by_role_and_label(Role::Button, "Use for Setup1").is_some());
    assert_eq!(queue(&h), "[]");
}

/// The Output row of the setup page queues `SetPerOpOutput`, as the old row did.
#[test]
fn the_output_row_queues_the_per_operation_choice() {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame_undrained, ShellUi::seeded());
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.state_mut().state.drain_actions();
    h.state_mut().state.open_post_window("Setup1");
    h.run_steps(3);
    h.get_by_role_and_label(Role::ComboBox, "Output").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "One file per operation").click();
    h.run_steps(3);
    assert_eq!(queue(&h), format!("{:?}", [CommandKind::SetPerOpOutput(true)]));
}
