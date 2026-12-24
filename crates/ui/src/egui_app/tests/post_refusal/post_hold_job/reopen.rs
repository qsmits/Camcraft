//! #7054 S4: a dialog that opens holds the program again. Nothing that the
//! window compares sees the text of the user's own post file, so an answer
//! from before the opening may be about another script.
//! Gate map: covers ui::post_job::hold, ui::state_per_op.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;
use camcraft_app::posting;

/// The user's post file changes on the disk between two dialogs, from a
/// good script to a broken one and back: the line is about the file as it
/// is, on the job and in the window.
#[test]
fn a_reopened_dialog_reads_the_post_file_again() {
    let good = posting::builtin_post_text("Fanuc").expect("the shipped post");
    let bad = format!("{good}\nfunction onSection() {{ throw new Error(\"broken\"); }}\n");
    for background in [true, false] {
        for order in [[true, false], [false, true]] {
            let mut h = postable();
            h.state_mut().state.post_jobs.background = background;
            let file = std::env::temp_dir().join(format!("camcraft-7054-reopen-{}.cps", std::process::id()));
            std::fs::write(&file, good).expect("script");
            let post = camcraft_app::schema::PostRef::File(file.to_string_lossy().into_owned());
            posting::post_set(&h.state_mut().state.world, &post);
            for ok in order {
                std::fs::write(&file, if ok { good } else { bad.as_str() }).expect("script");
                open(&mut h);
                settle_hold(&mut h);
                let passed = line(&h) == "Verification: passed";
                assert_eq!(passed, ok, "background {background}, {order:?}, the file is good: {ok}: {}", line(&h));
                assert_eq!(hold_rows(&h), usize::from(!ok), "the card agrees");
                h.state_mut().state.post_dialog = None;
                h.run_steps(2);
            }
            let _ = std::fs::remove_file(&file);
        }
    }
}

/// A hold that still runs for the closed dialog read the older file: its
/// answer is not the one of the new dialog.
#[test]
fn a_reopened_dialog_drops_the_hold_of_the_closed_one() {
    let mut h = postable();
    let release = gate(&mut h);
    open(&mut h);
    until_running(&mut h);
    h.state_mut().state.post_dialog = None;
    h.run_steps(2);
    background(&mut h, LONG);
    open(&mut h);
    assert!(!h.state().state.post_jobs.hold.running(), "the older hold is dropped");
    drop(release);
    assert_eq!(line(&h), "Verification: checking");
    h.state_mut().state.post_jobs.hold.debounce = Duration::ZERO;
    settle_hold(&mut h);
    assert_eq!((starts(&h), line(&h).as_str()), (2, "Verification: passed"));
}

/// A byte change with identical file metadata while the hold runs must be
/// observed at landing, before an answer for the previous copy is retained.
#[test]
fn changed_script_discards_a_late_hold() {
    let mut h = postable();
    let file = std::env::temp_dir().join(format!("camcraft-late-hold-{}.cps", std::process::id()));
    let good = posting::builtin_post_text("Fanuc").unwrap();
    std::fs::write(&file, format!("{good}\n// A")).unwrap();
    let time = file.metadata().unwrap().modified().unwrap();
    let post = camcraft_app::schema::PostRef::File(file.to_string_lossy().into_owned());
    posting::post_set(&h.state().state.world, &post);
    let release = gate(&mut h);
    open(&mut h);
    until_running(&mut h);
    std::fs::write(&file, format!("{good}\n// B")).unwrap();
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(time).unwrap();
    assert_eq!(file.metadata().unwrap().modified().unwrap(), time);
    drop(release);
    let st = &mut h.state_mut().state;
    for _ in 0..3000 {
        st.advance_hold();
        if !st.post_jobs.hold.running() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    std::fs::remove_file(file).unwrap();
    assert!(!st.post_jobs.hold.running());
    assert!(st.post_jobs.hold.reading().is_none(), "retained a verdict for an older script");
}

/// A refused post brings the window back. The script on the disk can be
/// another one than the check read: an earlier "passed" is not kept for it.
#[test]
fn a_window_that_a_refusal_brings_back_keeps_no_earlier_pass() {
    let good = posting::builtin_post_text("Fanuc").expect("the shipped post");
    let mut h = postable();
    let at = |end: &str| std::env::temp_dir().join(format!("camcraft-7054-back-{}.{end}", std::process::id()));
    std::fs::write(at("cps"), good).expect("script");
    posting::post_set(&h.state_mut().state.world, &camcraft_app::schema::PostRef::File(at("cps").to_string_lossy().into_owned()));
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!(line(&h), "Verification: passed");
    // The script breaks while the post checks.
    let (release, rx) = mpsc::channel::<()>();
    let st = &mut h.state_mut().state;
    st.post_jobs.before = Some(Box::new(move || { let _ = rx.recv(); }));
    st.pending.push_back(CommandKind::ApplyPostDialog { edit: Default::default(), post_path: Some(at("nc")), per_op_dir: None, program_prefix: None });
    st.drain_actions();
    assert!(st.post_jobs.busy() && st.post_dialog.is_none(), "the post checks: {}", *st.status);
    std::fs::write(at("cps"), format!("{good}\nfunction onSection() {{ throw new Error(\"broken\"); }}\n")).expect("script");
    drop(release);
    st.settle();
    let written = at("nc").exists();
    let _ = (std::fs::remove_file(at("cps")), std::fs::remove_file(at("nc")));
    assert!(!written && st.post_dialog.is_some(), "refused, and the window is back: {}", *st.status);
    assert!(st.post_jobs.hold.reading().is_none(), "the pass was of the earlier script");
}

/// A reading holds for its key and for its stamp, each on its own. A new
/// session file moves the key and not the stamp.
#[test]
fn a_reading_of_another_key_is_not_shown() {
    let mut h = postable();
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!((starts(&h), line(&h).as_str()), (1, "Verification: passed"));
    let stamp = h.state().state.post_stamp();
    let text = posting::builtin_post_text("Fanuc").expect("the shipped post");
    camcraft_app::session_files::add_post("key-only.cps", text).expect("a session file");
    assert_eq!(h.state().state.post_stamp(), stamp, "the stamp does not see it");
    settle_hold(&mut h);
    // A document with a session file has no copy: its check runs in the window.
    assert_eq!(starts(&h) + in_window(&h), 2, "another key: the check runs again");
}

/// The same key with another stamp: the reading is of another document.
#[test]
fn a_reading_of_another_stamp_is_not_shown() {
    let mut h = postable();
    open(&mut h);
    settle_hold(&mut h);
    assert_eq!((starts(&h), line(&h).as_str()), (1, "Verification: passed"));
    h.state_mut().state.post_jobs.hold.forge_stamp();
    settle_hold(&mut h);
    assert_eq!(starts(&h), 2, "another stamp: the check runs again");
}
