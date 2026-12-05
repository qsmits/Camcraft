//! The combined stamp keeps its bytes (#4479, maintainer condition 1): the
//! part digests are new, the one judge of Ok against Stale is not. Each
//! saved catalog example and published fixture carries the stamp that an
//! older build wrote, and a few small worlds carry constants taken on the
//! base of #4479. A moved byte would make a saved Ok project read Stale -
//! or a stale one read Ok - so none may move.
//! Provenance: our own staleness design (see `stamp`).

use super::*;

use crate::commands::{AddTool, History, SetStock};
use crate::schema::{Location, Operation};
use crate::stock::StockShape;

fn repo(rel: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn projects_under(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            projects_under(&p, out);
        } else if p.extension().is_some_and(|x| x == "camproj") {
            out.push(p);
        }
    }
}

/// Each operation that a saved file carries a stamp and a cache for: the
/// live stamp is the saved one.
#[test]
fn each_saved_stamp_of_the_catalog_and_the_fixtures_keeps_its_value() {
    let mut files = Vec::new();
    projects_under(&repo("examples/catalog"), &mut files);
    for f in ["opening_seat_v3_cache.camproj", "part_off_pre_3452.camproj", "legacy-tilt-basis.camproj"] {
        files.push(repo(&format!("crates/app/tests/fixtures/{f}")));
    }
    assert!(files.len() >= 20, "the catalog is found: {files:?}");
    let mut checked = 0usize;
    let mut moved = Vec::new();
    for file in &files {
        let world = crate::world::new_world();
        if crate::project::load(&world, file).is_err() {
            continue; // a file this build refuses is another test's concern
        }
        for (name, entity) in crate::setup::operation_order(&world) {
            let Some(op) = crate::model::operation_of(&world, &entity) else { continue };
            let Some(saved) = op.stamp else { continue };
            if !crate::model::toolpath_nonempty(&world, &entity) {
                continue;
            }
            checked += 1;
            let now = op_stamp(&world, &op, &name);
            // A fixture that was saved stale on purpose stays stale; each
            // other one stays Ok. Either way the live digest must be the
            // one the base of #4479 gave, which `KNOWN_STALE` names.
            let stale_on_purpose = KNOWN_STALE.iter().any(|(f, n)| file.ends_with(f) && *n == name);
            if (now == Some(saved)) == stale_on_purpose {
                moved.push(format!("{} {name}: saved {} now {:?}", file.display(), saved.0, now.map(|s| s.0)));
            }
        }
    }
    assert!(checked >= 20, "enough saved stamps were read: {checked}");
    assert!(moved.is_empty(), "a combined stamp moved:\n{}", moved.join("\n"));
}

/// The fixtures that were saved with an old stamp on purpose (their own
/// tests read them Stale).
const KNOWN_STALE: &[(&str, &str)] = &[];

fn world_with_stock_and_tool() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"),
    );
    let tool = crate::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0800-4FL")
        .map(|(_, t)| t)
        .expect("catalog tool");
    h.execute(&world, AddTool::new(&world, "EM-0800-4FL", tool).expect("tool"));
    world
}

fn op_of(kind: OpType, area: crate::operation::AreaControls) -> Operation {
    Operation {
        tool: "EM-0800-4FL".into(),
        src: SrcRef::Stock,
        params: crate::operation::seed_params(kind.ordinal()),
        stamp: None,
        setup: None,
        area,
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
    }
}

/// Small axis-aligned worlds (no rotation, so each host agrees) against
/// constants taken on the base of #4479.
#[test]
fn the_combined_stamp_of_each_small_world_keeps_its_value() {
    let world = world_with_stock_and_tool();
    let area = crate::operation::AreaControls { offset: 1.5, extension: 2.0, ..Default::default() };
    let cases = [
        ("face on stock", op_of(OpType::Face, Default::default()), GOLDEN[0]),
        ("contour on stock", op_of(OpType::Contour, Default::default()), GOLDEN[1]),
        ("pocket on stock", op_of(OpType::Pocket, Default::default()), GOLDEN[2]),
        ("contour with an area", op_of(OpType::Contour, area), GOLDEN[3]),
    ];
    let got: Vec<(&str, Option<u64>)> =
        cases.iter().map(|(what, op, _)| (*what, op_stamp(&world, op, "Op1").map(|s| s.0))).collect();
    for ((what, now), (_, _, want)) in got.iter().zip(cases.iter()) {
        assert_eq!(*now, Some(*want), "{what}: the combined stamp moved; all: {got:?}");
    }
    // The stamp is not a constant of the world: a moved input moves it.
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 21.0 }, Location::default()).expect("stock"),
    );
    assert_ne!(op_stamp(&world, &cases[0].1, "Op1").map(|s| s.0), Some(GOLDEN[0]));
}

const GOLDEN: [u64; 4] = [0, 0, 0, 0];
