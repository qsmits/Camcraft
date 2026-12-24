//! Inner wall selection on our own blind square pocket and round through hole.
//! Gate map: covers ui::interact, ui::egui_app::heights_row, app::commands::SetOperationGeometry, app::posting.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::commands::{GenerateOperation, SetStock};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::WorkMaterial;

use super::*;
use crate::egui_app::op_tabs::SEC_HEIGHTS;

mod stepped;

const MILL: &str = "EM-0600-4FL";
const OP: &str = "Inner contour";
const FLOOR: f64 = 4.0;

/// One block with its top at 10 and a wall 24 across. The square's floor
/// is at 4, distinctly above the model bottom. The hole runs through to 0.
fn block(through: bool) -> Mesh {
    let n = if through { 64 } else { 4 };
    let floor = if through { 0.0 } else { FLOOR };
    let point = |i: usize, outside: bool, z: f64| {
        let angle = std::f64::consts::TAU * ((i % n) as f64 + 0.5) / n as f64;
        let (y, x) = angle.sin_cos();
        let r = if outside { 20.0 } else { 12.0 };
        let scale = if through { r } else { r / x.abs().max(y.abs()) };
        Point3::new(x * scale, y * scale, z)
    };
    let mut tris = Vec::new();
    for i in 0..n {
        let a = |z| point(i, true, z);
        let b = |z| point(i + 1, true, z);
        let c = |z| point(i + 1, false, z);
        let d = |z| point(i, false, z);
        let mut quad = |w, x, y, z| {
            tris.push(Triangle::new(w, x, y));
            tris.push(Triangle::new(w, y, z));
        };
        quad(a(0.0), b(0.0), b(TOP), a(TOP));
        quad(a(TOP), b(TOP), c(TOP), d(TOP));
        quad(d(TOP), c(TOP), c(floor), d(floor));
        if through {
            quad(d(0.0), c(0.0), b(0.0), a(0.0));
        } else {
            tris.push(Triangle::new(Point3::ZERO, b(0.0), a(0.0)));
            tris.push(Triangle::new(Point3::new(0.0, 0.0, floor), d(floor), c(floor)));
        }
    }
    Mesh::from_facets(tris)
}

fn page(through: bool) -> Harness<'static, ShellUi> {
    contour_page(through, camcraft_app::machining2d::Side::Auto)
}

fn contour_page(through: bool, selected_side: camcraft_app::machining2d::Side) -> Harness<'static, ShellUi> {
    model_page(block(through), selected_side)
}

fn model_page(mesh: Mesh, selected_side: camcraft_app::machining2d::Side) -> Harness<'static, ShellUi> {
    let mut shell = ShellUi::blank();
    let st = &mut shell.state;
    st.history
        .execute(&st.world, ImportModel::from_mesh("block", mesh));
    let stock = SetStock::new(
        &st.world,
        StockShape::Box {
            dx: 40.0,
            dy: 40.0,
            dz: TOP,
        },
        Default::default(),
    )
    .expect("stock");
    st.history.execute(&st.world, stock);
    st.hidden_stocks
        .push(camcraft_app::setup::stock_entity_name(&st.world, None));
    rack(st, &[MILL]);
    let tool = model::find_by_name(&st.world, MILL)
        .and_then(|e| model::tool_of(&st.world, &e))
        .expect("mill");
    let mut params = operation::seed_params(OpType::Contour.ordinal());
    operation::seed_for_tool(&st.world, &mut params, &tool);
    operation::seed_for_part(&st.world, None, &mut params);
    if let OpParams::Contour { side, .. } = &mut params {
        *side = selected_side;
    }
    let op = CreateOperation::new(&st.world, OP, MILL, SrcRef::Entity("block".into()), params).expect("op");
    st.history.execute(&st.world, op);
    crate::actions::target(st, UiTarget::Operation(OP.into()));
    st.geo_pick = GeoPick::Face;
    st.op_tab = SEC_GEO;
    st.op_groups.show_only(OpType::Contour, SEC_GEO);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let cam = crate::viewport::Camera::frame([0.0, 0.0, 5.0], 60.0).toward([0.0, -0.75, 1.0]);
    st.cam = crate::viewport::Camera {
        projection: crate::viewport::ProjectionMode::Orthographic,
        ..cam
    };
    let mut h = Harness::builder()
        .with_size(Vec2::new(1440.0, 1000.0))
        .build_ui_state(frame, shell);
    h.run_steps(3);
    h
}

fn steel(st: &mut State) {
    st.run(CommandKind::SetStockMaterial(Some(WorkMaterial::MildSteel)));
    st.sync_ops_ui();
}

fn check_inner(h: &Harness<'static, ShellUi>, bottom: f64) {
    let st = &h.state().state;
    let picked = picks(h, OP);
    assert!(!picked.is_empty(), "{}", st.status);
    let lit = interact::shown_picks(st);
    let walls = lit.iter().filter(|g| matches!(g.feature, FeatureSel::Face(_) | FeatureSel::Patch(_))).count();
    assert_eq!(walls, if bottom == FLOOR { 4 } else { 1 }, "lit walls {lit:?}");
    let entity = model::find_by_name(&st.world, "block").expect("part");
    let f = model::features_of(&st.world, &entity).expect("features");
    for pick in &picked {
        let FeatureSel::Chain(id) = pick.feature else {
            panic!("expected inner edge, got {pick:?}")
        };
        let chain = model::resolve_chain(&f, id).expect("chain");
        for [x, y, z] in camcraft_app::geometry::feature::chain_points(&f, &chain) {
            assert!(
                x.abs().max(y.abs()) <= 12.0001 && (z - bottom).abs() < 1e-6,
                "wrong rim at {x}, {y}, {z}"
            );
        }
    }
    let op = model::find_by_name(&st.world, OP)
        .and_then(|e| model::operation_of(&st.world, &e))
        .expect("op");
    assert_eq!(
        operation::contour_auto_side(&st.world, None, &op.src, &op.params),
        Some(true),
        "inside"
    );
    let OpParams::Contour { top_z, bottom_z, .. } = op.params else {
        panic!("contour")
    };
    for (field, z) in [(top_z, TOP), (bottom_z, bottom)] {
        assert_eq!(
            operation::resolve_height(&st.world, None, Some(&op.src), field),
            Some(z)
        );
    }
}

#[test]
fn owner_contour_bore_wall_takes_the_inner_rim() {
    let mut h = page(true);
    click_world(&mut h, [0.0, 11.9855, 5.0], Mods::default());
    check_inner(&h, 0.0);
}

#[test]
fn owner_contour_reading_the_wall_heights_keeps_the_job_and_tool_rows() {
    let mut h = page(false);
    steel(&mut h.state_mut().state);
    click_world(&mut h, [0.0, 12.0, 7.0], Mods::default());
    check_inner(&h, FLOOR);
    let view = |h: &mut Harness<'static, ShellUi>, target| {
        crate::actions::target(&mut h.state_mut().state, target);
        h.run_steps(3);
    };
    let saved = |h: &Harness<'static, ShellUi>| {
        let st = &h.state().state;
        (
            camcraft_app::project::save_text(&st.world).expect("document including tool and stock"),
            st.history.done_len(),
        )
    };
    view(&mut h, UiTarget::Model("block".into()));
    let before = saved(&h);
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(OpType::Contour, SEC_HEIGHTS);
    st.op_tab = SEC_HEIGHTS;
    view(&mut h, UiTarget::Operation(OP.into()));
    assert_eq!(h.state().state.op_ui.name, OP);
    view(&mut h, UiTarget::Model("block".into()));
    assert_eq!(saved(&h), before);
}

#[test]
fn owner_contour_pocket_wall_depth_matches_the_page_and_post_in_both_material_orders() {
    for steel_first in [true, false] {
        let mut h = page(false);
        if steel_first {
            steel(&mut h.state_mut().state);
            h.run_steps(2);
        }
        let before = h.state().state.op_ui.params.clone();
        click_world(&mut h, [0.0, 12.0, 7.0], Mods::default());
        check_inner(&h, FLOOR);
        undo(&mut h);
        assert!(picks(&h, OP).is_empty());
        assert_eq!(h.state().state.op_ui.params, before);
        redo(&mut h);
        if !steel_first {
            steel(&mut h.state_mut().state);
        }
        let st = &mut h.state_mut().state;
        st.op_groups.show_only(OpType::Contour, SEC_HEIGHTS);
        st.op_tab = SEC_HEIGHTS;
        h.run_steps(3);
        check_inner(&h, FLOOR);
        let shown: Vec<_> = h
            .get_all_by_role(Role::Label)
            .filter_map(|n| {
                n.accesskit_node()
                    .value()?
                    .trim_start_matches('(')
                    .trim_start_matches("= ")
                    .strip_prefix("Z ")?
                    .split_whitespace()
                    .next()?
                    .parse::<f64>()
                    .ok()
            })
            .collect();
        assert!(shown.contains(&TOP) && shown.contains(&FLOOR), "height rows {shown:?}");
        let st = &mut h.state_mut().state;
        st.history
            .execute(&st.world, GenerateOperation::new(&st.world, OP).expect("generate"));
        let nc = camcraft_app::posting::post_setup_unwritten(&st.world).expect("post");
        // Compare programmed cutting moves. The final G91 G28 Z0 is
        // an incremental return to machine home, not a cut at work Z0.
        let lowest = nc
            .program
            .lines()
            .filter(|line| matches!(line.split_whitespace().next(), Some("G01" | "G02" | "G03")))
            .flat_map(str::split_whitespace)
            .filter_map(|word| word.strip_prefix('Z')?.parse::<f64>().ok())
            .reduce(f64::min);
        assert_eq!(lowest, Some(FLOOR), "{}", nc.program);
    }
}

#[test]
fn owner_contour_an_open_wall_names_the_gap_and_keeps_the_old_pick() {
    let mut h = page(false);
    click_world(&mut h, [0.0, 12.0, 7.0], Mods::default());
    let saved = picks(&h, OP);
    assert!(!saved.is_empty());
    let st = &mut h.state_mut().state;
    let [a, b, c, d] = [(-12.0, 0.0), (12.0, 0.0), (12.0, TOP), (-12.0, TOP)].map(|(x, z)| Point3::new(x, -25.0, z));
    let sheet = Mesh::from_facets(vec![Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    st.history
        .execute(&st.world, ImportModel::from_mesh("single wall", sheet));
    st.cam = crate::viewport::Camera::frame([0.0, -25.0, 5.0], 38.0).toward([0.0, -1.0, 0.4]);
    h.run_steps(2);
    let history = h.state().state.history.done_len();
    click_world(&mut h, [0.0, -25.0, 5.0], Mods::default());
    let st = &h.state().state;
    let message = st.status.to_string().to_lowercase();
    assert!(
        message.contains("open") && (message.contains("horizontal face") || message.contains("flat face")),
        "{message}"
    );
    assert_eq!(picks(&h, OP), saved);
    assert_eq!(st.history.done_len(), history);
}

#[test]
fn owner_contour_select_all_outside_excludes_the_hole_and_the_pocket() {
    for through in [true, false] {
        let mut h = contour_page(through, camcraft_app::machining2d::Side::Outside);
        h.pick_choice("Click selects", "Edges");
        h.get_by_label("Select all").scroll_to_me();
        h.run_steps(2);
        h.get_by_label("Select all").click();
        h.run_steps(3);
        let picked = picks(&h, OP);
        let st = &h.state().state;
        assert!(!picked.is_empty(), "{}", st.status);
        let entity = model::find_by_name(&st.world, "block").expect("part");
        let f = model::features_of(&st.world, &entity).expect("features");
        let mut levels = Vec::new();
        for pick in &picked {
            let FeatureSel::Chain(id) = pick.feature else {
                panic!("expected outside edges, got {pick:?}")
            };
            let chain = model::resolve_chain(&f, id).expect("chain");
            for [x, y, z] in camcraft_app::geometry::feature::chain_points(&f, &chain) {
                let r = if through { x.hypot(y) } else { x.abs().max(y.abs()) };
                assert!((r - 20.0).abs() < 1e-5, "picked an inner edge at {x},{y},{z}");
                levels.push(z);
            }
        }
        assert!(
            !levels.is_empty() && levels.iter().all(|z| *z == levels[0]),
            "{levels:?}"
        );
        assert!(
            operation::chains_of(
                &st.world,
                &model::operation_of(&st.world, &model::find_by_name(&st.world, OP).expect("op")).expect("op")
            )
            .is_empty(),
            "no open runs"
        );
        undo(&mut h);
        assert!(picks(&h, OP).is_empty());
    }
}

#[test]
fn owner_contour_the_page_names_the_jaw_top_and_a_higher_bottom() {
    use camcraft_app::commands::{InsertVise, VisePlacement};

    let mut h = contour_page(false, camcraft_app::machining2d::Side::Outside);
    let st = &mut h.state_mut().state;
    let mut vise = camcraft_app::vise::size("5 in").expect("vise").half_open();
    vise.jaw_height = 4.0;
    vise.housing_height = 4.0;
    let cmd = InsertVise::new(&st.world, &vise, None, VisePlacement::FitStock).expect("fit");
    st.history.execute(&st.world, cmd);
    assert_eq!(camcraft_app::vise_jaws::jaw_top_z(&st.world, None), Some(4.0));
    st.op_groups.show_only(OpType::Contour, SEC_HEIGHTS);
    st.op_tab = SEC_HEIGHTS;
    h.run_steps(3);
    let labels: Vec<_> = h
        .get_all_by_role(Role::Label)
        .filter_map(|n| n.accesskit_node().value())
        .collect();
    assert!(
        labels.iter().any(|s| s.contains("jaws") && s.contains("4.000") && s.contains("Bottom") && s.contains("4.500")),
        "state the jaw height and the suggested Bottom on the contour page {labels:?}"
    );
    let st = &mut h.state_mut().state;
    let cmd = GenerateOperation::new(&st.world, OP).expect("generate the full-depth path");
    st.history.execute(&st.world, cmd);
    let problems = camcraft_app::posting::verification_gate(&st.world);
    assert!(
        problems.iter().any(|s| s.contains(OP)
            && s.contains("jaws reach to Z 4.000")
            && s.contains("Set Bottom to 4.500")),
        "the live fixture refusal must give the same jaw height and Bottom as the page: {problems:?}"
    );
    camcraft_app::posting::post_setup_unwritten(&st.world).expect_err("the full depth must stay held");
    st.run(CommandKind::SetWcs {
        pos: [0.0, 0.0, TOP],
        roll_deg: 0.0,
        pitch_deg: 0.0,
        yaw_deg: 0.0,
    });
    h.run_steps(3);
    let shifted = h.get_all_by_role(Role::Label).any(|n| {
        n.accesskit_node().value().is_some_and(|s| {
            s.contains("jaws") && s.contains("-6.000") && s.contains("Bottom") && s.contains("-5.500")
        })
    });
    assert!(shifted, "the notice follows the work zero of the Heights page");
    let st = &mut h.state_mut().state;
    if let OpParams::Contour { bottom_z, .. } = &mut st.op_ui.params {
        *bottom_z = Height::fixed(4.5);
    }
    h.run_steps(3);
    assert!(h.query_by_label_contains("jaws reach").is_none());
}

mod scope;

mod late_selection;

mod wall_height;
