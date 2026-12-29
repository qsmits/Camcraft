//! A fixture fades only when the up-to-date toolpath of the followed operation is known clear of it; a selected
//! fixture keeps its selection; the fade follows the playing, the open and the selected operation, in that
//! order; a hidden body is skipped; a faded body leaves the shadow and occlusion bodies.
//! Provenance: our own tests over our own scene.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, ImportModel, SetStock, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::FADED_CLASS;
use crate::egui_app::world;
use crate::state::{CommandKind, State, UiTarget};
use crate::viewport::{GpuPart, STRUCK_CLASS};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn cube(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: usize| p(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads.iter().flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))]).collect()
}

/// A generated face pass over a 60 x 60 x 20 stock. `(x0, y0, x1)` is the least X and Y and the greatest X of the path.
fn face_world() -> (State, (f64, f64, f64)) {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    state.history.execute(w, AddTool::new(w, "EM-0400-2FL", tool).expect("tool"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    state.history.execute(w, CreateOperation::new(w, "Face1", "EM-0400-2FL", SrcRef::Stock, params).expect("op"));
    state.history.execute(w, GenerateOperation::new(w, "Face1").expect("generate"));
    let op = model::find_by_name(w, "Face1").expect("Face1");
    let path = model::toolpath_of(w, &op).expect("path").path;
    let at = path.moves.iter().flat_map(|m| [m.from, m.to]).fold((f64::MAX, f64::MAX, f64::MIN), |(a, b, c), q| (a.min(q.x), b.min(q.y), c.max(q.x)));
    state.doc_version += 1;
    (state, at)
}

/// A fixture body added now (after the last Generate).
fn add_fixture(state: &mut State, name: &str, lo: Point3, hi: Point3) {
    state.history.execute(&state.world, ImportModel::from_mesh(name, Mesh::from_facets(cube(lo, hi))));
    state.history.execute(&state.world, TagFixture::new(&state.world, name, None).expect("mark"));
    state.doc_version += 1;
}

/// A clamp 300 mm from the path, and a jaw that reaches into it.
fn clear_and_struck(state: &mut State, (x0, y0, x1): (f64, f64, f64)) {
    add_fixture(state, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
    add_fixture(state, "JawLo", p(x0 - 10.0, y0 - 25.0, -5.0), p(x1 + 10.0, y0 - 1.0, 21.0));
    state.history.execute(&state.world, GenerateOperation::new(&state.world, "Face1").expect("regenerate"));
    state.doc_version += 1;
}

fn select(state: &mut State, name: &str) {
    state.pending.push_back(CommandKind::Select(Some(name.into())));
    state.drain_actions();
}

/// The drawn part of the model `name` (the parts follow the models that are shown).
fn part(state: &State, name: &str) -> GpuPart {
    let scene = world::collect(state);
    let names: Vec<String> = model::model_entities(&state.world).into_iter().filter(|(n, _)| !state.hidden_in_view(n)).map(|(n, _)| n).collect();
    let at = names.iter().position(|n| n == name).unwrap_or_else(|| panic!("{name} is not drawn: {names:?}"));
    scene.parts.into_iter().nth(at).expect("the part")
}

fn faded(p: &GpuPart) -> bool {
    p.stock && !p.classes.is_empty() && p.classes.iter().all(|c| *c == FADED_CLASS)
}

#[test]
fn only_a_fixture_found_clear_fades_and_a_struck_one_keeps_its_colour() {
    let (mut state, at) = face_world();
    clear_and_struck(&mut state, at);
    select(&mut state, "Face1");
    assert!(faded(&part(&state, "ClampFar")), "clear of the up-to-date path: faded");
    let jaw = part(&state, "JawLo");
    assert!(!jaw.stock && jaw.classes.iter().all(|c| *c == STRUCK_CLASS) && !jaw.classes.is_empty(), "struck: the warning colour, solid");
}

/// A clamp that is added after the last Generate and that the path runs into: nothing recorded strikes it, and
/// the live replay finds the hit. It stays solid and does not vanish.
#[test]
fn a_clamp_added_after_generate_that_the_path_strikes_stays_solid() {
    let (mut state, (x0, y0, x1)) = face_world();
    add_fixture(&mut state, "ClampNew", p(x0 - 10.0, y0 - 25.0, -5.0), p(x1 + 10.0, y0 - 1.0, 21.0));
    select(&mut state, "Face1");
    let c = part(&state, "ClampNew");
    assert!(!c.stock && c.classes.is_empty(), "solid, as on main: {:?}", c.classes.first());
}

/// A path that is out of date was not checked against anything: no fixture fades.
#[test]
fn a_path_that_is_out_of_date_fades_no_fixture() {
    let (mut state, at) = face_world();
    clear_and_struck(&mut state, at);
    select(&mut state, "Face1");
    assert!(faded(&part(&state, "ClampFar")), "the setup: it fades with an up-to-date path");
    let w = &state.world;
    state.history.execute(w, SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 19.0 }, Location::default()).expect("stock"));
    state.doc_version += 1;
    let c = part(&state, "ClampFar");
    assert!(!c.stock && c.classes.is_empty(), "stale path, solid");
}

#[test]
fn a_selected_fixture_keeps_its_selection_and_does_not_fade() {
    let (mut state, at) = face_world();
    clear_and_struck(&mut state, at);
    select(&mut state, "ClampFar");
    state.ui_target = UiTarget::Operation("Face1".into());
    assert_eq!(super::operation(&state).as_deref(), Some("Face1"), "the setup: the open page follows");
    let c = part(&state, "ClampFar");
    assert!(c.selected && !c.stock && c.classes.is_empty(), "selected: solid with the selection colour");
}

/// The page that is open comes before the selection; the selection is read when no page is.
#[test]
fn the_fade_follows_the_open_page_and_then_the_selected_operation() {
    let (mut state, at) = face_world();
    clear_and_struck(&mut state, at);
    select(&mut state, "Face1");
    // The page of the stock is open: it is no operation, so the selected operation is read.
    state.ui_target = UiTarget::Stock;
    assert_eq!(super::operation(&state).as_deref(), Some("Face1"), "selected");
    assert!(faded(&part(&state, "ClampFar")));
    // A second operation that was never generated is open: it was checked against nothing, so nothing fades.
    let w = &state.world;
    let params = model::operation_of(w, &model::find_by_name(w, "Face1").expect("op")).expect("params").params;
    state.history.execute(w, CreateOperation::new(w, "Face2", "EM-0400-2FL", SrcRef::Stock, params).expect("op2"));
    state.doc_version += 1;
    state.ui_target = UiTarget::Operation("Face2".into());
    assert_eq!(super::operation(&state).as_deref(), Some("Face2"), "the open page");
    assert!(!faded(&part(&state, "ClampFar")), "Face2 has no path: nothing fades");
    select(&mut state, "Face1");
    state.ui_target = UiTarget::Stock;
    assert!(faded(&part(&state, "ClampFar")), "back on the selection");
}

/// A body that is hidden is not a part: the fade must not slip to the part that stands in its place.
#[test]
fn a_hidden_model_is_skipped_and_no_other_part_fades_in_its_place() {
    let (mut state, (x0, y0, x1)) = face_world();
    state.history.execute(&state.world, ImportModel::from_mesh("Part", Mesh::from_facets(cube(p(x0, y0 + 100.0, -5.0), p(x1, y0 + 120.0, 21.0)))));
    add_fixture(&mut state, "ClampA", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
    add_fixture(&mut state, "ClampB", p(x0, y0 - 400.0, -5.0), p(x1, y0 - 380.0, 21.0));
    add_fixture(&mut state, "ClampC", p(x0, y0 - 500.0, -5.0), p(x1, y0 - 480.0, 21.0));
    select(&mut state, "Face1");
    state.hidden_models.push("ClampA".to_owned());
    state.doc_version += 1;
    let scene = world::collect(&state);
    let names: Vec<String> = model::model_entities(&state.world).into_iter().filter(|(n, _)| !state.hidden_in_view(n)).map(|(n, _)| n).collect();
    assert!(!names.contains(&"ClampA".to_owned()));
    for (at, n) in names.iter().enumerate() {
        let f = faded(&scene.parts[at]);
        assert_eq!(f, n.starts_with("Clamp"), "{n}: faded {f}");
    }
}

/// A faded body is no opaque model part any more: it leaves the bodies that the shadow and the occlusion read, so
/// that their vertex order lines up with the model parts.
#[test]
fn a_faded_body_leaves_the_occlusion_bodies() {
    let (mut state, at) = face_world();
    clear_and_struck(&mut state, at);
    select(&mut state, "Face1");
    state.ambient_occlusion = true;
    let scene = world::collect(&state);
    assert!(scene.parts.iter().any(faded), "the setup: a fixture is faded");
    let model_vertices: usize = scene.parts.iter().filter(|p| !p.stock && !p.fill).map(|p| p.verts.len()).sum();
    assert_eq!(scene.shade.occlusion.len(), model_vertices, "one occlusion value for each model vertex, none for a faded body");
}

/// While a job with two setups plays, the fade follows the operation that plays, not the one that is selected.
#[test]
fn the_fade_follows_the_playing_operation() {
    let mut state = crate::play_setup::tests::turned_job();
    camcraft_app::setup::set_active(&state.world, Some("Setup1".to_owned()));
    let w = &state.world;
    // A clamp of Setup1, far from the path of Face1.
    state.history.execute(w, ImportModel::from_mesh("ClampS1", Mesh::from_facets(cube(p(0.0, 400.0, 0.0), p(20.0, 420.0, 20.0)))));
    state.history.execute(&state.world, TagFixture::new(&state.world, "ClampS1", Some("Setup1")).expect("mark"));
    state.doc_version += 1;
    select(&mut state, "Face2");
    assert!(!faded(&part(&state, "ClampS1")), "Face2 is of Setup2: a fixture of Setup1 is not judged by it");
    state.sim = Some(crate::state::Sim { t: 0.0, playing: false, speed: 1.0 });
    let _ = crate::egui_app::shell::cached_script(&mut state);
    assert_eq!(super::operation(&state).as_deref(), Some("Face1"), "Face1 plays first");
    assert!(faded(&part(&state, "ClampS1")), "the playing operation judges it clear");
}

/// The class of a faded fixture reads as its own tint in the stock shader: more clear than steel stock, and not the
/// same colour; and the viewport keeps the edges of the faded part as its own range of the edge buffer. Needs a GPU:
/// it skips loudly without one (it runs through `tools/mac-gpu`).
#[test]
fn a_faded_part_is_drawn_in_its_own_tint_and_has_edge_indices() {
    use crate::viewport::{Camera, View3D};
    let Some(gpu) = crate::headless_gpu::test_gpu("fixture_fade_tint").unwrap_or_else(|e| panic!("{e}")) else { return };
    let soup: Vec<[f32; 3]> = cube(p(-20.0, -20.0, 0.0), p(20.0, 20.0, 40.0))
        .iter()
        .flat_map(|t| [t.a, t.b, t.c])
        .map(|q| [q.x as f32, q.y as f32, q.z as f32])
        .collect();
    let draw = |class: f32| {
        let part = GpuPart { source: None, verts: soup.clone(), selected: false, stock: true, fill: false, classes: vec![class; soup.len()] };
        let mut view = View3D::new(&gpu.device, crate::egui_app::shell::VIEW3D_FORMAT, 128, 128);
        view.set_document(&gpu.device, &gpu.queue, &[part]);
        let cam = Camera { target: [0.0, 0.0, 20.0], dist: 160.0, yaw: 0.9, pitch: 0.5, ..Camera::default() };
        let mut enc = gpu.device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("fade-tint") });
        view.render(&gpu.queue, &mut enc, &cam.mvp(1.0), cam.eye_f32(), crate::state::DisplayMode::Shaded);
        gpu.queue.submit([enc.finish()]);
        let (rgba, w, _) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
        let at = |x: usize, y: usize| -> [i32; 3] { let i = (y * w as usize + x) * 4; [i32::from(rgba[i]), i32::from(rgba[i + 1]), i32::from(rgba[i + 2])] };
        (at(64, 64), at(1, 1), view.counts().faded_edge_count)
    };
    let (faded, ground, edges) = draw(FADED_CLASS);
    let (steel, ground2, steel_edges) = draw(0.0);
    assert_eq!(ground, ground2);
    let away = |c: [i32; 3]| (0..3).map(|i| (c[i] - ground[i]).abs()).sum::<i32>();
    assert!(away(faded) > 0, "the faded part shows: {faded:?} on {ground:?}");
    assert!(away(faded) < away(steel), "the faded part is clearer than the steel stock: {faded:?} against {steel:?}");
    assert_ne!(faded, steel, "its own tint");
    assert!(edges > 0 && steel_edges == 0, "a faded part has edge indices of its own: {edges}, {steel_edges}");
}


/// The edge ink of a faded part is the ink that the theme chose against its ground, and it reads.
#[test]
fn the_edge_ink_of_a_faded_part_has_contrast_with_each_ground() {
    use crate::egui_app::colorvision::ink;
    use crate::egui_app::ground_ink::{light_ground, wire_ink};
    use crate::egui_app::theme::Tokens;
    use crate::egui_app::contrast;
    for (name, t) in [("dark", Tokens::DARK), ("light", Tokens::LIGHT)] {
        let r = contrast::ratio(ink(wire_ink(light_ground(t.viewport))), t.viewport);
        eprintln!("EDGE CONTRAST {name}: {r:.2}:1");
        assert!(r >= EDGE_CONTRAST, "{name}: the faded edge reads {r:.2}:1, under {EDGE_CONTRAST}:1");
    }
}

/// What a person must see at one look: in "Shaded" (no wire for the others), a faded part has outline pixels
/// that stand out of the ground by the pinned contrast, in each theme. Needs a GPU (`tools/mac-gpu`).
#[test]
fn a_faded_part_outline_reads_against_the_ground_in_both_themes() {
    use crate::egui_app::contrast;
    use crate::egui_app::theme::{self, Tokens};
    use crate::viewport::{Camera, View3D};
    let Some(gpu) = crate::headless_gpu::test_gpu("fixture_fade_outline").unwrap_or_else(|e| panic!("{e}")) else { return };
    let soup: Vec<[f32; 3]> = cube(p(-20.0, -20.0, 0.0), p(20.0, 20.0, 40.0))
        .iter()
        .flat_map(|t| [t.a, t.b, t.c])
        .map(|q| [q.x as f32, q.y as f32, q.z as f32])
        .collect();
    for (name, tokens) in [("dark", Tokens::DARK), ("light", Tokens::LIGHT)] {
        theme::set_current(&tokens);
        let part = GpuPart { source: None, verts: soup.clone(), selected: false, stock: true, fill: false, classes: vec![FADED_CLASS; soup.len()] };
        let mut view = View3D::new(&gpu.device, crate::egui_app::shell::VIEW3D_FORMAT, 256, 256);
        view.set_document(&gpu.device, &gpu.queue, &[part]);
        let cam = Camera { target: [0.0, 0.0, 20.0], dist: 160.0, yaw: 0.9, pitch: 0.5, ..Camera::default() };
        let mut enc = gpu.device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("fade-outline") });
        view.render(&gpu.queue, &mut enc, &cam.mvp(1.0), cam.eye_f32(), crate::state::DisplayMode::Shaded);
        gpu.queue.submit([enc.finish()]);
        let (rgba, _, _) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
        let px = |i: usize| egui::Color32::from_rgb(rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]);
        let ground = px(0);
        let best = (0..rgba.len() / 4).map(|i| contrast::ratio(px(i), ground)).fold(1.0_f64, f64::max);
        eprintln!("OUTLINE CONTRAST {name}: {best:.2}:1");
        assert!(best >= EDGE_CONTRAST, "{name}: the best pixel of a faded part reads {best:.2}:1 against the ground");
    }
    theme::set_current(&Tokens::DARK);
}

/// The contrast that the edge of a faded part keeps against the ground of the theme.
const EDGE_CONTRAST: f64 = 4.5;

/// The key of the verdict, the longest path and the cost.
#[path = "fixture_fade_key_tests.rs"]
mod key;

/// The law of the view over a table of jobs.
#[path = "fixture_fade_law_tests.rs"]
mod law;
