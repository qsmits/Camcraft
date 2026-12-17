//! Throwaway evidence for #6300 rest (not committed).
use super::*;
use crate::egui_app::dialog_tests::{face, opened};
use camcraft_app::operation::OpParams;

#[test]
#[ignore = "evidence generator"]
fn render_6300_rest_evidence() {
    for theme in ["dark", "light"] {
        let mut st = opened(face());
        let name = st.op_ui.name.clone();
        if let OpParams::Face { plunge_feed, .. } = &mut st.op_ui.params {
            *plunge_feed = -5.0;
        }
        st.ui_target = UiTarget::Operation(name);
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
        h.state_mut().state = st;
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        h.run_steps(10);
        let out = std::path::PathBuf::from(std::env::var_os("CAMCRAFT_6302_SHOTS_OUT").unwrap_or_else(|| "shots".into()));
        let _ = std::fs::create_dir_all(&out);
        let _gpu = crate::headless_gpu::gpu_guard();
        h.render().expect("render").save(out.join(format!("{theme}_1366_op_refused.png"))).expect("save");
    }
}
