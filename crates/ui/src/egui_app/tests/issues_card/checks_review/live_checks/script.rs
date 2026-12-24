//! Provenance: CamCraft first-traverse fixture and the shipped Klartext declaration.

use super::*;

/// Only the exact shipped bytes allow the high first traverse. Reopening
/// Post must recheck the same-length external copy even at the old mtime.
#[test]
fn changed_script_refreshes_checks_and_the_live_fixture_warning() {
    use crate::egui_app::post_dialog::PostDialogState;
    use camcraft_app::{operation, posting, schema::PostRef};
    let mut state = first_traverse_job(30.0, Some(50.0));
    let file = std::env::temp_dir().join(format!("camcraft-live-post-{}.cps", std::process::id()));
    let good = posting::builtin_post_text("Heidenhain Klartext").unwrap();
    std::fs::write(&file, good).unwrap();
    let time = file.metadata().unwrap().modified().unwrap();
    state.world.set(PostRef::File(file.to_string_lossy().into_owned()));
    let e = model::find_by_name(&state.world, "Face1").unwrap();
    let read = |s: &mut State| {
        let _draft = PostDialogState::open(s);
        let fixture = s.check_rows().into_iter().find(|r| r.check == checks::Check::Fixture).unwrap();
        let warnings = operation::first_traverse_entity_warnings_cached(&s.world, &e);
        let low = warnings.iter().any(|w| matches!(w, camcraft_app::verify::Warning::FirstTraverseLow { fixture: true, .. }));
        (fixture.verdict, OperationState::read(s, &e).word, low)
    };
    let before = read(&mut state);
    assert!(!before.2, "{before:?}");
    let edited = good.replacen("Original", "Modified", 1);
    assert_eq!(good.len(), edited.len());
    std::fs::write(&file, edited).unwrap();
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(time).unwrap();
    let after = read(&mut state);
    let live = operation::post_hold(&state.world, &e);
    std::fs::remove_file(file).unwrap();
    assert!(live.blocking > 0, "{live:?}");
    assert_eq!(after, (Verdict::Failed, Word::PostRefused, true));
}

/// Z9.5 is below the Z10 stock and a remote Z50 clamp. The post decides
/// which one limits the traverse. One warning survives in either case.
#[test]
fn changed_script_refreshes_the_stale_row_at_the_same_warning_count() {
    use crate::egui_app::{issues_card::stale_lines, op_page};
    use camcraft_app::{commands::EditOperationParams, posting, schema::PostRef};
    let mut state = first_traverse_job(9.5, Some(50.0));
    let file = std::env::temp_dir().join(format!("camcraft-stale-post-{}.cps", std::process::id()));
    let good = posting::builtin_post_text("Heidenhain Klartext").unwrap();
    std::fs::write(&file, good).unwrap();
    let w = &state.world;
    w.set(PostRef::File(file.to_string_lossy().into_owned()));
    let e = model::find_by_name(w, "Face1").unwrap();
    let mut params = model::operation_of(w, &e).unwrap().params;
    if let OpParams::Face { feed, .. } = &mut params {
        *feed = 1000.0;
    }
    state.history.execute(w, EditOperationParams::new(w, "Face1", params).unwrap());
    let read = || {
        let st = OperationState::read(&state, &e);
        assert_eq!(st.word, Word::Stale);
        let stamp = model::operation_of(w, &e).unwrap().stamp;
        let old_path = stale_lines::lines_of(&state, "Face1", stamp, st.warnings, st.moves);
        (st.warnings, old_path, op_page::status_text(&state, "Face1").2)
    };
    let before = read();
    std::fs::write(&file, format!("{good}\n// custom")).unwrap();
    let after = read();
    std::fs::remove_file(file).unwrap();
    assert_eq!(before.0, after.0);
    assert_ne!(before.2, after.2);
    assert_eq!(*after.1, after.2);
}
