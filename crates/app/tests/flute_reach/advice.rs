//! A new 3D Finish and a new Bore with a catalog tool whose shank is
//! thicker than its cutter, all numbers from the seed: the first finding
//! and the first note name the shank and the flute length that clears it,
//! and a tool with that length has no finding. A lift beside the wall that
//! only the shank spoils is a shank finding, not a rapid through the part;
//! each move that was held is still held.
//!
//! Provenance: our own regression on the repository's public models.

use super::*;
use camcraft_app::commands::{CreateSetup, GenerateOperation};
use camcraft_app::operation::{HoleFilter, detect_holes_filtered, seed_for_tool, seed_params};
use camcraft_app::tools::Tool;

/// Stock: the size and the pose of a box 2 mm past the part on each side.
type Blank = ([f64; 3], [f64; 3]);
const BLOCK: Blank = ([44.0, 34.0, 24.0], [0.0, 0.0, -2.0]);
const PLATE: Blank = ([48.0, 183.0, 19.0], [22.0, 89.5, -2.0]);

struct Cut {
    path: Toolpath,
    warns: Vec<Warning>,
    posts: Result<(), String>,
}

impl Cut {
    /// The moves of the shank findings on the part, and of the rapids into it.
    fn held(&self) -> (Vec<usize>, Vec<usize>) {
        let shank = self.warns.iter().filter_map(|w| if let Warning::ShankHit { at, part: true, .. } = *w { Some(at) } else { None });
        let rapid = self.warns.iter().filter_map(|w| if let Warning::RapidInPart { at } = *w { Some(at) } else { None });
        (shank.collect(), rapid.collect())
    }

    fn note(&self) -> &str {
        self.path.notes.first().map_or("", String::as_str)
    }
}

/// A seeded operation of `kind` on the whole part, its tool ground by
/// `grind`. `holes`: the smallest diameter that Detect holes takes.
fn seeded(part: &str, blank: Blank, kind: OpType, tool: &str, holes: Option<f64>, grind: impl Fn(&mut Tool)) -> Cut {
    let world = new_world();
    let mut h = History::default();
    let imp = ImportModel::new(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(part)).expect("import");
    let src = SrcRef::Entity(imp.name().to_string());
    h.execute(&world, imp);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let ([dx, dy, dz], [x, y, z]) = blank;
    let at = Location { pos: Point3::new(x, y, z), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, at).expect("stock"));
    let mut t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
    grind(&mut t);
    let mut p = seed_params(kind.ordinal());
    seed_for_tool(&world, &mut p, &t);
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "Op1", tool, src, p).expect("create"));
    let e = model::find_by_name(&world, "Op1").expect("op");
    if let Some(min) = holes {
        let op = model::operation_of(&world, &e).expect("op");
        let filter = HoleFilter { min_diameter: Some(min), max_diameter: None, hole_type: None };
        let found = detect_holes_filtered(&world, "Op1", &op.params, op.setup.as_deref(), &op.src, &filter).expect("holes");
        h.execute(&world, EditOperationParams::new(&world, "Op1", found.params).expect("the holes"));
    }
    h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate"));
    let tp = model::toolpath_of(&world, &e).expect("path");
    let posts = camcraft_app::posting::post_setup_unwritten(&world).map(|_| ());
    Cut { path: tp.path.clone(), warns: tp.warnings.clone(), posts }
}

fn finish(grind: impl Fn(&mut Tool)) -> Cut {
    seeded("filleted_block.step", BLOCK, OpType::Finish3D, "BN-0600", None, grind)
}

fn bore(min: f64, grind: impl Fn(&mut Tool)) -> Cut {
    seeded("plate/interface_plate_y.step", PLATE, OpType::Bore, "EM-0300-2FL", Some(min), grind)
}

/// The length that the first finding asks for.
fn asked(c: &Cut) -> f64 {
    let Some(Warning::FluteShort { depth_mm, .. }) = c.warns.first() else {
        panic!("the first finding names the flutes: {:?}", c.warns.iter().take(3).collect::<Vec<_>>());
    };
    *depth_mm
}

#[test]
fn a_new_3d_finish_names_the_flutes_that_clear_its_shank() {
    let short = finish(|_| ());
    let need = asked(&short);
    assert!((need - 22.0).abs() < 1e-6, "stock top Z22 to the floor Z0: {need}");
    assert_eq!(
        short.note(),
        "BN-0600: the shank \u{d8}8.000 mm is thicker than the cutter \u{d8}6.000 mm and meets material above the 15.000 mm flutes; \
         this operation cuts 22.000 mm deep - use a tool with at least 22.000 mm of flutes, or a shank not thicker than the cutter"
    );
    // Nineteen lifts beside the walls carry the shank into the part and the
    // ball clear: they are shank findings, and they still hold the post.
    let (shank, rapid) = short.held();
    assert!(rapid.is_empty(), "no rapid of the edge through the part: {rapid:?}");
    let lifts = shank.iter().filter(|&&i| short.path.moves[i].kind == MoveKind::Rapid).count();
    assert_eq!(lifts, 19, "each lift is still held, as a shank finding");
    assert!(short.posts.is_err(), "the post stays held");

    let long = finish(|t| t.flute_len = need);
    assert_eq!(long.warns, [], "the length that the note names clears every finding");
    assert_eq!(long.path.moves, short.path.moves, "the same path");
}

#[test]
fn a_new_3d_finish_with_a_shank_as_thin_as_its_ball_has_no_finding() {
    let thin = finish(|t| t.shank_d = t.diameter);
    assert_eq!(thin.warns, []);
    assert!(!thin.note().contains("flutes"), "nothing met: {:?}", thin.path.notes);
}

#[test]
fn a_new_bore_names_the_flutes_that_clear_its_shank() {
    // The four plain 8 mm holes.
    let short = bore(7.9, |_| ());
    let need = asked(&short);
    assert!((need - 18.0).abs() < 1e-6, "stock top Z17 to the break-through Z-1: {need}");
    assert!(
        short.note().contains("the shank \u{d8}4.000 mm is thicker than the cutter \u{d8}3.000 mm")
            && short.note().contains("at least 18.000 mm of flutes, or a shank not thicker than the cutter"),
        "{}",
        short.note()
    );
    let (shank, rapid) = short.held();
    assert!(!shank.is_empty() && rapid.is_empty(), "shank {shank:?}, rapid {rapid:?}");
    assert!(short.posts.is_err(), "the post stays held");
    assert_eq!(bore(7.9, |t| t.flute_len = need).warns, [], "that length clears every finding");
    assert_eq!(bore(7.9, |t| t.shank_d = t.diameter).warns, [], "so does the thin shank");
}

/// The two modeled threads of the plate: the cutter's own edge stands on
/// the thread's crest, so those rapids stay rapids into the part, with a
/// long tool also. The shank's lifts beside them are told as the shank's.
#[test]
fn a_rapid_whose_edge_meets_the_part_stays_a_rapid() {
    let long = bore(0.0, |t| t.flute_len = 20.0);
    let (shank, edge) = long.held();
    assert!(shank.is_empty() && !edge.is_empty(), "only the edge: shank {shank:?}, rapid {edge:?}");
    let short = bore(0.0, |_| ());
    let (shank, rapid) = short.held();
    assert_eq!(rapid, edge, "the edge's own rapids keep their name");
    assert!(shank.iter().any(|&i| short.path.moves[i].kind == MoveKind::Rapid), "the shank's lifts: {shank:?}");
}
