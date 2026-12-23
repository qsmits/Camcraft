//! #6300 (UI audit #6292, group B): the Machines pane and its file editor show
//! a state word and "See Issues"; every reason is a row of the Issues card,
//! and the pane's own state stays bounded.
//! Provenance: our own tests over our own UI; no HSMWorks material.
//!
//! Gate map: covers ui::egui_app::machines_pane, ui::egui_app::machine_file_editor
//! and ui::egui_app::issues_card (machine_reasons).

use super::super::super::issues_card::rows::{collect, Level};
use super::super::super::machine_file_editor::{LOADED_REFUSED, MachineFileEditor};
use super::super::super::machines_pane::{CANNOT_ASSIGN, OPEN_FAILED, VIEWED_HINT};
use super::*;
use camcraft_app::machine::library::MachineEntry;

const BAD: &str = r#"{
  "general": { "model": "BACKWARDS MILL", "kind": "mill" },
  "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
    { "name": "X", "type": "linear", "travel": { "min": 10.0, "max": 5.0 } },
    { "name": "Y", "type": "linear" }, { "name": "Z", "type": "linear" }
  ] } }
}"#;
const WHY: &str = "X travel: min 10 must be below max 5";

fn bad_entry(tag: &str) -> MachineEntry {
    let path = std::env::temp_dir().join(format!("camcraft_6300_{tag}_{}.mch", std::process::id()));
    std::fs::write(&path, BAD).expect("write the fixture file");
    let e = MachineEntry::from_file(&path);
    let _ = std::fs::remove_file(&path);
    e
}

fn harness() -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    sh.state.machines_pane.user_dir = Some(None);
    Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, sh)
}

fn open(h: &mut Harness<'static, ShellUi>) {
    open_machines(h);
}

#[test]
fn a_viewed_refused_machine_raises_no_issue_and_the_machine_in_use_does() {
    let mut h = harness();
    h.run_steps(10);
    open(&mut h);
    let bad = bad_entry("sel");
    {
        let p = &mut h.state_mut().state.machines_pane;
        let list = p.list.as_mut().expect("the catalogue was read");
        std::sync::Arc::make_mut(list).push(bad.clone());
        p.selected = Some(list.len() - 1);
    }
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains(WHY).count(), 0, "the pane prints no reason");
    h.get_by_label(VIEWED_HINT);
    h.get_by_label(CANNOT_ASSIGN);
    // Only viewed, not in use: no Issues row, so the pill stays as it was.
    assert!(collect(&h.state().state).iter().all(|r| !r.cause.contains(WHY)), "a viewed file is no issue");
    // The same refusals on the machine in use are rows, failed.
    let mounted = camcraft_app::machine::of(&h.state().state.world).0;
    let source = camcraft_app::machine::library::MachineSource::File(std::path::PathBuf::from(&mounted));
    {
        let p = &mut h.state_mut().state.machines_pane;
        let list = p.list.as_mut().expect("list");
        let mut e = bad;
        e.source = source;
        std::sync::Arc::make_mut(list).push(e);
        p.selected = Some(list.len() - 1);
    }
    h.run_steps(3);
    let rows = collect(&h.state().state);
    let hit = rows.iter().find(|r| r.cause.contains(WHY)).expect("the machine in use gives a row");
    assert_eq!(hit.level, Level::Failed);
}

#[test]
fn a_machine_file_that_does_not_open_says_cannot_open_and_the_reason_is_an_issues_row() {
    let mut h = harness();
    h.run_steps(10);
    open(&mut h);
    h.state_mut().state.machines_pane.open_error = Some(("broken.mch".to_owned(), "the file is not JSON".to_owned()));
    h.run_steps(3);
    h.get_by_label(OPEN_FAILED);
    assert_eq!(h.query_all_by_label_contains("the file is not JSON").count(), 0);
    let rows = collect(&h.state().state);
    assert!(rows.iter().any(|r| r.cause.contains("broken.mch") && r.cause.contains("the file is not JSON")), "{rows:?}");
    // A re-read of the catalogue drops it: the field holds one entry at most.
    h.state_mut().state.machines_pane.list = None;
    h.run_steps(3);
    assert!(h.state().state.machines_pane.open_error.is_none(), "a re-read clears the open error");
}

#[test]
fn the_editor_keeps_its_reasons_for_the_issues_card_and_drops_them_on_close() {
    let mut h = harness();
    h.run_steps(10);
    open(&mut h);
    let path = std::env::temp_dir().join(format!("camcraft_6300_draft_{}.mch", std::process::id()));
    std::fs::write(&path, BAD).expect("write the fixture file");
    let src = camcraft_app::machine::library::MachineSource::File(path.clone());
    let draft = camcraft_app::machine::draft::MachineDraft::open(&src);
    let _ = std::fs::remove_file(&path);
    let draft = draft.expect("the refused file still opens as a draft");
    h.state_mut().state.machines_pane.editor = Some(MachineFileEditor::new(draft));
    h.run_steps(3);
    let n = h.state().state.machines_pane.editor.as_ref().map_or(0, |e| e.reasons.len());
    assert!(n >= 1, "the draft's refusals are cached");
    h.run_steps(5);
    let again = h.state().state.machines_pane.editor.as_ref().map_or(0, |e| e.reasons.len());
    assert_eq!(n, again, "replaced each frame, never appended");
    // A refusal of a value that the file held shows a word, not the reason.
    assert!(h.query_all_by_label_contains(LOADED_REFUSED).count() >= 1, "a loaded refusal shows the state word");
    assert_eq!(h.query_all_by_label_contains(WHY).count(), 0, "no reason text in the editor");
    let rows = collect(&h.state().state);
    let first = h.state().state.machines_pane.editor.as_ref().and_then(|e| e.reasons.first().cloned()).unwrap_or_default();
    assert!(rows.iter().any(|r| r.cause.starts_with("Machine editor:") && r.cause.contains(&first)), "{rows:?}");
    if let Some(e) = h.state_mut().state.machines_pane.editor.as_mut() {
        e.save_error = Some("disk full".to_owned());
    }
    let rows = collect(&h.state().state);
    assert!(rows.iter().any(|r| r.cause.contains("disk full")));
    h.state_mut().state.machines_pane.editor = None;
    let rows = collect(&h.state().state);
    assert!(rows.iter().all(|r| !r.cause.starts_with("Machine editor:")), "closing the editor drops its rows");
}

/// Flow slice 52f: the state word of a refused value is a link; a click opens
/// the Issues card at the row of that refusal. Before the click no row is
/// marked.
#[test]
fn the_refused_word_opens_the_issues_card_at_its_row() {
    let mut h = harness();
    h.run_steps(10);
    open(&mut h);
    let path = std::env::temp_dir().join(format!("camcraft_52f_link_{}.mch", std::process::id()));
    std::fs::write(&path, BAD).expect("write the fixture file");
    let src = camcraft_app::machine::library::MachineSource::File(path.clone());
    let draft = camcraft_app::machine::draft::MachineDraft::open(&src);
    let _ = std::fs::remove_file(&path);
    h.state_mut().state.machines_pane.editor = Some(MachineFileEditor::new(draft.expect("the refused file opens as a draft")));
    h.run_steps(3);
    assert!(h.state().state.issues_view.selected.is_none());
    let first = h.state().state.machines_pane.editor.as_ref().and_then(|e| e.reasons.first().cloned()).expect("a reason");
    let cause = super::super::super::issues_card::machine_reasons::editor_cause(&first);
    h.query_all_by_label(LOADED_REFUSED).next().expect("the word").scroll_to_me();
    h.run_steps(3);
    h.query_all_by_label(LOADED_REFUSED).next().expect("the word").click();
    h.run_steps(6);
    assert_eq!(h.state().state.issues_view.selected.as_deref(), Some(cause.as_str()), "the card opens at the row");
    assert!(collect(&h.state().state).iter().any(|r| r.cause == cause), "that row is in the card");
}

#[test]
fn libs_red_s8_stale_machine_cannot_restore_the_spindle_limit() {
    use camcraft_app::machine::{Kind, draft::MachineDraft, library::MachineSource};
    let dir = std::env::temp_dir().join(format!("camcraft-stale-machine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut b = MachineDraft::blank(Kind::Mill);
    let limit = |d: &mut MachineDraft, rpm: u32| {
        d.value_mut()["kinematics"]["default"]["parts"][0]["parts"][3]["spindle"]["max_speed"] = rpm.into();
    };
    limit(&mut b, 9000);
    let path = b.save_as(Some(&dir), "shop", false).expect("initial mill");
    let mut a = MachineDraft::open(&MachineSource::File(path.clone())).expect("open second draft");
    limit(&mut b, 4500);
    b.save().expect("lower speed");
    let before = std::fs::read(&path).unwrap();
    a.value_mut()["general"]["model"] = "Workshop".into();
    let mut ordinary = a.clone();
    let save_as = a.save_as(Some(&dir), "shop", false);
    let save = ordinary.save();
    assert!(save_as.is_err() && save.is_err(), "stale writes: {save_as:?}, {save:?}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn replace_machine_checks_the_file_seen_by_save_as() {
    use camcraft_app::machine::{Kind, draft::MachineDraft, store::SaveError};
    let dir = std::env::temp_dir().join(format!("camcraft-stale-replace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("shop.mch");
    std::fs::write(&path, "{}").unwrap();
    let mut draft = MachineDraft::blank(Kind::Mill);
    assert!(matches!(draft.save_as(Some(&dir), "shop", false), Err(SaveError::Exists(_))));
    std::fs::write(&path, "other window").unwrap();
    assert!(matches!(draft.save_as(Some(&dir), "shop", true), Err(SaveError::Changed(_))));
    assert_eq!(std::fs::read_to_string(path).unwrap(), "other window");
    assert!(draft.dirty);
    draft.save_as(Some(&dir), "fresh", false).unwrap();
    draft.save().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}
