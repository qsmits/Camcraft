//! THROWAWAY (SolidCraft full-look screenshots): not committed.
use camcraft_app::schema::ThemeRef;
use egui::accesskit::Role;

use super::*;

type H = Harness<'static, ShellUi>;

fn out() -> std::path::PathBuf {
    std::env::var_os("CAMCRAFT_SHOTS_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/shots-full"))
}

fn save(h: &mut H, theme: &str, name: &str) {
    h.run_steps(3);
    let img = h.render().expect("render");
    let dir = out();
    std::fs::create_dir_all(&dir).expect("dir");
    img.save(dir.join(format!("{name}-{theme}.png"))).expect("save");
}

fn shell(theme: &str) -> H {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .with_pixels_per_point(1.0)
        .with_accessibility_check(false)
        .build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.machines_pane.user_dir = Some(None);
    if theme == "light" {
        theme_set(&h.state_mut().state.world, &ThemeRef::Named("light".to_owned()));
    } else {
        theme_set(&h.state_mut().state.world, &ThemeRef::Dark);
    }
    h.run_steps(4);
    h
}

fn scene(theme: &str, name: &str, go: impl FnOnce(&mut H)) {
    let mut h = shell(theme);
    go(&mut h);
    save(&mut h, theme, name);
    theme_set(&h.state_mut().state.world, &ThemeRef::Dark);
    h.run_steps(1);
}

#[test]
fn shot_solidcraft_full() {
    let _gpu = super::super::gpu_test_lock::gpu_guard();
    let _g = snapshot_guard();
    for theme in ["dark", "light"] {
        scene(theme, "01-main", |h| {
            h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
            h.run_steps(3);
            crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
            h.run_steps(3);
        });
        scene(theme, "02-pocket", |h| {
            h.get_by_role_and_label(Role::Button, "Operation menu").click();
            h.run_steps(2);
            h.get_by_role_and_label(Role::Button, "Milling 2D").hover();
            h.run_steps(2);
            h.get_by_role_and_label(Role::Button, "Pocket").click();
            h.run_steps(4);
        });
        scene(theme, "03-tool-library", |h| {
            h.get_by_label("Tools").click();
            h.run_steps(4);
        });
        scene(theme, "04-post-dialog", |h| {
            h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
            h.run_steps(4);
        });
        scene(theme, "05-settings", |h| {
            h.get_by_role_and_label(Role::Button, super::super::settings_drop::SETTINGS).click();
            h.run_steps(5);
        });
    }
}
