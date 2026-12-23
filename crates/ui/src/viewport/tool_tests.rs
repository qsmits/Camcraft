//! The running tool of a playback in its own buffers: what uploads it again,
//! what takes it out of the picture, and that the picture is the one of a tool
//! that is a part of the document.
//! Gate map: covers ui::viewport::tool, ui::egui_app::scene_gate, ui::egui_app::world.
//! Provenance: our own pins over the seeded document.

use camcraft_app::model;

use crate::egui_app::{scene_gate::{Changed, SceneGate}, world};
use crate::state::{CommandKind, DisplayMode, Sim, State};
use crate::viewport::{Camera, View3D};

/// The seed with its simulation open at `t`.
fn playing(t: f64) -> State {
    let mut state = State::new();
    world::seed(&mut state);
    state.drain_actions();
    at(&mut state, t);
    state
}

fn at(state: &mut State, t: f64) {
    state.sim = Some(Sim { t, playing: false, speed: 1.0 });
    state.drain_actions();
    crate::egui_app::shell::cached_script(state);
}

fn run(state: &mut State, command: CommandKind) {
    state.pending.push_back(command);
    state.drain_actions();
    crate::egui_app::shell::cached_script(state);
}

#[test]
fn only_a_change_of_the_tool_uploads_it() {
    let mut state = playing(1.0);
    let mut gate = SceneGate::default();
    let mut next = |state: &State| -> (Changed, Option<f32>) {
        let scene = world::collect(state);
        let top = scene.tool.as_ref().map(|t| t.verts.iter().map(|v| v[2]).fold(f32::MIN, f32::max));
        (gate.changed(&scene), top)
    };
    let (first, top) = next(&state);
    assert!(first.tool && first.document && top.is_some());
    let still = Changed { document: false, overlay: false, tool: false };
    assert_eq!(next(&state).0, still, "a still frame uploads nothing");
    at(&mut state, 2.0);
    let moved = next(&state).0;
    assert!(moved.tool && !moved.document, "a frame of the playback uploads the tool alone: {moved:?}");

    // A longer holder: the drawn tool has the holder and its stack in it.
    let name = model::operation_of(&state.world, &model::find_by_name(&state.world, "Contour1").expect("the seed")).expect("an operation").tool;
    let mut tool = model::tool_of(&state.world, &model::find_by_name(&state.world, &name).expect("a tool")).expect("a tool");
    let before = next(&state).1.expect("a tool");
    tool.holder_len += 25.0;
    run(&mut state, CommandKind::ChangeTool { name, tool });
    let (changed, after) = next(&state);
    assert!(changed.tool && (after.expect("a tool") - before - 25.0).abs() < 1e-3, "another tool is drawn at once: {after:?} after {before}");

    // The vertices have no colour: the theme is in the pass's uniform.
    run(&mut state, CommandKind::SelectTheme(camcraft_app::schema::ThemeRef::Named("light".into())));
    assert!(!next(&state).0.tool, "a theme needs no upload");

    state.sim = None;
    let (closed, top) = next(&state);
    assert!(closed.tool && top.is_none(), "closed: the tool leaves the picture");
    at(&mut state, 1.0);
    assert!(next(&state).0.tool, "and comes back");
    run(&mut state, CommandKind::NewDocument);
    let (other, top) = next(&state);
    assert!(other.tool && other.document && top.is_none(), "a second document has no tool of the first");
}

/// The same pixels as with the tool as a part of the document, in each display
/// mode that shows the tool's own edges alone, and none of it once it is gone.
#[test]
fn the_picture_is_the_one_of_a_tool_in_the_document() {
    let Some(gpu) = crate::headless_gpu::test_gpu("viewport_tool").unwrap_or_else(|e| panic!("{e}")) else {
        eprintln!("viewport_tool: no adapter - skipped");
        return;
    };
    let state = playing(2.0);
    let mut scene = world::collect(&state);
    let tool = scene.tool.take().expect("a tool");
    let cam = Camera::frame([30.0, 30.0, 30.0], 70.0).toward([0.7, -1.2, 0.6]);
    let shot = |view: &View3D, display: DisplayMode| {
        let mut enc = gpu.device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("tool") });
        view.render(&gpu.queue, &mut enc, &cam.mvp(320.0 / 240.0), cam.eye_f32(), display);
        gpu.queue.submit([enc.finish()]);
        view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback").0
    };
    let view = || View3D::new(&gpu.device, crate::egui_app::shell::VIEW3D_FORMAT, 320, 240);
    let (mut apart, mut whole) = (view(), view());
    apart.set_document(&gpu.device, &gpu.queue, &scene.parts);
    let modes = [DisplayMode::Shaded, DisplayMode::ShadedEdges, DisplayMode::Wireframe];
    let without: Vec<_> = modes.iter().map(|m| shot(&apart, *m)).collect();
    apart.set_tool(&gpu.device, &gpu.queue, Some(&tool));
    scene.parts.push(tool);
    whole.set_document(&gpu.device, &gpu.queue, &scene.parts);
    for (mode, bare) in modes.into_iter().zip(&without) {
        let (a, b) = (shot(&apart, mode), shot(&whole, mode));
        let differ = a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x.iter().zip(*y).any(|(x, y)| x.abs_diff(*y) > 2)).count();
        assert_eq!(differ, 0, "{mode:?}: pixels that differ");
        assert_ne!(&a, bare, "{mode:?}: the tool is in the picture");
    }
    apart.set_tool(&gpu.device, &gpu.queue, None);
    assert!(!apart.has_tool());
    for (mode, bare) in modes.into_iter().zip(&without) {
        assert_eq!(&shot(&apart, mode), bare, "{mode:?}: nothing of it is left");
    }
}
