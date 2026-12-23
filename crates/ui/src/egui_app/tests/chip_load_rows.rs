//! #8143: a feed and posted speed pair over the cutting-data table shows
//! before any post: Review up to twice the limit, Post refused above it,
//! each with an Issues row that names the factor, the table and the tool.
//! Provenance: our own page law over `camcraft_app::chip_pair`.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, SetStock, SetWorkMaterial};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{WorkMaterial, catalog};

use crate::egui_app::issues_card::rows::collect;
use crate::operation_state::{OperationState, Word};
use crate::state::State;

fn face(feed: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
        clearance_z: Height::fixed(25.0), cut_z: Height::fixed(19.5), top_z: Some(Height::fixed(20.0)), stepdown: Some(0.5),
        feed, plunge_feed: 300.0, climb: true, picks: Default::default(),
    }
}

fn state_with(material: WorkMaterial) -> State {
    let mut st = State::new();
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog tool");
    // The user's own tool, and feeds that the user states: no material moves them.
    let tool = camcraft_app::tools::Tool { feed: 1000.0, ..tool };
    st.history.execute(&st.world, AddTool::new(&st.world, "EM-0400-2FL", tool).expect("tool"));
    st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(1200.0)).expect("face"));
    let stated = serde_json::json!({ "feed": 1200.0, "plunge_feed": 300.0, "stepdown": 0.5, "stepover": 3.0 });
    st.history.execute(&st.world, EditOperationParams::with_params_patch(&st.world, "Face1", &stated).expect("stated"));
    st.history.execute(&st.world, SetWorkMaterial::new(&st.world, Some(material)).expect("material"));
    st.history.execute(&st.world, GenerateOperation::new(&st.world, "Face1").expect("generate"));
    st
}

fn word(st: &State) -> Word {
    let e = model::find_by_name(&st.world, "Face1").expect("op");
    OperationState::of(&st.world, &e).word
}

#[test]
fn a_pair_up_to_twice_the_table_reads_review_with_an_issues_row_and_the_post_goes_on() {
    // An EM-0400-2FL at the stated feed 1200 in aluminium: x1.50.
    let st = state_with(WorkMaterial::Aluminium6061);
    eprintln!("aluminium: word {:?}", word(&st));
    assert_eq!(word(&st), Word::Review);
    let rows = collect(&st);
    assert!(rows.iter().any(|r| r.cause.contains("Chip load x1.50 of the Aluminium 6061 table for EM-0400-2FL")), "{:?}", rows.iter().map(|r| &r.cause).collect::<Vec<_>>());
    let nc = std::env::temp_dir().join(format!("cc8143-ui-{}.nc", std::process::id()));
    camcraft_app::posting::post_setup(&st.world, &nc).expect("a pair at x1.5 posts");
    let _ = std::fs::remove_file(&nc);
}

#[test]
fn a_pair_over_twice_the_table_reads_post_refused_before_any_post() {
    let mut st = state_with(WorkMaterial::MildSteel);
    let mut p = model::find_by_name(&st.world, "Face1").and_then(|e| model::operation_of(&st.world, &e)).expect("op").params;
    if let OpParams::Face { feed, .. } = &mut p {
        *feed = 16000.0;
    }
    st.history.execute(&st.world, EditOperationParams::new(&st.world, "Face1", p).expect("typed feed"));
    st.history.execute(&st.world, GenerateOperation::new(&st.world, "Face1").expect("regenerate"));
    eprintln!("steel, feed 16000: word {:?}", word(&st));
    assert_eq!(word(&st), Word::PostRefused);
    let rows = collect(&st);
    assert!(rows.iter().any(|r| r.cause.contains("Chip load x25.00 of the Mild steel table for EM-0400-2FL")), "{:?}", rows.iter().map(|r| &r.cause).collect::<Vec<_>>());
}

/// The last review (Fable, S3): a shipped drill states no tool material, so
/// nothing checked its S4500 in steel, and Issues said nothing.
#[test]
fn a_drill_whose_speed_nobody_checked_for_the_material_has_a_review_row() {
    let of = |tool_material, material: Option<WorkMaterial>| {
        let mut st = State::new();
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-1000").map(|(_, t)| t).expect("catalog tool");
        assert_eq!(tool.tool_material, None, "the shipped drill states none");
        let tool = camcraft_app::tools::Tool { tool_material, ..tool };
        st.history.execute(&st.world, AddTool::new(&st.world, "DR-1000", tool.clone()).expect("tool"));
        st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        if material.is_some() {
            st.history.execute(&st.world, SetWorkMaterial::new(&st.world, material).expect("material"));
        }
        let mut p = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::Drill.ordinal());
        camcraft_app::operation::seed_for_tool(&st.world, &mut p, &tool);
        if let OpParams::Drill { holes, bottom_z, top_z, clearance_z, retract_z, .. } = &mut p {
            (*top_z, *clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(30.0), None);
            *holes = vec![camcraft_app::drilling::Hole { xy: camcraft_app::geo2d::Point2::new(30.0, 30.0), radius: 5.0, entry_z: 20.0, floor_z: 5.0, through: false, stepped: false }];
            *bottom_z = Some(Height::fixed(5.0));
        }
        st.history.execute(&st.world, CreateOperation::new(&st.world, "Drill1", "DR-1000", SrcRef::Stock, p).expect("drill"));
        st.history.execute(&st.world, GenerateOperation::new(&st.world, "Drill1").expect("generate"));
        // The kept rows follow their cause: stated, the row goes; undone, it is back.
        let asks = |st: &State| collect(st).iter().filter(|r| r.cause.contains("not checked for")).count();
        let before = asks(&st);
        let stated = camcraft_app::tools::Tool { tool_material: Some(camcraft_app::tools::ToolMaterial::Hss), ..tool.clone() };
        st.history.execute(&st.world, camcraft_app::commands::ChangeTool::new(&st.world, "DR-1000", stated).expect("state it"));
        assert_eq!(asks(&st), 0, "a stated tool material takes the row away");
        st.history.undo(&st.world);
        assert_eq!(asks(&st), before, "undo brings it back");
        collect(&st).into_iter().filter(|r| r.cause.contains("not checked for")).map(|r| (r.level, r.cause.clone(), r.fix.label())).collect::<Vec<_>>()
    };
    let steel = Some(WorkMaterial::MildSteel);
    let rows = of(None, steel);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, crate::egui_app::issues_card::rows::Level::Review);
    assert_eq!(rows[0].1, "Drill1: the speed of DR-1000 was not checked for Mild steel: the tool states no material");
    assert_eq!(rows[0].2, "Open Tool material");
    assert!(of(Some(camcraft_app::tools::ToolMaterial::Hss), steel).is_empty(), "stated: the check runs");
    assert!(of(None, None).is_empty(), "no material: nothing to check for");
}

#[test]
fn the_chip_row_costs_no_judgement_on_a_still_frame_and_shows_on_a_stale_row() {
    let mut st = state_with(WorkMaterial::Aluminium6061);
    let e = model::find_by_name(&st.world, "Face1").expect("op");
    let _ = OperationState::read(&st, &e);
    let _ = collect(&st);
    let computed = st.checks_cache.computed();
    for _ in 0..3 {
        let _ = OperationState::read(&st, &e);
        assert!(collect(&st).iter().any(|r| r.cause.contains("Chip load x1.50")));
    }
    assert_eq!(st.checks_cache.computed(), computed, "a still frame computes no hold and no chip judgement (#2201)");
    // An edit makes the path stale; the row still names the pair.
    let mut p = model::operation_of(&st.world, &e).expect("op").params;
    if let OpParams::Face { stepover, .. } = &mut p {
        *stepover = 2.5;
    }
    st.history.execute(&st.world, EditOperationParams::new(&st.world, "Face1", p).expect("edit"));
    st.doc_version += 1;
    eprintln!("after the edit: word {:?}", word(&st));
    assert_eq!(word(&st), Word::Stale);
    assert!(collect(&st).iter().any(|r| r.cause.contains("Chip load x1.50")), "the stale row names the pair too");
}

/// The reader of the main trial (S4): beside a second finding (the cut
/// deeper than the flutes) the chip load still stands in the closed row's
/// title, not only in the opened row.
#[test]
fn a_chip_load_refusal_beside_a_flute_finding_names_both_in_the_title() {
    let mut st = state_with(WorkMaterial::MildSteel);
    let mut p = model::find_by_name(&st.world, "Face1").and_then(|e| model::operation_of(&st.world, &e)).expect("op").params;
    if let OpParams::Face { feed, cut_z, stepdown, .. } = &mut p {
        *feed = 16000.0;
        *cut_z = Height::fixed(2.0);
        *stepdown = Some(18.0);
    }
    st.history.execute(&st.world, EditOperationParams::new(&st.world, "Face1", p).expect("typed feed and depth"));
    st.history.execute(&st.world, GenerateOperation::new(&st.world, "Face1").expect("regenerate"));
    let rows = collect(&st);
    let row = rows.iter().find(|r| r.cause.starts_with("Face1")).expect("the Face's row");
    let title = row.say.title.clone().unwrap_or_default();
    eprintln!("word {:?}, title {title:?}, groups {}, cause {:?}", word(&st), row.say.groups.len(), row.cause);
    assert!(!row.say.groups.is_empty(), "the fixture has a second finding: {:?}", row.cause);
    assert!(title.contains("Chip load x"), "the closed row names the chip load: {title}");
}

/// A row that still says "Check again" leads to the Checks tab, also when the
/// operation has a warning of its own (it led to the move or the tool).
#[test]
fn a_check_again_row_with_a_warning_shows_the_checks() {
    use camcraft_app::geometry::{Point3, cube};
    let mut st = state_with(WorkMaterial::Aluminium6061);
    let clamp = model::spawn(&st.world, "Clamp1");
    model::set_facets(&st.world, &clamp, cube(Point3::new(200.0, 0.0, 0.0), Point3::new(220.0, 20.0, 10.0)).facets.to_vec().into());
    model::set_rev(&st.world, &clamp, 1);
    st.history.execute(&st.world, camcraft_app::commands::TagFixture::new(&st.world, "Clamp1", None).expect("tagged"));
    st.doc_version += 1;
    assert_eq!(word(&st), Word::CheckAgain);
    let rows = collect(&st);
    let row = rows.iter().find(|r| r.operation() == Some("Face1")).expect("the row of the Face");
    assert!(row.cause.contains("Chip load x1.50") && row.cause.contains("Check again"), "{}", row.cause);
    assert_eq!(row.fix.label(), "Show checks");
}
