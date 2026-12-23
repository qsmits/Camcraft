//! #8305: a vise that stands at the raw block of a turned setup has one row
//! in Issues, the Fixture check does not pass, and the row's button seats the
//! vise in one undo step. The vise dialog reads a machined stock once for
//! each change, not on each frame.
//! Gate map: covers ui::egui_app::issues_card (seat_rows, checks, rows), ui::state_vise.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, ImportModel, InsertVise, LoadMachine, SetStock,
    VisePlacement,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::vise_fit::VisePreview;

use crate::egui_app::issues_card::checks::{self, Check, Verdict};
use crate::egui_app::issues_card::rows::{self, Fix, Level};
use crate::state::{FixtureLibDialog, State};

const TOOL: &str = "EM-1000-4FL";

fn face(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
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

/// A 29 mm block faced to Z 27 in a vise, turned over in Setup2, with the vise
/// of that setup where the raw block ended (Z -2). Both setups hold the part:
/// one without workholding never reads "Fixture passed".
fn job() -> (State, String) {
    let mut st = State::new();
    let (w, h) = (&st.world, &mut st.history);
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    h.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("machine"));
    h.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 27.0))));
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 64.0, dy: 53.72, dz: 29.0 }, Location::default()).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(w, AddTool::new(w, TOOL, tool).expect("tool"));
    h.execute(w, CreateSetup::new(w, Some("Setup1"), None).expect("Setup1"));
    h.execute(w, CreateSetup::new(w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(w, AlignPartToSetup::preset(w, "Setup2", AlignPreset::FlipX).expect("flip"));
    for (setup, op, cut) in [("Setup1", "Top", 27.0), ("Setup2", "Back", 27.0)] {
        h.execute(w, ActivateSetup::new(w, Some(setup)).expect("activate"));
        h.execute(w, CreateOperation::new(w, op, TOOL, SrcRef::Stock, face(cut)).expect("op"));
        h.execute(w, GenerateOperation::new(w, op).expect("generate"));
    }
    let mut p = camcraft_app::vise::size("5 in").expect("5 in").params(53.72);
    (p.jaw_height, p.housing_height) = (12.0, 12.0);
    let first = Location { pos: Point3::new(0.0, 26.86, 0.0), ..Default::default() };
    let cmd = InsertVise::new(w, &p, Some("Setup1"), VisePlacement::At(first)).expect("vise of Setup1");
    h.execute(w, cmd);
    let at = Location { pos: Point3::new(0.0, 26.86, -2.0), ..Default::default() };
    let cmd = InsertVise::new(w, &p, Some("Setup2"), VisePlacement::At(at)).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(w, cmd);
    st.doc_version += 1;
    (st, name)
}

fn z(st: &State, name: &str) -> f64 {
    model::transform_of(&st.world, &model::find_by_name(&st.world, name).expect("vise")).unwrap_or_default().pos.z
}

fn fixture_verdict(st: &State) -> (Verdict, String) {
    let row = checks::collect(st).into_iter().find(|r| r.check == Check::Fixture).expect("the Fixture row");
    (row.verdict, row.cause)
}

#[test]
fn a_vise_at_the_raw_block_has_a_row_that_seats_it_and_the_check_does_not_pass() {
    let (mut st, name) = job();
    let fix = Fix::SeatFixture(name.clone(), Some(rows::HeldBy::Jaws));
    let row = rows::collect(&st).into_iter().find(|r| r.fix == fix).expect("the row");
    assert!(row.level == Level::Failed && row.cause.contains("2.000 mm up"), "{row:?}");
    let (verdict, cause) = fixture_verdict(&st);
    assert!(verdict == Verdict::Failed && cause.contains(&name), "{cause}");
    assert_eq!(z(&st, &name), -2.0, "nothing moves before the button");

    crate::egui_app::issues_card::apply(&mut st, fix.clone());
    assert!(z(&st, &name).abs() < 1e-6, "{}", z(&st, &name));
    assert!(!rows::collect(&st).iter().any(|r| r.fix == fix));
    assert_eq!(fixture_verdict(&st).0, Verdict::Passed);

    assert!(st.history.undo(&st.world));
    st.doc_version += 1;
    assert_eq!(z(&st, &name), -2.0, "one undo step");
    assert!(rows::collect(&st).iter().any(|r| r.fix == fix), "and the row is back");
}

#[test]
fn a_changed_raw_stock_takes_the_mark_off_and_has_a_row() {
    let (mut st, _) = job();
    let mark = |st: &State| crate::egui_app::setup_home::checklist::workholding(st, Some("Setup1"));
    assert_eq!(mark(&st).0, crate::egui_app::op_page::groups::Check::Set, "{:?}", mark(&st));
    let raised = Location { pos: Point3::new(0.0, 0.0, 2.0), ..Default::default() };
    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some("Setup1")).expect("activate"));
    let stock = SetStock::new(&st.world, StockShape::Box { dx: 64.0, dy: 53.72, dz: 29.0 }, raised).expect("stock");
    st.history.execute(&st.world, stock);
    st.doc_version += 1;
    let (check, words) = mark(&st);
    assert!(check == crate::egui_app::op_page::groups::Check::Issue && words.contains("not on the stock"), "{words}");
    let title = rows::collect(&st).into_iter().find_map(|r| r.say.title.filter(|t| t.starts_with("Setup1:"))).expect("the row");
    assert!(title.ends_with("is not on the stock."), "{title}");
}

#[test]
fn the_vise_dialog_fits_to_the_machined_stock_and_reads_it_once_for_each_change() {
    let (mut st, _) = job();
    st.open_vise_dialog("Setup2".into());
    st.read_vise_fit();
    let fit = |st: &State| match st.fixture_lib.as_ref() {
        Some(FixtureLibDialog::Vise(d)) => d.fit.clone(),
        _ => None,
    };
    assert!(matches!(fit(&st), Some(VisePreview::Fits { at, .. }) if at.z.abs() < 1e-6), "{:?}", fit(&st));
    // A frame with no change keeps the answer; a marked one shows that.
    let Some(FixtureLibDialog::Vise(d)) = st.fixture_lib.as_mut() else { panic!("the dialog") };
    d.fit = Some(VisePreview::NoStock);
    st.read_vise_fit();
    assert_eq!(fit(&st), Some(VisePreview::NoStock), "read again on a still frame");
    st.doc_version += 1;
    st.read_vise_fit();
    assert!(matches!(fit(&st), Some(VisePreview::Fits { .. })), "a change reads it again");
}

#[test]
fn the_user_says_that_the_part_hangs_and_the_row_goes() {
    let (mut st, name) = job();
    let about = |st: &State| rows::collect(st).into_iter().filter(|r| r.subject() == Some(name.as_str())).count();
    assert!(about(&st) > 0);
    crate::egui_app::issues_card::apply(&mut st, Fix::ConfirmHang(name.clone()));
    assert_eq!(z(&st, &name), -2.0, "the word moves nothing");
    assert_eq!(about(&st), 0, "{:?}", rows::collect(&st));
    assert_eq!(fixture_verdict(&st).0, Verdict::Passed);
}

/// A right imported vise with a mesh error over 0.1 mm is held by the box round it: the
/// row says why, and its button opens the page where a finer import is set.
#[test]
fn a_fixture_that_is_held_by_its_box_says_what_helps() {
    let (mut st, name) = job();
    let p = Point3::new;
    let w = &st.world;
    st.history.execute(w, camcraft_app::commands::DeleteEntity::new(w, &name).expect("the built vise goes"));
    let mut t = cube(p(-60.0, 26.86, -40.0), p(60.0, 90.0, 12.0)).facets.to_vec();
    t.extend(cube(p(-60.0, -90.0, -40.0), p(60.0, -26.86, 12.0)).facets.iter().copied());
    st.history.execute(w, ImportModel::from_mesh("My vise", camcraft_app::geometry::Mesh::from_facets(t)));
    st.history.execute(w, camcraft_app::commands::TagFixture::new(w, "My vise", Some("Setup2")).expect("tag"));
    let boxed = |st: &State| rows::collect(st).into_iter().find(|r| r.title().contains("too coarsely"));
    st.doc_version += 1;
    assert!(boxed(&st).is_none(), "an exact mesh: {:?}", boxed(&st));
    let vise = model::find_by_name(&st.world, "My vise").expect("vise");
    camcraft_app::model_fidelity::set(&st.world, &vise, Some(0.1));
    st.doc_version += 1;
    assert!(boxed(&st).is_none(), "0.1 mm is an allowance at its faces: {:?}", boxed(&st));
    for (by_file, fix, words) in [
        (false, Fix::ImportFiner("My vise".into()), "raise the STEP facet budget under Import detail"),
        (true, Fix::ShowFixture("My vise".into()), "export it from CAD with a finer tolerance"),
    ] {
        camcraft_app::model_fidelity::set_with_cause(&st.world, &vise, Some(0.2), by_file);
        st.doc_version += 1;
        let row = boxed(&st).expect("the row");
        assert!(row.fix == fix && row.say.stops && row.cause.contains("known to 0.200 mm only") && row.cause.contains(words), "{row:?}");
        let gate = camcraft_app::posting::verification_gate(&st.world);
        assert!(gate.iter().any(|g| g.contains(words)), "the refusal says the same: {gate:?}");
    }
}

/// The button unfolds the import detail on the page of the fixture.
#[test]
fn the_button_opens_the_import_detail() {
    let ctx = egui::Context::default();
    let (mut st, _) = job();
    crate::egui_app::issues_card::run_fix(&ctx, &mut st, Fix::ImportFiner("part".into()));
    let shown = std::cell::Cell::new(false);
    ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::egui_app::layout::grammar::fold_as(ui, ("model-import", "part"), "Import detail", &[], |_| shown.set(true));
    }).textures_delta.clear();
    assert!(shown.get(), "the fold is open");
}
