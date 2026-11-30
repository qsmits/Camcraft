//! #4797: every floating window draws through the one window component
//! (`window_chrome::window`), so all windows share one frame, one shadow and
//! one title look. The tests assert the shared frame and the call sites, not
//! pixels.
//! Gate map: covers ui::egui_app::window_chrome, ui::egui_app::settings_window,
//! ui::egui_app::tool_library_dialog.
//! Provenance: our own structural tests; no vendor material.

use std::path::{Path, PathBuf};

use super::super::window_chrome;

/// The shared frame takes fill, hairline, radius and shadow from the theme
/// visuals; no window sets a shadow of its own.
#[test]
fn window_frame_takes_its_shadow_from_the_visuals() {
    let ctx = egui::Context::default();
    let v = ctx.global_style().visuals.clone();
    let f = window_chrome::frame(&ctx);
    assert_eq!(f.shadow, v.window_shadow, "the shared frame uses the window shadow of the visuals");
    assert_ne!(f.shadow, egui::Shadow::NONE, "windows keep the shadow that Settings has");
    assert_eq!(f.fill, v.window_fill);
    assert_eq!(f.stroke, v.window_stroke);
    assert_eq!(f.corner_radius, v.window_corner_radius);
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
        if p.is_dir() {
            if name != "tests" {
                rust_files(&p, out);
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") && !name.ends_with("_tests.rs") {
            out.push(p);
        }
    }
}

/// No code outside `window_chrome.rs` starts an `egui::Window` itself: each
/// window goes through `window_chrome::window`, so none can keep a frame or
/// shadow of its own.
#[test]
fn every_window_is_built_by_the_shared_component() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    assert!(files.len() > 50, "the scan found the UI sources");
    let needle = ["Window", "::new("].concat();
    let mut strays = Vec::new();
    for f in files {
        if f.ends_with("window_chrome.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        for (i, line) in text.lines().enumerate() {
            let t = line.trim_start();
            if t.starts_with("//") {
                continue;
            }
            if line.contains(&needle) && !line.contains("ViewportWindow") {
                strays.push(format!("{}:{}", f.display(), i + 1));
            }
        }
    }
    assert!(strays.is_empty(), "windows built outside window_chrome::window: {strays:?}");
}
