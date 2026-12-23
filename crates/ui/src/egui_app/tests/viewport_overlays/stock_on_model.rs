//! A stock whose top lies in the plane of the model's top (after a Face) is
//! drawn in one tint: the two surfaces have other triangles, so without a
//! depth bias each pixel took the one or the other (a patchy top).
//! Provenance: our own tests over our own renderer; no vendor material.
//! Gate map: covers ui::viewport::pipes.

use egui_wgpu::wgpu;

use camcraft_app::commands::{CreateSetup, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::*;
use crate::state::DisplayMode;
use crate::viewport::{Camera, View3D};

const SIDE: u32 = 400;

#[test]
fn a_stock_top_on_the_model_top_is_one_even_tint() {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -25.0, 0.0), Point3::new(30.0, 25.0, 20.0))));
    state.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(1.0, 2.0, -2.0), ..Default::default() };
    state.history.execute(w, SetStock::new(w, StockShape::Box { dx: 71.0, dy: 63.0, dz: 22.0 }, at).expect("stock"));
    let Some(gpu) = crate::headless_gpu::test_gpu("stock_on_model").unwrap_or_else(|e| panic!("{e}")) else { return };
    let cam = Camera::frame([0.0, 0.0, 10.0], 60.0).toward([-0.6, -0.7, 0.5]);
    let mut view = View3D::new(&gpu.device, crate::egui_app::shell::VIEW3D_FORMAT, SIDE, SIDE);
    view.set_document(&gpu.device, &gpu.queue, &world::collect(&state).parts);
    let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("stock-on-model") });
    view.render(&gpu.queue, &mut enc, &cam.mvp(1.0), cam.eye_f32(), DisplayMode::Shaded);
    gpu.queue.submit([enc.finish()]);
    let (rgba, ..) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
    let px = rgba.as_chunks::<4>().0;
    // Points of the model's top, away from its edges: neighbours have the same light.
    let of = |x: f64, y: f64| {
        let uv = crate::interact::project_uv(&cam.mvp(1.0), [x, y, 20.0]).expect("in view").map(|v| (v * SIDE as f32) as usize);
        px[uv[1] * SIDE as usize + uv[0]]
    };
    let mut worst = 0;
    for i in 0..40 {
        for j in 0..40 {
            let (x, y) = (-25.0 + f64::from(i) * 1.2, -20.0 + f64::from(j));
            let (a, b) = (of(x, y), of(x + 1.2, y));
            worst = worst.max((0..3).map(|k| (i32::from(a[k]) - i32::from(b[k])).abs()).max().unwrap_or(0));
        }
    }
    assert!(worst <= 6, "the top is patchy: neighbours differ by {worst}/255");
}
