//! throwaway evidence for #7555 (not committed)
use camcraft_app::schema::ThemeRef;
use egui::accesskit::Role;

use super::*;

#[test]
#[ignore = "evidence generator"]
fn render_menus_7555() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_7555_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let prefix = std::env::var("CAMCRAFT_7555_PREFIX").unwrap_or_else(|_| "after".into());
    for theme in ["dark", "light"] {
        for menu in ["View", "Edit"] {
            let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
            h.state_mut().state.pending.push_back(CommandKind::SelectTheme(ThemeRef::Named(theme.into())));
            h.run_steps(4);
            h.get_by_role_and_label(Role::Button, &format!("{menu} menu")).click();
            h.run_steps(4);
            h.render().expect("render").save(out.join(format!("{prefix}-{theme}-{}.png", menu.to_lowercase()))).expect("save");
        }
    }
}
