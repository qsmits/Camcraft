//! Raw-stock review 1-4, 8. Provenance: our own stock and program-zero rules.
//! Gate map: covers ui::interact, ui::egui_app::wcs_page, ui::egui_app::setup_orient_pick,
//! app::commands, app::mcp, app::setup_origin, app::posting, app::setup_sheet.

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, BoxPoint, CreateOperation, CreateSetup, GenerateOperation,
    ImportModel, OriginAt, SetSetupStockSource, SetStock, SetWcsOrigin, place_setup_origin,
};
use camcraft_app::geometry::{Point3, cube, quat_from_euler};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::{held_stock, mcp, post, posting, setup_sheet, tools};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::egui_app::test_harness::Harness;
use crate::state::State;

#[path = "carried_zero_review.rs"]
mod review;

const TOOL: &str = "EM-1000-4FL";

fn contour(top: f64, bottom: f64) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(50.0),
        retract_z: Height::fixed(40.0),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn face(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 6.0,
        clearance_z: Height::fixed(50.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn block(flip: bool, cut: bool) -> State {
    machined(cube(Point3::new(5., 5., 0.), Point3::new(95., 55., 18.)), flip, cut)
}

fn machined(mesh: camcraft_app::geometry::Mesh, flip: bool, cut: bool) -> State {
    let mut s = State::new();
    let (w, h) = (&s.world, &mut s.history);
    h.execute(w, ImportModel::from_mesh("part", mesh));
    let raw = StockShape::Box { dx: 100., dy: 60., dz: 20. };
    let at = Location { pos: Point3::new(50., 30., 0.), ..Default::default() };
    h.execute(w, SetStock::new(w, raw, at).unwrap());
    let tool = tools::catalog().into_iter().find(|(n, _)| *n == TOOL).unwrap().1;
    h.execute(w, AddTool::new(w, TOOL, tool).unwrap());
    h.execute(w, CreateSetup::new(w, Some("Setup1"), None).unwrap());
    h.execute(w, CreateSetup::new(w, Some("Setup2"), Some("Setup1")).unwrap());
    if flip {
        let turn = Location { pos: Point3::new(0., 60., 20.), rot: quat_from_euler(std::f64::consts::PI, 0., 0.) };
        h.execute(w, AlignPartToSetup::new(w, "Setup2", Some(turn)).unwrap());
    }
    if setup_stock::effective(w, "Setup2") != Some(StockSource::FromPrevious) {
        h.execute(w, SetSetupStockSource::new(w, "Setup2", StockSource::FromPrevious).unwrap());
    }
    if cut {
        h.execute(w, ActivateSetup::new(w, Some("Setup1")).unwrap());
        for (name, src, p) in [("Top", SrcRef::Stock, face(18.)), ("Sides", SrcRef::Entity("part".into()), contour(18., 0.))] {
            h.execute(w, CreateOperation::new(w, name, TOOL, src, p).unwrap());
            h.execute(w, GenerateOperation::new(w, name).unwrap());
        }
        h.execute(w, ActivateSetup::new(w, Some("Setup2")).unwrap());
        let b = held_stock::held(w, Some("Setup2")).unwrap().unwrap().whole().unwrap();
        let bottom = if flip { 2. } else { 0. };
        close([b.min.x, b.min.y, b.min.z], [5., 5., bottom]);
        close([b.max.x, b.max.y, b.max.z], [95., 55., 18. + bottom]);
    }
    s.doc_version += 1;
    s.wcs_ui.anchor_z = 2;
    s
}

#[track_caller]
fn close(got: [f64; 3], want: [f64; 3]) {
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-3), "got {got:?}, expected {want:?}");
}

const SECOND: Option<&str> = Some("Setup2");

/// Feed a recorded move and the actual post's WCS context to the shipped post.
#[track_caller]
fn check_post(s: &State, expected: [f64; 3], line: &str) {
    let (index, origin @ [x, y, z]) = posting::wcs_context(&s.world, SECOND);
    let stream = format!("; HSMW-CNC v1
PARAM SetupName Setup2
PARAM OperationName Check
PARAM OperationKind 2D Contour
PARAM StartX 25
PARAM StartY 25
PARAM StartZ 30
PARAM ToolKind Flat end mill
PARAM ToolDiameter 6
PARAM SpindleSpeed 3500
PARAM WorkOffset {index}
PARAM OriginX {x}
PARAM OriginY {y}
PARAM OriginZ {z}
PARAM ClearancePlane 30
PARAM RetractPlane 26
PARAM TopOfStock 20
PARAM StockXYLeft 0
PARAM StockXYRight 100
PARAM StockXYFront 0
PARAM StockXYBack 60
PARAM StockZTop 20
PARAM StockZBottom 0
PARAM Coolant off
TOOL 2 FLAT-6
SECTION
Rapid X 25000 Y 25000 Z 30000
Plunge X 25000 Y 25000 Z 10000 F 120000
Rapid X 25000 Y 25000 Z 30000
ENDSECTION
");
    let machine = serde_json::from_str(include_str!("../../../../assets/machines/fehlmann-picomax55.mch")).unwrap();
    let nc = post::engine::run(include_str!("../../../../assets/posts/heidenhain-klartext.cps"), &machine, &stream).unwrap().program;
    assert!(nc.contains(line), "origin {origin:?}, expected {expected:?} and {line}, got\n{nc}");
    close(origin, expected);
}

fn check_top(s: &State, flip: bool) {
    if flip {
        check_post(s, [5., 5., 20.], "L X+20 Y+20 Z-10 R0 F120");
    } else {
        check_post(s, [5., 5., 18.], "L X+20 Y+20 Z-8 R0 F120");
    }
}

fn check_bottom(s: &State, flip: bool) {
    if flip {
        check_post(s, [5., 5., 2.], "L X+20 Y+20 Z+8 R0 F120");
    } else {
        check_post(s, [5., 5., 0.], "L X+20 Y+20 Z+10 R0 F120");
    }
}

#[test]
fn rank1_grid_uses_the_machined_corner() {
    for flip in [false, true] {
        let mut h = super::wcs_page_tests::page(block(flip, true));
        h.get_by_label("SW").click();
        h.run();
        check_top(h.state(), flip);
        h.pick_choice("Z level", "Bottom");
        h.run();
        check_bottom(h.state(), flip);
    }
}

fn mcp_zero(s: &mut State, args: Value) -> Value {
    let msg = json!({"jsonrpc":"2.0", "id":1, "method":"tools/call", "params":{"name":"set_wcs","arguments":args}});
    let reply = mcp::answer_live(&s.world, &mut s.history, None, &msg.to_string()).reply.unwrap();
    serde_json::from_str::<Value>(&reply).unwrap()["result"].clone()
}

fn corner() -> Value {
    json!({"stock_point":{"x":"min","y":"min","z":"max"}})
}

#[test]
fn rank2_mcp_uses_the_machined_corner_before_offset() {
    for flip in [false, true] {
        let mut s = block(flip, true);
        let reply = mcp_zero(&mut s, corner());
        assert_eq!(reply["isError"], false, "{reply}");
        check_top(&s, flip);
        let args = json!({"stock_point":{"x":"center","y":"center","z":"max"}, "offset":[1.,2.,-1.]});
        let reply = mcp_zero(&mut s, args);
        assert_eq!(reply["isError"], false, "{reply}");
        close(posting::wcs_context(&s.world, SECOND).1, [51., 32., if flip { 19. } else { 17. }]);
    }
}

#[test]
fn rank3_stock_box_corner_and_centre_follow_the_cut() {
    for flip in [false, true] {
        let mut s = block(flip, true);
        let w = &s.world;
        let place = |point| place_setup_origin(w, "Setup2", &OriginAt::StockBox(point)).unwrap();
        s.history.execute(w, SetWcsOrigin::for_setup(w, SECOND, place(BoxPoint::Corner)).unwrap());
        check_bottom(&s, flip);
        let p = place(BoxPoint::Centre).pos;
        close([p.x, p.y, p.z], [50., 30., if flip { 11. } else { 9. }]);
    }
}

#[test]
fn rank4_orientation_preview_and_apply_agree() {
    for flip in [false, true] {
        let mut h = Harness::builder().with_size(egui::vec2(700., 900.)).build_ui_state(|ui, st: &mut State| {
            st.drain_actions();
            super::setup_orient_pick::section(ui, st, "Setup2");
        }, block(flip, true));
        h.run();
        h.pick_choice("Orientation point", "From stock box");
        let preview = h.query_by_label_contains("5.0 .. 95.0 x 5.0 .. 55.0").is_some();
        h.get_by_label("Place origin").click();
        h.run();
        check_bottom(h.state(), flip);
        assert!(preview, "the preview must give the bounds of what Setup1 leaves");
    }
}

#[test]
fn rank8_footer_and_sheet_never_name_a_removed_corner() {
    for flip in [false, true] {
        let mut s = block(flip, true);
        let raw = Location { pos: Point3::new(0., 0., 20.), ..Default::default() };
        s.history.execute(&s.world, SetWcsOrigin::new(&s.world, raw).unwrap());
        let footer = super::wcs_footer::origin_text(&s);
        assert!(!footer.contains("top of stock, front-left corner"), "{footer}");
        let sheet = setup_sheet::render(&s.world, SECOND).unwrap();
        assert!(!sheet.contains("top of stock, front-left corner"), "{sheet}");
        check_post(&s, [0., 0., 20.], "L X+25 Y+25 Z-10 R0 F120");
    }
}

#[test]
fn own_and_uncut_keep_the_original_points() {
    let mut s = block(false, false);
    for own in [false, true] {
        if own {
            s.history.execute(&s.world, SetSetupStockSource::new(&s.world, "Setup2", StockSource::Own).unwrap());
        }
        assert_eq!(crate::interact::anchor_points(&s)[6].0, [0., 0., 20.]);
        let loc = place_setup_origin(&s.world, "Setup2", &OriginAt::StockBox(BoxPoint::Centre)).unwrap();
        assert_eq!(loc.pos, Point3::new(50., 30., 10.));
        let reply = mcp_zero(&mut s, corner());
        assert_eq!(reply["isError"], false, "{reply}");
        assert_eq!(posting::wcs_context(&s.world, SECOND).1, [0., 0., 20.]);
        check_post(&s, [0., 0., 20.], "L X+25 Y+25 Z-10 R0 F120");
    }
}
