//! Wip: the playback of a project with two setups, drawn by a real adapter.
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_wgpu::wgpu;
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};

use super::*;
use crate::state::{Sim, State};
use crate::viewport::{Camera, View3D};

type Eye = Option<crate::trace::eye::StockEye>;

fn ms(a: Instant) -> f64 { a.elapsed().as_secs_f64() * 1e3 }

/// One frame as the window draws it, with its upload gate. Milliseconds: the
/// commands, the scene, the gate, the document upload, the drawing.
fn draw(st: &mut State, view: &mut View3D, eye: &mut Eye, gpu: &crate::headless_gpu::TestGpu, gate: &mut crate::egui_app::scene_gate::SceneGate) -> ([f64; 5], bool, usize) {
    let mut out = [0.0; 5];
    let a = Instant::now();
    st.drain_actions();
    out[0] = ms(a);
    let a = Instant::now();
    let s = crate::egui_app::world::collect(st);
    out[1] = ms(a);
    let a = Instant::now();
    let changed = gate.changed(&s);
    out[2] = ms(a);
    let a = Instant::now();
    if changed.document {
        view.set_document(&gpu.device, &gpu.queue, &s.parts);
        view.set_shade(&gpu.device, &gpu.queue, &s.shade);
    }
    if changed.tool {
        view.set_tool(&gpu.device, &gpu.queue, s.tool.as_ref());
    }
    let solids = ms(a);
    if changed.overlay {
        view.set_overlay(&gpu.device, &gpu.queue, &s.overlay.flat());
    }
    out[3] = ms(a);
    out[0] = solids;
    let a = Instant::now();
    let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sheet") });
    crate::play_setup::seen_mut(st, |st| crate::egui_app::view_pass::encode(st, view, eye, &gpu.device, &gpu.queue, &mut enc, 1.0));
    gpu.queue.submit([enc.finish()]);
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    out[4] = ms(a);
    (out, changed.document, s.parts.iter().filter(|p| p.stock).map(|p| p.verts.len()).sum())
}

/// Whether the stock of this moment is there.
fn ready(st: &State) -> bool {
    crate::incoming_view::calculating(st).is_none() && st.field_view.is_some() && !crate::play_precalc::holds_playhead(st)
}

#[test]
fn sheet_gpu() {
    let out = super::guide_projects::workspace_root().join("walk-out");
    std::fs::create_dir_all(&out).expect("out");
    let mut st = State::new();
    st.pending.push_back(CommandKind::OpenProjectFile(super::guide_projects::workspace_root().join("walks/two-setups-flipped.camproj")));
    st.settle();
    println!("GPU opened {}", *st.status);
    let names: Vec<String> = camcraft_app::setup::operation_order(&st.world).into_iter().map(|(n, _)| n).collect();
    for n in &names {
        let r = camcraft_app::commands::GenerateOperation::new(&st.world, n).map(|c| st.history.execute(&st.world, c));
        println!("GPU generated {n} {:?}", r.err().map(|e| e.to_string()));
    }
    st.doc_version += 1;
    let sc = Arc::new(crate::egui_app::shell::sim_script(&st));
    println!("GPU program {:.1} s, operations {:?}", sc.total, sc.ops);
    let mut start = vec![f64::NAN; sc.ops.len()];
    for (i, s) in sc.segs.iter().enumerate() {
        if start[s.op].is_nan() { start[s.op] = if i == 0 { 0.0 } else { sc.cum[i - 1] }; }
    }
    println!("GPU starts {start:?}");
    st.sim_script_cache = Some((st.doc_version, Arc::clone(&sc)));
    let gpu = crate::headless_gpu::test_gpu("sheet_gpu").expect("gpu").expect("an adapter");
    println!("GPU adapter {:?}", gpu.device.adapter_info());
    let fmt = crate::egui_app::shell::VIEW3D_FORMAT;
    let mut view = View3D::new(&gpu.device, fmt, 1200, 760);
    let mut eye: Eye = Some(crate::trace::eye::StockEye::new(&gpu.device, fmt).expect("eye"));
    let mut gate = crate::egui_app::scene_gate::SceneGate::default();
    st.cam = Camera::frame([0.0, -5.0, 7.0], 55.0).toward([0.55, -1.0, 0.75]);
    for from in [2.0, 18.0, 28.0, 36.0] {
        st.sim = Some(Sim { t: from, playing: false, speed: 1.0 });
        let wait = Instant::now();
        loop {
            draw(&mut st, &mut view, &mut eye, &gpu, &mut gate);
            if (ready(&st) && wait.elapsed() > Duration::from_millis(700)) || wait.elapsed() > Duration::from_secs(60) { break; }
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut rows: Vec<[f64; 5]> = Vec::new();
        let (mut uploads, mut size) = (0, 0);
        for i in 0..60 {
            st.sim = Some(Sim { t: from + f64::from(i) / 30.0, playing: true, speed: 1.0 });
            let (row, up, n) = draw(&mut st, &mut view, &mut eye, &gpu, &mut gate);
            rows.push(row);
            uploads += usize::from(up);
            size = n;
        }
        let mid = |k: usize| { let mut v: Vec<f64> = rows.iter().map(|r| r[k]).collect(); v.sort_by(f64::total_cmp); v[v.len() / 2] };
        println!("GPU split from {from} s: solids upload {:.2}, scene {:.2}, gate {:.2}, upload with lines {:.2}, draw {:.2} ms (middle of 60); {uploads} document uploads; {size} stock vertices; field {:?}", mid(0), mid(1), mid(2), mid(3), mid(4), st.field_view.as_ref().map(|r| r.as_ref().err().cloned()));
    }
}
