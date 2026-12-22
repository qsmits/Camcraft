//! #6367 slice 1: the heights key shows the picked face beside the Cut row
//! of an open Face - the selection and the cut reference side by side - and
//! a Face over its whole source keeps its rows as before.
//! A 20 mm block (model Z 0..20) in a 22 mm stock (top at Z 22).
//! Provenance: our own tests over our own layout; no vendor material.
//! Gate map: covers ui::egui_app::heights_key.

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, SrcRef, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::{PICKED_FACE, short};
use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

/// The block's planar face whose normal is `axis` and whose centre is
/// furthest along it.
pub(crate) fn face_of(state: &State, axis: usize) -> GeoSel {
    let e = model::find_by_name(&state.world, "part").expect("part");
    let f = model::features_of(&state.world, &e).expect("features");
    let centre = |fa: &camcraft_app::geometry::feature::Face| {
        fa.loops.iter().flat_map(|l| l.verts.iter()).map(|&v| f.verts[v as usize][axis]).sum::<f64>()
    };
    let fa = f
        .faces
        .iter()
        .filter(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[axis].abs() > 0.999)
        .max_by(|a, b| centre(a).total_cmp(&centre(b)))
        .expect("face");
    GeoSel { entity: "part".into(), feature: FeatureSel::Face(fa.id) }
}

/// The block in its stock with one Face open: over the block's top face
/// when `src` picks, with `src`'s pick in the page's draft (a wall is
/// refused as a Face source at creation, so the draft carries it).
pub(crate) fn shown(src: impl Fn(&State) -> Option<GeoSel>) -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::SetStock { shape: StockShape::Box { dx: 40.0, dy: 40.0, dz: 22.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    let em = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry");
    state.history.execute(&state.world, AddTool::new(&state.world, TOOL, em).expect("tool"));
    let part = ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 20.0)));
    state.history.execute(&state.world, part);
    let pick = src(&state);
    let source = if pick.is_some() { SrcRef::Selection(vec![face_of(&state, 2)]) } else { SrcRef::Stock };
    let params = seed_params(0);
    let op = CreateOperation::new(&state.world, "F1", TOOL, source, params.clone()).expect("operation");
    state.history.execute(&state.world, op);
    run(&mut state, CommandKind::Select(Some("F1".into())));
    state.op_ui.name = "F1".into();
    state.op_ui.tool = TOOL.into();
    state.op_ui.params = params;
    if let Some(g) = pick {
        state.op_ui.src_kind = 2;
        state.op_ui.geo = vec![g];
    }
    state
}

fn names(state: &State) -> Vec<String> {
    crate::egui_app::heights_key::rows(state).into_iter().map(|r| r.name).collect()
}

#[test]
fn a_picked_top_face_stands_under_the_cut_row_with_its_height_and_the_removal() {
    let state = shown(|s| Some(face_of(s, 2)));
    let rows = crate::egui_app::heights_key::rows(&state);
    let at = rows.iter().position(|r| r.name == "Cut").expect("a Cut row");
    let pick = rows.get(at + 1).expect("a row under Cut");
    assert_eq!(pick.name, PICKED_FACE);
    assert!(pick.value.ends_with("(2.00 mm under the stock top)"), "{}", pick.value);
    let cut: f64 = rows[at].value.split_whitespace().next().and_then(|v| v.parse().ok()).expect("a number");
    let face: f64 = pick.value.split_whitespace().next().and_then(|v| v.parse().ok()).expect("a number");
    assert!((cut - face - 2.0).abs() < 1e-9, "the cut reads the stock top, 2 mm over the face: {cut} vs {face}");
}

#[test]
fn a_side_wall_pick_names_its_reason_in_the_row() {
    let state = shown(|s| Some(face_of(s, 0)));
    let rows = crate::egui_app::heights_key::rows(&state);
    let pick = rows.iter().find(|r| r.name == PICKED_FACE).expect("a picked-face row");
    assert_eq!(pick.value, short(camcraft_app::operation::face_plane::SLOPING));
}

/// Pin: a Face over its whole source shows the rows it showed before.
#[test]
fn a_face_on_the_stock_keeps_its_rows() {
    let state = shown(|_| None);
    let rows = names(&state);
    assert!(!rows.is_empty(), "a Face is open");
    assert!(!rows.iter().any(|n| n == PICKED_FACE), "{rows:?}");
}

/// Pin: a pick list that is empty (Selection, nothing picked yet) shows no
/// row, as a whole source does.
#[test]
fn an_empty_pick_list_shows_no_row() {
    let mut state = shown(|s| Some(face_of(s, 2)));
    state.op_ui.geo.clear();
    assert!(!names(&state).iter().any(|n| n == PICKED_FACE));
}

/// Each refusal has its own few words; an unknown reason reads "no plane".
#[test]
fn each_refusal_has_its_short_words() {
    use camcraft_app::operation::face_plane as fp;
    let several = format!("{} (Z7.000, Z9.000) - pick faces at one height", fp::SEVERAL_LEVELS);
    for (why, words) in [
        (fp::SLOPING, "slopes - no plane"),
        (fp::FACES_DOWN, "faces down - no plane"),
        (fp::NOT_A_FACE, "not a face - no plane"),
        (fp::ABOVE_STOCK, "above the stock"),
        (fp::BELOW_STOCK, "below the stock"),
        (fp::OUTSIDE_STOCK, "outside the stock"),
        (fp::TILTED, "tilted - not proposed"),
        (several.as_str(), "several heights"),
        (fp::NOT_PLANAR, "no plane"),
    ] {
        assert_eq!(short(why), words, "{why}");
    }
}
