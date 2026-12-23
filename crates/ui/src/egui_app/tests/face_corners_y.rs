//! The reader of the main trial (S1, 23 Dec): the Face page names and
//! seeds the corners the generated path really starts and ends at, for
//! rows along X and along Y, so "Type X Y" never changes the path (#8123).
//! Provenance: our own page law over the Face raster.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::GenerateOperation;
use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::path_picks::PickRole;
use camcraft_app::stock::StockShape;

use super::super::dialog_tests::{face, opened, page};
use super::super::op_tabs::SEC_GEO;
use super::super::test_harness::Harness;
use crate::state::{CommandKind, State};

fn path_of(st: &mut State) -> Vec<(MoveKind, [f64; 3])> {
    st.history.execute(&st.world, GenerateOperation::new(&st.world, "Op").expect("generate"));
    let e = model::find_by_name(&st.world, "Op").expect("op");
    let tp = model::toolpath_of(&st.world, &e).expect("path");
    tp.path.moves.iter().map(|m| (m.kind, [m.to.x, m.to.y, m.to.z])).collect()
}

/// The first point the path cuts from, and the last it cuts to.
fn ends(path: &[(MoveKind, [f64; 3])]) -> (Point2, Point2) {
    let first = path.iter().find(|(k, _)| *k == MoveKind::Plunge).expect("a plunge").1;
    let last = path.iter().rev().find(|(k, _)| *k == MoveKind::Feed).expect("a feed").1;
    (Point2::new(first[0], first[1]), Point2::new(last[0], last[1]))
}

/// The corner of the stock box `dx` x `dy` (centred) nearest `p`: where
/// the path that runs from or to `p` has its end.
fn corner_of(p: Point2, dx: f64, dy: f64) -> Point2 {
    Point2::new(if p.x < 0.0 { -dx / 2.0 } else { dx / 2.0 }, if p.y < 0.0 { -dy / 2.0 } else { dy / 2.0 })
}

fn near(a: Option<Point2>, b: Point2) -> bool {
    a.is_some_and(|a| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6)
}

fn stated_on(dx: f64, dy: f64) {
    let mut st = opened(face());
    st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx, dy, dz: 20.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    st.drain_actions();
    st.sync_ops_ui();
    let auto = path_of(&mut st);
    let (start, exit) = ends(&auto);
    eprintln!("stock {dx} x {dy}: the automatic path starts at {start:?}, ends at {exit:?}");
    st.op_tab = SEC_GEO;
    let mut h: Harness<'static, State> = page(st);
    h.run();
    h.run_steps(2);
    for _ in 0..2 {
        h.get_all_by_label(super::super::start_exit_rows::TYPE).next().expect("a Type X Y button").click();
        h.run();
    }
    let picks = h.state().op_ui.params.path_picks();
    let (s, e) = (picks.first(PickRole::Start).map(|p| p.xy), picks.first(PickRole::Exit).map(|p| p.xy));
    let (start, exit) = (corner_of(start, dx, dy), corner_of(exit, dx, dy));
    assert!(near(s, start), "{dx} x {dy}: the seeded start {s:?} is the corner the path starts at {start:?}");
    assert!(near(e, exit), "{dx} x {dy}: the seeded exit {e:?} is the corner the path ends at {exit:?}");
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    let st = h.state_mut();
    st.drain_actions();
    assert_eq!(path_of(st), auto, "{dx} x {dy}: stating the automatic corners leaves the path");
}

#[test]
fn type_x_y_seeds_the_corners_the_path_runs_from_with_rows_along_x_and_along_y() {
    stated_on(70.0, 50.0);
    stated_on(50.0, 110.0);
}
