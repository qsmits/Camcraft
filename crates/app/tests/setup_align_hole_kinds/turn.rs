//! B1. Tracking the two holes of the analytic plate in the parent suite
//! through a change in how the part lies.
use super::*;

fn upright_drill() -> (World, History) {
    let (p, tool) = params(OpType::Drill);
    let (world, mut h) = document(Case::Baked, tool);
    detected(&world, &mut h, "Cut", tool, &SrcRef::Entity("part".into()), p).expect("two upright holes");
    (world, h)
}

fn drill_holes(world: &World) -> Vec<camcraft_app::drilling::Hole> {
    let entity = model::find_by_name(world, "Cut").unwrap();
    let op = model::operation_of(world, &entity).unwrap();
    let OpParams::Drill { holes, .. } = op.params else { panic!("expected Drill") };
    holes
}

#[test]
fn b1_flip_or_setup_move_keeps_each_hole_even_when_centres_swap() {
    use camcraft_app::commands::{CreateSetup, SetOperationSetup};
    for across in [false, true] {
        let (world, mut h) = upright_drill();
        let before = drill_holes(&world);
        let target = if across {
            h.execute(&world, CreateSetup::new(&world, None, None).unwrap());
            "Setup2"
        } else {
            "Setup1"
        };
        h.execute(&world, AlignPartToSetup::preset(&world, target, setup_align::AlignPreset::FlipY).unwrap());
        if across {
            assert_eq!(drill_holes(&world), before, "the other setup has not moved");
            h.execute(&world, SetOperationSetup::new(&world, "Cut", Some(target)).unwrap());
        }
        let after = drill_holes(&world);
        assert_eq!(after.len(), 2);
        for (old, new) in before.iter().zip(&after) {
            assert!((old.xy.x + new.xy.x).abs() < 1e-6);
            assert!((old.radius - new.radius).abs() < 1e-6);
            assert!((new.entry_z - HALF_T).abs() < 1e-6 && (new.floor_z + HALF_T).abs() < 1e-6);
        }
        assert!(h.undo(&world));
        assert_eq!(drill_holes(&world), before);
        assert!(h.redo(&world));
        assert_eq!(drill_holes(&world), after);
    }
}

#[test]
fn b1_model_translation_carries_the_drill_and_both_heights() {
    let (world, mut h) = upright_drill();
    let before = drill_holes(&world);
    let at = Location { pos: Point3::new(1.0, 3.0, -2.0), ..Default::default() };
    h.execute(&world, camcraft_app::commands::MoveModel::new(&world, "part", at).unwrap());
    let after = drill_holes(&world);
    assert_eq!(after.len(), 2);
    for (old, new) in before.iter().zip(&after) {
        assert!((new.xy.x - old.xy.x - 1.0).abs() < 1e-6 && (new.xy.y - old.xy.y - 3.0).abs() < 1e-6);
        assert!((new.entry_z - old.entry_z + 2.0).abs() < 1e-6 && (new.floor_z - old.floor_z + 2.0).abs() < 1e-6);
    }
    assert!(h.undo(&world));
    assert_eq!(drill_holes(&world), before);
}

fn requires_new_picks(world: &World) {
    let why = GenerateOperation::new(world, "Cut").err().expect("old places are unsafe").to_string();
    assert!(why.contains("Cut") && why.contains("pick them again"), "{why}");
    assert!(posting::post_setup_unwritten(world).is_err());
    assert!(camcraft_app::commands::MarkOperationReviewed::new(world, "Cut").is_err(), "review cannot clear a known wrong place");
}

#[test]
fn b1_a_sideways_hole_is_refused_by_name() {
    let (world, mut h) = upright_drill();
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [90.0, 0.0, 0.0]).unwrap());
    requires_new_picks(&world);
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let path = dir.path().join("sideways.camproj");
    camcraft_app::project::save(&world, &path).unwrap();
    let reopened = new_world();
    camcraft_app::project::load(&reopened, &path).unwrap();
    requires_new_picks(&reopened);
    assert!(h.undo(&world));
    GenerateOperation::new(&world, "Cut").expect("undo removes the hold");
}

#[test]
fn b1_an_unrecognised_place_needs_a_new_pick_after_turning() {
    let (world, mut h) = upright_drill();
    let entity = model::find_by_name(&world, "Cut").unwrap();
    let mut op = model::operation_of(&world, &entity).unwrap();
    let OpParams::Drill { holes, .. } = &mut op.params else { panic!("expected Drill") };
    holes[0].xy.x = 100.0;
    h.execute(&world, EditOperationParams::new(&world, "Cut", op.params.clone()).unwrap());
    GenerateOperation::new(&world, "Cut").expect("a typed hole is allowed as modelled");
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 180.0]).unwrap());
    requires_new_picks(&world);
    let found = operation::detect_holes(&world, "Cut", &op.params, Some("Setup1"), &op.src).unwrap();
    h.execute(&world, EditOperationParams::new(&world, "Cut", found.params).unwrap());
    GenerateOperation::new(&world, "Cut").expect("the new list generates");
    assert!(h.undo(&world));
    requires_new_picks(&world);
}

#[test]
fn b1_bore_and_thread_keep_the_selected_hole_after_a_quarter_turn() {
    for kind in [OpType::Bore, OpType::Thread] {
        let (p, tool) = params(kind);
        let (world, mut h) = document(Case::Baked, tool);
        let src = SrcRef::Entity("part".into());
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, src.clone(), p.clone()).unwrap());
        let mut found = operation::detect_holes(&world, "Cut", &p, Some("Setup1"), &src).unwrap();
        let before = match &mut found.params {
            OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => {
                holes.truncate(1);
                holes[0]
            }
            _ => panic!("expected Bore or Thread"),
        };
        h.execute(&world, EditOperationParams::new(&world, "Cut", found.params).unwrap());
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).unwrap());
        let entity = model::find_by_name(&world, "Cut").unwrap();
        let op = model::operation_of(&world, &entity).unwrap();
        match op.params {
            OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => {
                assert_eq!(holes.len(), 1);
                assert!((holes[0].xy.x + before.xy.y).abs() < 1e-6);
                assert!((holes[0].xy.y - before.xy.x).abs() < 1e-6);
            }
            _ => panic!("expected Bore or Thread"),
        }
    }
}

#[test]
fn b1_the_vise_turn_carries_the_drill_in_one_step() {
    use camcraft_app::{commands::vise_turn_place, fixture, vise};

    let (world, mut h) = upright_drill();
    let stock = StockShape::Box { dx: 100.0, dy: 180.0, dz: 30.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -15.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, stock, at).unwrap());
    let before = drill_holes(&world);
    let vise = vise::size("125 mm").unwrap().half_open();
    let batch = vise_turn_place::plan(&world, "Setup1", &vise, 0.0).unwrap();
    assert_eq!(drill_holes(&world), before, "the preview leaves the drill alone");
    h.execute(&world, batch);
    let after = drill_holes(&world);
    assert_eq!(after.len(), 2);
    for (old, new) in before.iter().zip(&after) {
        assert!((new.xy.x + old.xy.y).hypot(new.xy.y - old.xy.x) < 1e-6);
    }
    assert!(!fixture::tagged(&world, Some("Setup1")).is_empty());
    assert!(h.undo(&world));
    assert_eq!(drill_holes(&world), before);
    assert!(fixture::tagged(&world, Some("Setup1")).is_empty());
    assert!(h.redo(&world));
    assert_eq!(drill_holes(&world), after);
}

#[test]
fn b1_a_cached_legacy_drill_stays_held_until_the_page_applies_new_places() {
    use camcraft_app::commands::{EditOperationPage, PageEdit};
    use camcraft_app::operation::OpStatus;
    use camcraft_app::project;

    // Reproduce an old save with the operation generated at the old places
    // after the setup moved. The stamp matches those wrong parameters.
    let (world, mut h) = upright_drill();
    let e = model::find_by_name(&world, "Cut").unwrap();
    let old = model::operation_of(&world, &e).unwrap().params;
    let at = Location { pos: Point3::new(100.0, 0.0, 0.0), rot: [0.0, 0.0, 1.0, 0.0] };
    h.execute(&world, AlignPartToSetup::new(&world, "Setup1", Some(at)).unwrap());
    h.execute(&world, EditOperationParams::new(&world, "Cut", old).unwrap());
    h.execute(&world, GenerateOperation::new(&world, "Cut").unwrap());
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    let reopened = new_world();
    project::open(&reopened, &project::save_text(&world).unwrap()).unwrap();
    let cut = model::find_by_name(&reopened, "Cut").unwrap();
    let review = || operation::post_hold(&reopened, &cut).review;
    assert!(model::toolpath_of(&reopened, &cut).is_some());
    assert!(review() > 0);
    assert!(posting::post_setup_unwritten(&reopened).is_err());

    let op = model::operation_of(&reopened, &cut).unwrap();
    let found = operation::detect_holes(&reopened, "Cut", &op.params, op.setup.as_deref(), &op.src).unwrap();
    let edit = PageEdit { params: Some(found.params), ..Default::default() };
    let page = EditOperationPage::new(&reopened, "Cut", &edit).unwrap();
    assert!(review() > 0, "preview must leave the hold in place");
    assert_eq!(model::operation_of(&reopened, &cut).unwrap(), op);
    let mut edits = History::default();
    edits.execute(&reopened, page);
    assert_eq!(review(), 0);
    let fresh = drill_holes(&reopened);
    assert_eq!(fresh.len(), 2);
    assert!(fresh.iter().all(|h| h.xy.x > 0.0));
    assert!(edits.undo(&reopened));
    assert!(review() > 0);
    assert_eq!(model::operation_of(&reopened, &cut).unwrap(), op);
}

#[test]
fn part_turn_2_legacy_subset_of_identical_holes_needs_review_only_when_turned() {
    use camcraft_app::project;
    use serde_json::{Value, json};

    let world = new_world();
    let mut h = History::default();
    let mesh = Mesh::from_facets(plate([3.4; 2]));
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    h.execute(&world, camcraft_app::commands::CreateSetup::new(&world, None, None).unwrap());
    let (mut p, tool) = params(OpType::Drill);
    let cutter = catalog().into_iter().find(|(n, _)| *n == tool).unwrap().1;
    h.execute(&world, AddTool::new(&world, tool, cutter).unwrap());
    let src = SrcRef::Entity("part".into());
    let OpParams::Drill { holes, .. } = &mut p else { panic!("Drill") };
    *holes = operation::holes_of(&world, Some("Setup1"), &src).unwrap();
    assert_eq!(holes.len(), 2);
    holes.retain(|hole| hole.xy.x > 0.0);
    assert_eq!(holes.len(), 1);
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, src, p).unwrap());
    let mut file: Value = serde_json::from_str(&project::save_text(&world).unwrap()).unwrap();
    let forget_pose = |file: &mut Value| {
        let cut = file["entities"].as_array_mut().unwrap().iter_mut().find(|e| e["name"] == "Cut").unwrap();
        cut["operation"].as_object_mut().unwrap().remove("places_follow_part")
    };
    forget_pose(&mut file);
    let review = |file: &Value| {
        let w = new_world();
        project::open(&w, &file.to_string()).unwrap();
        let cut = model::find_by_name(&w, "Cut").unwrap();
        assert_eq!(drill_holes(&w).len(), 1);
        operation::post_hold(&w, &cut).review
    };
    assert_eq!(review(&file), 0, "an unturned old file needs no confirmation");
    let setup = file["entities"].as_array_mut().unwrap().iter_mut().find(|e| e["name"] == "Setup1").unwrap();
    setup["setup"]["part_alignment"] = json!({"translation":[0,0,0], "rotation":[0,0,1,0]});
    assert!(review(&file) > 0, "the old +X place now hits the other identical hole");

    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 180.0]).unwrap());
    assert!(drill_holes(&world)[0].xy.x < 0.0);
    let mut current = serde_json::from_str(&project::save_text(&world).unwrap()).unwrap();
    assert_eq!(review(&current), 0, "a carried subset has a known pose");
    assert!(forget_pose(&mut current).is_some());
    assert!(review(&current) > 0, "without that pose both holes are possible");
    let opened = new_world();
    project::open(&opened, &current.to_string()).unwrap();
    let mut edits = History::default();
    edits.execute(&opened, camcraft_app::commands::MarkOperationReviewed::new(&opened, "Cut").unwrap());
    let saved = serde_json::from_str(&project::save_text(&opened).unwrap()).unwrap();
    assert_eq!(review(&saved), 0, "save the operator's confirmation with the current pose");
}
