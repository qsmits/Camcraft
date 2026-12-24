//! #2238. Frame probe on the public interface plate, based on the owner's
//! 23 December session. Run in release with --nocapture. The harness
//! supplies the real shell with a stand-in viewport texture, without a GPU.
//! Gate map: covers ui::egui_app::shell, ui::egui_app::world.
use super::*;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::operation::{self, OpType};
use crate::frame_cost::{self, Cost};
use crate::state::SetupPage;
use crate::egui_app::op_tabs::{SEC_GEO, SEC_FEEDS};

type H = Harness<'static, ShellUi>;
const SETUP: &str = "Setup1";
const DRILL: &str = "Drill1";

thread_local! {
    static UI_RANGE: std::cell::Cell<Option<(u128, u128)>> = const { std::cell::Cell::new(None) };
}

fn window(ui: &mut egui::Ui, sh: &mut ShellUi, gate: &mut crate::egui_app::scene_gate::SceneGate) {
    frame_cost::time("commands", || sh.state.drain_frame_actions());
    let scene = frame_cost::time("scene", || world::collect(&sh.state));
    frame_cost::time("scene/gate", || std::hint::black_box(gate.changed(&scene)));
    let start = std::time::Instant::now();
    frame_cost::time("ui", || frame_undrained(ui, sh));
    let us = start.elapsed().as_micros();
    UI_RANGE.with(|slot| {
        let (low, high) = slot.get().unwrap_or((us, us));
        slot.set(Some((low.min(us), high.max(us))));
    });
    sh.state.finish_post_frame();
}

fn plate() -> (H, [f64; 3]) {
    let mut sh = ShellUi::fresh();
    let st = &mut sh.state;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    let import = ImportModel::new(&path).expect("interface plate");
    let part = SrcRef::Entity(import.name().to_owned());
    st.history.execute(&st.world, import);
    st.run(CommandKind::StockFitSides { sides: [1.0; 6] });
    st.run(CommandKind::SetStockMaterial(Some(camcraft_app::tools::WorkMaterial::MildSteel)));
    let params = camcraft_app::vise::size("6 in").expect("vise").half_open();
    let vise = params.base_name();
    st.run(CommandKind::TurnPartPlaceVise { setup: SETUP.into(), params, yaw_deg: 0.0 });
    assert!(st.status.ends_with("vise placed"), "{}", st.status);
    let params = camcraft_app::accessory::Accessory::default_of("parallels").expect("parallels");
    let placement = camcraft_app::commands::AccessoryPlacement::UnderStockInVise { vise, above: 5.0 };
    st.run(CommandKind::InsertAccessory { setup: Some(SETUP.into()), params, placement });
    assert!(st.status.starts_with("placed "), "{}", st.status);
    let mut wall = None;
    for (name, kind, cutter, src) in [
        ("Face1", OpType::Face, "EM-0600-4FL", SrcRef::Stock),
        (DRILL, OpType::Drill, "DR-0600", part),
    ] {
        let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == cutter).expect("catalog tool").1;
        let mut params = operation::seed_params(kind.ordinal());
        operation::seed_for_tool(&st.world, &mut params, &tool);
        operation::seed_for_part(&st.world, Some(SETUP), &mut params);
        if let OpParams::Drill { holes, .. } = &mut params {
            *holes = operation::holes_of(&st.world, Some(SETUP), &src).expect("holes");
            println!("PLATE {} holes", holes.len());
            assert_eq!(holes.len(), 14);
            // The through hole on the back row after turning about the part centre.
            let distance = |h: &camcraft_app::drilling::Hole| (h.xy.x + 39.5).hypot(h.xy.y - 105.5);
            let h = holes.iter().min_by(|a, b| distance(a).total_cmp(&distance(b))).expect("back hole");
            wall = Some([h.xy.x, h.xy.y + h.radius, h.entry_z - h.radius]);
        }
        st.history.execute(&st.world, AddTool::new(&st.world, cutter, tool).expect("tool"));
        st.history.execute(&st.world, CreateOperation::new(&st.world, name, cutter, src, params).expect("operation"));
        st.run(CommandKind::GenerateOperation(name.into()));
        st.settle();
        let e = model::find_by_name(&st.world, name).expect("operation");
        let tp = model::toolpath_of(&st.world, &e).unwrap_or_else(|| panic!("{name}: {}", st.status));
        println!("PLATE {name} moves={} warnings={}", tp.path.moves.len(), tp.warnings.len());
        if name == DRILL {
            assert_eq!((tp.path.moves.len(), tp.warnings.len()), (153, 70));
        }
    }
    // As in the window, Generate and Post hand work to their workers.
    st.gen_jobs.background = true;
    st.post_jobs.background = true;
    let wall = wall.expect("drill");
    let cam = crate::viewport::Camera::frame(wall, 60.0).toward([0.0, -0.5, 0.866]);
    st.cam = crate::viewport::Camera { projection: crate::viewport::ProjectionMode::Orthographic, ..cam };
    let mut gate = crate::egui_app::scene_gate::SceneGate::default();
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(move |ui, sh| window(ui, sh, &mut gate), sh);
    h.run_steps(2);
    (h, wall)
}

fn measure(page: &str, event: &str, f: impl FnOnce()) -> Vec<Cost> {
    UI_RANGE.with(|slot| slot.set(None));
    let ((), costs) = frame_cost::record(f);
    if let Some((low, high)) = UI_RANGE.with(std::cell::Cell::take) {
        println!("UI_RANGE {page} {event} {low}us {high}us");
    }
    for c in &costs {
        println!("COST {page} {event} {} {}us {}", c.name, c.total.as_micros(), c.count);
    }
    costs
}

fn show(h: &mut H, page: &str) {
    let st = &mut h.state_mut().state;
    let target = if page == "Drill" { UiTarget::Operation(DRILL.into()) } else { UiTarget::SetupNode(SETUP.into(), SetupPage::Settings) };
    st.run(CommandKind::Select(Some(DRILL.into())));
    crate::actions::target(st, target.clone());
    st.sync_ops_ui();
    st.properties_shown = true;
    st.panels_open.properties = true;
    // A previous Feed visit locks viewport picks even when Setup
    // owns the page again. Restore the geometry section for both.
    st.op_tab = SEC_GEO;
    st.op_groups.show_only(OpType::Drill, SEC_GEO);
    if page == "Drill" {
        crate::hole_pick::arm(st);
    }
    h.run_steps(4);
    // Warm-up is separate from the event series. Do not time a skipped
    // hover as though it had resolved the wall.
    let start = std::time::Instant::now();
    while h.state().state.frame_cache.preparing_picks.load(std::sync::atomic::Ordering::Relaxed)
        || h.state().state.frame_cache.drill_regions.pending()
    {
        assert!(start.elapsed().as_secs() < 90, "viewport preparation did not settle");
        std::thread::sleep(std::time::Duration::from_millis(16));
        h.step();
    }
    println!("PLATE viewport warmup {}us", start.elapsed().as_micros());
    let st = &h.state().state;
    assert_eq!(st.pane_target(), target);
    assert!(!interact::op_pick_locked(st));
    assert_eq!(st.selected_operation().as_deref(), Some(DRILL));
    if page == "Drill" {
        assert!(crate::hole_pick::collecting(st), "{}", st.status);
    }
}

fn point(h: &H, q: [f64; 3]) -> egui::Pos2 {
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    let (w, height) = (x1 - x0, y1 - y0);
    let uv = interact::project_uv(&h.state().state.cam.mvp(f64::from(w / height)), q).expect("on screen");
    egui::pos2(x0 + uv[0] * w, y0 + uv[1] * height)
}

/// Feed lives on Drill. From Setup, time the page changes separately
/// and return to Setup before Generate. Change the value on both visits.
fn type_feed(h: &mut H, page: &str) {
    let setup = page == "Setup";
    measure(page, "type_open", || {
        let st = &mut h.state_mut().state;
        crate::hole_pick::disarm(st);
        if setup {
            crate::actions::target(st, UiTarget::Operation(DRILL.into()));
        }
        st.op_tab = SEC_FEEDS;
        st.op_groups.show_only(OpType::Drill, SEC_FEEDS);
        h.step();
    });
    h.run_steps(2);
    let field = h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Feed");
    field.focus();
    field.type_text(if setup { "136" } else { "137" });
    h.key_press(Key::Enter);
    measure(page, "type", || h.step());
    h.run_steps(2);
    let OpParams::Drill { plunge_feed, .. } = &h.state().state.op_ui.params else { panic!("Drill") };
    assert_eq!(*plunge_feed, if setup { 136.0 } else { 137.0 });
    if setup {
        let target = UiTarget::SetupNode(SETUP.into(), SetupPage::Settings);
        measure(page, "type_return", || {
            crate::actions::target(&mut h.state_mut().state, target.clone());
            h.step();
        });
        h.run_steps(2);
        assert_eq!(h.state().state.pane_target(), target);
    }
}

fn events(h: &mut H, page: &str, q: [f64; 3]) {
    show(h, page);
    let p = point(h, q);
    measure(page, "still", || h.run_steps(6));
    measure(page, "move", || {
        for i in 0..6 {
            h.input_mut().events.push(Event::PointerMoved(p + egui::vec2(60.0 + i as f32 * 2.0, 30.0)));
            h.step();
        }
    });
    h.input_mut().events.push(Event::PointerMoved(p));
    measure(page, "hover", || h.step());
    h.state_mut().state.issues_view.ask(DRILL);
    measure(page, "issues", || h.step());
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Issues));
    measure(page, "issues_still", || h.run_steps(3));
    h.state_mut().dock.fold(&Tab::Issues);
    h.run_steps(3);
    measure(page, "post", || {
        frame_cost::time("ui/post.open", || h.state_mut().state.open_post_window(SETUP));
        h.step();
    });
    h.run_steps(3);
    assert!(h.state().state.post_dialog.is_some());
    measure(page, "post_still", || h.run_steps(3));
    h.state_mut().state.post_window = None;
    h.state_mut().state.post_dialog = None;
    h.state_mut().state.settle();
    h.state_mut().state.sim = Some(crate::state::Sim { t: 1.0, playing: false, speed: 1.0 });
    h.run_steps(4);
    measure(page, "sim", || h.run_steps(6));
    h.state_mut().state.sim = None;
    type_feed(h, page);
    h.state_mut().state.pending.push_back(CommandKind::GenerateOperationDraft(DRILL.into()));
    measure(page, "generate", || h.step());
    measure(page, "settle", || frame_cost::time("worker_and_poll", || h.state_mut().state.settle()));
    measure(page, "generated", || h.step());
    show(h, page);
    let p = point(h, q);
    h.input_mut().events.push(Event::PointerMoved(p));
    h.step();
    for (event, pressed) in [("press", true), ("click", false)] {
        h.input_mut().events.push(Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        measure(page, event, || h.step());
    }
    measure(page, "clicked", || h.step());
    let st = &h.state().state;
    println!("PLATE {page} click {}", st.status);
    if page == "Drill" {
        let op = model::find_by_name(&st.world, DRILL).and_then(|e| model::operation_of(&st.world, &e)).expect("Drill");
        let OpParams::Drill { holes, plunge_feed, .. } = op.params else { panic!("Drill") };
        assert_eq!(plunge_feed, 137.0);
        assert_eq!(holes.len(), 13, "the click removes the listed hole: {}", st.status);
    } else {
        assert_eq!(st.selected_names(), ["interface_plate_y"], "{}", st.status);
    }
}

#[test]
#[ignore = "release frame probe on the public interface plate"]
fn plate_frame_cost_events() {
    let (mut h, wall) = plate();
    events(&mut h, "Setup", wall);
    events(&mut h, "Drill", wall);
}

/// Count actual derivations, including drawing each axial place. The
/// generated path is selected, Pick holes is armed and the short viewport
/// can only show part of the list. Debug and release have the same limits.
#[test]
#[cfg_attr(debug_assertions, ignore = "STEP import, generation and verification of the full plate")]
fn still_plate_reuses_derivations_and_only_draws_visible_holes() {
    let (mut h, _) = plate();
    show(&mut h, "Drill");
    // The list of 14 holes starts folded.
    h.get_by_label("Show all").click();
    h.run_steps(4);
    let counts = |h: &H| {
        let cache = &h.state().state.frame_cache;
        (cache.drill_tip.builds(), cache.paths.line_builds(), cache.extents.walks(), model::feature_digests(), model::patch_builds())
    };
    let before = counts(&h);
    for _ in 0..3 {
        let ((), costs) = frame_cost::record(|| h.step());
        let calls = |name| costs.iter().find(|c| c.name == name).map_or(0, |c| c.count);
        for name in [
            "op/details.build", "op/estimate.build", "operation_state/derive", "jobs/standing",
            "scene/parts.region_fills.triangulate", "region/build", "region/queue", "region/selection.build", "issues_rows/build", "issues/prune", "browser/sequence.build",
            "view/move_kinds.build", "view/paths.build", "view/has_paths.build",
        ] {
            assert_eq!(calls(name), 0, "derived {name} on an unchanged frame");
        }
        let drawn = calls("op/hole_row");
        let frames = calls("ui");
        assert!(frames > 0 && drawn > 0 && drawn < 14 * frames, "{drawn} hole rows in {frames} passes");
        assert_eq!(counts(&h), before, "the toolpath, the model and the tip summary must be reused");
    }
}
