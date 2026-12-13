//! Throwaway evidence render for #6300 slice A. Not committed.
use super::*;

#[test]
fn shots_6300() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let out = std::path::PathBuf::from("shots6300");
    let _ = std::fs::create_dir_all(&out);
    for (w, hh, tag) in [(1366.0, 768.0, "wide"), (1280.0, 720.0, "720")] {
        let mut h = Harness::builder().with_size(Vec2::new(w, hh)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(4);
        h.state_mut().state.pending.push_back(crate::state::CommandKind::OpenProjectFile(std::path::PathBuf::from("missing/part.camproj")));
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}_bar.png"))).expect("save");
        super::issues_card::open_card(&mut h);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}_card.png"))).expect("save");
    }
}
