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
