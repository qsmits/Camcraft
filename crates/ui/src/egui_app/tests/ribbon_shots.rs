//! THROWAWAY harness (never committed): the ribbon screenshots of flow slice
//! 21 and the pointer walk Face, Drill, Pocket. Provenance: our own rig.

use std::path::PathBuf;

use egui::accesskit::Role;
use egui::{ColorImage, TextureOptions};
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};

use super::super::world;
use super::*;
use crate::viewport::View3D;

fn out_dir() -> PathBuf {
    let d = super::guide_projects::workspace_root().join("walk-out");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn status(h: &Harness<'static, ShellUi>) -> String {
    h.state().state.status.to_string()
}

/// Render the shell with the real 3D view in its viewport and write the PNG.
fn shot(h: &mut Harness<'static, ShellUi>, file: &str) {
    h.run_steps(3);
    let _gpu_lock = crate::headless_gpu::gpu_guard();
    match crate::headless_gpu::device() {
        Ok(gpu) => {
            let sh = &mut h.state_mut();
            let [w, height] = sh.viewport_points.map(|n| n.max(1.0).round() as u32);
            let mut view = View3D::new(&gpu.device, super::super::shell::VIEW3D_FORMAT, w, height);
            let scene = world::collect(&sh.state);
            view.set_document(&gpu.device, &gpu.queue, &scene.parts);
            view.set_overlay(&gpu.device, &gpu.queue, &scene.overlay.flat());
            view.set_arrows(&gpu.device, &gpu.queue, &scene.arrows.flat());
            view.set_marks(&gpu.device, &gpu.queue, &scene.marks.flat());
            let (vw, vh) = view.extent();
            let mvp = sh.state.cam.mvp(f64::from(vw.max(1)) / f64::from(vh.max(1)));
            let mut enc = gpu
                .device
                .create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("flow-walk-3d") });
            view.render(&gpu.queue, &mut enc, &mvp, sh.state.cam.eye_f32(), sh.state.display);
            gpu.queue.submit([enc.finish()]);
            if let Some((rgba, rw, rh)) = view.snapshot_rgba(&gpu.device, &gpu.queue) {
                let img = ColorImage::from_rgba_unmultiplied([rw as usize, rh as usize], &rgba);
                if let Some(tex) = sh.viewport_tex.as_mut() {
                    tex.set(img, TextureOptions::LINEAR);
                }
            }
        }
        Err(e) => println!("WALK note: no headless GPU ({e}), the viewport is the stand-in"),
    }
    h.run_steps(2);
    let Ok(full) = h.render() else {
        println!("WALK {file}: render FAILED");
        return;
    };
    let mut png = Vec::new();
    let enc = PngEncoder::new_with_quality(&mut png, CompressionType::Best, FilterType::Adaptive);
    if enc.write_image(full.as_raw(), full.width(), full.height(), image::ExtendedColorType::Rgba8).is_err() {
        println!("WALK {file}: encode FAILED");
        return;
    }
    let path = out_dir().join(file);
    let ok = std::fs::write(&path, &png).is_ok();
    println!("WALK {file} ({}x{}, {} bytes, written {ok}) status: {}", full.width(), full.height(), png.len(), status(h));
}

fn press(h: &mut Harness<'static, ShellUi>, label: &str) {
    let at = h
        .query_all_by_role_and_label(Role::Button, label)
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap_or_else(|| panic!("no button {label}"))
        .rect()
        .center();
    set_pos(h, at);
    button_at(h, egui::PointerButton::Primary, at, true);
    button_at(h, egui::PointerButton::Primary, at, false);
    h.run_steps(3);
    let row = super::ribbon_kit_row::drawn(h);
    println!("SHOT press {label} at {at:?}: {} | row {} buttons", h.state().state.status.to_string(), row.cells.len());
}

fn settle(h: &mut Harness<'static, ShellUi>) {
    h.run_steps(2);
    h.state_mut().state.settle();
    h.run_steps(3);
}

fn doc(size: Vec2, machine: Option<&str>) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).build_ui_state(frame, ShellUi::fresh());
    h.run_steps(4);
    let part = super::guide_projects::workspace_root().join("testdata/models/filleted_block.step");
    h.state_mut().state.pending.push_back(CommandKind::ImportFile(part));
    settle(&mut h);
    if h.query_all_by_label(crate::egui_app::stock_page::USE_STOCK).next().is_none() {
        press(&mut h, "Setup");
    }
    if let Some(n) = h.query_all_by_label(crate::egui_app::stock_page::USE_STOCK).next() {
        n.click();
    }
    settle(&mut h);
    if let Some(m) = machine {
        h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine(m.to_owned()));
        settle(&mut h);
    }
    // Tools for every kind of this machine, so that the row is live.
    for t in ["EM-1000-4FL", "DR-0680", "BN-0600", "EDM-W025", "TN-1600-0R8", "GT-0200", "TD-0866-60", "FG-0600-04", "BR-1000"] {
        match camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == t) {
            Some((n, tool)) => h.state_mut().state.pending.push_back(CommandKind::AddCatalogTool { name: n.into(), tool }),
            None => println!("SHOT no catalog tool {t}"),
        }
    }
    settle(&mut h);
    let st = &h.state().state;
    println!("SHOT doc {size:?} machine {:?} kind {:?} setups {:?}", camcraft_app::machine::of(&st.world).0, camcraft_app::machine::kind_of(&st.world), camcraft_app::setup::names(&st.world));
    h
}

fn shell(size: Vec2) -> &'static str {
    if size.x > 1500.0 { "1920" } else { "1366" }
}

fn describe(h: &Harness<'static, ShellUi>) {
    let row = super::ribbon_kit_row::drawn(h);
    for g in &row.groups {
        println!("SHOT group {} rect {:?} shown {} of {}", g.title, g.rect, g.shown, g.cmds.len());
    }
    for c in &row.cells {
        println!("SHOT cell {:?} w {:.1} x {:.1}..{:.1}", panes::text_of(c.cmd), c.rect.width(), c.rect.left(), c.rect.right());
    }
}

#[test]
fn ribbon_shots() {
    for size in [Vec2::new(1366.0, 768.0), Vec2::new(1920.0, 1080.0)] {
        let w = shell(size);
        for (name, machine) in [
            ("1-mill", Some("Fehlmann Picomax 55 (iTNC 530)")),
            ("2-wire-edm", Some("AGIECUT Classic 2S")),
            ("3-lathe", Some("Lathe")),
            ("5-no-machine", None),
            ("6-rotary", Some("Tilt-head 5-axis")),
            ("7-mill-turn", Some("Mill-turn")),
        ] {
            let machine = machine.map(|m| {
                camcraft_app::posting::MACHINES.iter().map(|(n, _)| *n).find(|n| n.to_lowercase().contains(&m.to_lowercase())).unwrap_or_else(|| {
                    panic!("no machine {m}: {:?}", camcraft_app::posting::MACHINES.iter().map(|(n, _)| *n).collect::<Vec<_>>())
                })
            });
            let mut h = doc(size, machine);
            describe(&h);
            shot(&mut h, &format!("{w}-{name}.png"));
            if name == "1-mill" {
                let label = if w == "1366" { "More 2D operations" } else { "2D group" };
                press(&mut h, label);
                shot(&mut h, &format!("{w}-4-more-open.png"));
                h.key_press(egui::Key::Escape);
                h.run_steps(2);
                press(&mut h, "Generate menu");
                h.run_steps(4);
                shot(&mut h, &format!("{w}-8-generate-menu.png"));
            }
            if name == "2-wire-edm" {
                h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
                settle(&mut h);
                press(&mut h, "Setup group");
                describe(&h);
                shot(&mut h, &format!("{w}-9-two-setups.png"));
            }
        }
    }
}

/// Face, then Drill, then Pocket, each with one pointer click from the row.
#[test]
fn ribbon_walk() {
    let mut h = doc(Vec2::new(1366.0, 768.0), Some("Fehlmann Picomax 55 (iTNC 530)"));
    for t in ["DR-0800"] {
        if let Some((n, tool)) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == t) {
            h.state_mut().state.pending.push_back(CommandKind::AddCatalogTool { name: n.into(), tool });
        }
    }
    settle(&mut h);
    println!("WALK tools {:?}", h.state().state.tool_names());
    for (n, label) in [(1, "Face"), (2, "Drill"), (3, "Pocket")] {
        let before: Vec<_> = super::ribbon_kit_row::drawn(&h).cells.iter().map(|c| c.rect).collect();
        press(&mut h, label);
        settle(&mut h);
        let after: Vec<_> = super::ribbon_kit_row::drawn(&h).cells.iter().map(|c| c.rect).collect();
        println!("WALK {label}: target {:?}, row unchanged {}, status {}", h.state().state.ui_target, before == after, h.state().state.status.to_string());
        assert_eq!(before, after);
        shot(&mut h, &format!("walk-{n}-{}.png", label.to_lowercase()));
    }
}
