//! A material stated after an operation exists moves the numbers that
//! operation took from its tool (the UI flow's tool seed, flow slice 12d,
//! #7910) to the tool's row for the new material, as it moves the plain
//! seed's numbers; a number the user typed stays. Each test prints the
//! numbers before and after.
//!
//! Gate map: covers app::operation::origins (follow), app::operation
//! (seed_for_tool, tool_seeded), app::commands (SetStockMaterial).
//!
//! Provenance: our own tests over our own commands; the tools are catalog
//! entries with one stated mild steel row.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock, SetStockMaterial};
use camcraft_app::cutting;
use camcraft_app::cutting_rows::steps_mut;
use camcraft_app::model;
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;

/// The steel row of the reader's case: S1500 F120, 1.0 mm per level.
const STEEL: CuttingRow = CuttingRow { stepdown: Some(1.0), ..CuttingRow::plain(Some(WorkMaterial::MildSteel), 1500.0, 120.0) };

fn tool(name: &str) -> Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog entry");
    Tool { cutting: vec![STEEL], ..t }
}

/// A test of an operation's kind.
type Is = fn(&OpParams) -> bool;

fn kind(is: Is) -> usize {
    (0..KindInfo::ALL.len()).find(|&i| is(&seed_params(i))).expect("the kind")
}

fn params(w: &World, op: &str) -> OpParams {
    model::find_by_name(w, op).and_then(|e| model::operation_of(w, &e)).expect("op").params
}

/// (feed, stepdown, stepover) of `p`.
fn numbers(p: &OpParams) -> (Option<f64>, Option<f64>, Option<f64>) {
    let mut p = p.clone();
    let feed = cutting::feed_of(&p);
    let (d, o) = steps_mut(&mut p);
    (feed, d.map(|v| *v), o.map(|v| *v))
}

/// A document with `tool`, a stock, and one operation of `kind` made the
/// way the app makes a new operation (its tool's seed), before any
/// material is stated; `edit` changes it as a user would.
fn made(tool_name: &str, kind: usize, edit: impl FnOnce(&mut OpParams)) -> (World, History) {
    let w = new_world();
    let mut h = History::default();
    let t = tool(tool_name);
    h.execute(&w, AddTool::new(&w, "T", t.clone()).expect("tool"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let mut p = seed_params(kind);
    seed_for_tool(&w, &mut p, &t);
    edit(&mut p);
    h.execute(&w, CreateOperation::new(&w, "Op1", "T", SrcRef::Stock, p).expect("op"));
    (w, h)
}

fn steel_after(tool_name: &str, kind: usize, edit: impl FnOnce(&mut OpParams)) -> (OpParams, OpParams) {
    let (w, mut h) = made(tool_name, kind, edit);
    let before = params(&w, "Op1");
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    let after = params(&w, "Op1");
    eprintln!("before {:?} -> after steel {:?}", numbers(&before), numbers(&after));
    (before, after)
}

#[test]
fn a_tool_seeded_face_pocket_contour_and_adaptive_take_the_steel_row_step() {
    let kinds: [(&str, Is); 4] = [
        ("Face", |p| matches!(p, OpParams::Face { .. })),
        ("Pocket", |p| matches!(p, OpParams::Pocket { .. })),
        ("Contour", |p| matches!(p, OpParams::Contour { .. })),
        ("Adaptive", |p| matches!(p, OpParams::Adaptive2D { .. })),
    ];
    for (name, is) in kinds {
        let (before, after) = steel_after("EM-0600-4FL", kind(is), |_| {});
        let (b, a) = (numbers(&before), numbers(&after));
        assert_ne!(b.1, Some(1.0), "{name}: the tool's seed is not the row's step already: {b:?}");
        assert_eq!(a.0, Some(120.0), "{name}: the steel row's feed: {a:?}");
        assert_eq!(a.1, Some(1.0), "{name}: the steel row's 1.0 mm per level, not the tool's seed {b:?}: {a:?}");
        assert_eq!(a.2, b.2, "{name}: the row states no stepover, so it stays: {a:?}");
    }
}

#[test]
fn a_tool_seeded_drill_takes_the_steel_row_feed_and_keeps_its_peck() {
    let (before, after) = steel_after("DR-0600", kind(|p| matches!(p, OpParams::Drill { .. })), |_| {});
    let (OpParams::Drill { feed: bf, peck: bp, .. }, OpParams::Drill { feed: af, plunge_feed: ap, peck: pk, .. }) = (&before, &after) else {
        panic!("a drill");
    };
    eprintln!("drill feed {bf} -> {af}, plunge {ap}, peck {bp} -> {pk}");
    assert!((af - 120.0).abs() < 1e-9 && (ap - 120.0).abs() < 1e-9, "the steel row's feed: {af} / {ap}");
    assert!((bp - pk).abs() < 1e-9, "no row states a peck: the tool's {bp} stays: {pk}");
}

#[test]
fn a_typed_step_stays_when_the_material_moves_the_feed() {
    let (_, after) = steel_after("EM-0600-4FL", kind(|p| matches!(p, OpParams::Pocket { .. })), |p| {
        if let OpParams::Pocket { stepdown, .. } = p {
            *stepdown = 2.2;
        }
    });
    let a = numbers(&after);
    assert_eq!(a.1, Some(2.2), "the typed 2.2 mm stays: {a:?}");
    assert_eq!(a.0, Some(120.0), "the seeded feed still moves: {a:?}");
}

/// The reader of the joined trial (23 Dec): an operation made before the
/// material is stated ends with the numbers of one made after it - the
/// plunge feed too (it stayed at a quarter of the tool's general F, 3.75
/// times the steel row's cutting feed). Every kind that takes a seed from
/// its tool (`tool_seed::proposal`, or the Face's own); a kind that cannot
/// be made on its own with an end mill is named.
#[test]
fn material_last_gives_the_numbers_of_material_first_in_every_kind_with_a_tool_seed() {
    // An end mill, else the tool the kind asks for (a ball-nose, a chamfer
    // mill), each with the steel row.
    let tools = ["EM-0600-4FL", "BN-0600", "CM-0600-90"].map(tool);
    let (mut checked, mut alone) = (Vec::new(), Vec::new());
    for (k, info) in KindInfo::ALL.iter().enumerate() {
        let seed = seed_params(k);
        let Some(t) = tools.iter().find(|t| matches!(seed, OpParams::Face { .. }) || camcraft_app::operation::tool_seed::proposal(&seed, t, None) != Default::default()) else {
            continue;
        };
        let t = tools
            .iter()
            .find(|c| {
                let w = new_world();
                let mut h = History::default();
                h.execute(&w, AddTool::new(&w, "T", (*c).clone()).expect("tool"));
                h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
                let mut p = seed_params(k);
                seed_for_tool(&w, &mut p, c);
                CreateOperation::new(&w, "Op1", "T", SrcRef::Stock, p).is_ok()
            })
            .unwrap_or(t);
        let make = |w: &World, h: &mut History| -> Result<OpParams, String> {
            let mut p = seed_params(k);
            seed_for_tool(w, &mut p, t);
            h.execute(w, CreateOperation::new(w, "Op1", "T", SrcRef::Stock, p).map_err(|e| e.to_string())?);
            Ok(params(w, "Op1"))
        };
        let doc = |steel_first: bool| -> Result<OpParams, String> {
            let w = new_world();
            let mut h = History::default();
            h.execute(&w, AddTool::new(&w, "T", t.clone()).expect("tool"));
            h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
            if steel_first {
                h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
            }
            make(&w, &mut h)?;
            if !steel_first {
                h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
            }
            Ok(params(&w, "Op1"))
        };
        match (doc(false), doc(true)) {
            (Ok(last), Ok(first)) => {
                eprintln!("{}: material last {:?}, material first {:?}", info.label, numbers(&last), numbers(&first));
                assert_eq!(last, first, "{}: material last ends with the numbers of material first", info.label);
                checked.push(info.label);
            }
            (Err(e), _) | (_, Err(e)) => alone.push(format!("{}: {e}", info.label)),
        }
    }
    eprintln!("checked {} kinds: {checked:?}", checked.len());
    eprintln!("not made on their own with an end mill, a ball-nose or a chamfer mill: {alone:#?}");
    assert!(checked.len() >= 17, "the milling kinds were reached: {checked:?}");
}

/// The owner's decision of 23 Dec: what a new Face takes per pass from its
/// tool. An end mill half its diameter, a face mill 2 mm, never deeper than
/// the cutting length; a row's step for the material wins.
mod face_depth {
    use super::*;
    use camcraft_app::commands::EditOperationLinks;
    use camcraft_app::operation::{face_step, face_step_source};
    use camcraft_app::project;
    use camcraft_app::tools::ToolKind;
    use camcraft_app::units::Unit;

    fn plain(d: f64, flute: f64) -> Tool {
        Tool { diameter: d, flute_len: flute, cutting: Vec::new(), ..tool("EM-0600-4FL") }
    }

    /// A face mill body of 63 mm with a cutting length of `apmx`.
    fn indexable(lead: Option<f64>, apmx: f64) -> Tool {
        let facts = camcraft_tools::milling_cutter::IndexableFacts {
            nominal_diameter: 63.0,
            max_diameter: 63.0,
            diameter_basis: camcraft_tools::milling_cutter::DiameterBasis::Nominal,
            lead_angle_deg: lead,
            apmx,
            max_ramp_angle_deg: None,
            insert_grade: None,
            body_material: None,
            occupied_seats: 5,
            engaged_edges_per_insert: 1,
        };
        Tool { indexable: Some(facts), center_cutting: false, ..plain(63.0, apmx) }
    }

    fn face() -> usize {
        kind(|p| matches!(p, OpParams::Face { .. }))
    }

    fn step(p: &OpParams) -> Option<f64> {
        numbers(p).1
    }

    /// A document with the tools of `tools` ("T0", "T1", ...) and a Face
    /// "Op1" made with T0 the way the app makes it.
    fn doc(tools: &[Tool], steel_first: bool, edit: impl FnOnce(&mut OpParams)) -> (World, History) {
        let (w, mut h) = (new_world(), History::default());
        for (i, t) in tools.iter().enumerate() {
            h.execute(&w, AddTool::new(&w, &format!("T{i}"), t.clone()).expect("tool"));
        }
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        if steel_first {
            h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel"));
        }
        let mut p = seed_params(face());
        seed_for_tool(&w, &mut p, &tools[0]);
        edit(&mut p);
        h.execute(&w, CreateOperation::new(&w, "Op1", "T0", SrcRef::Stock, p).expect("op"));
        (w, h)
    }

    fn to_tool(w: &World, h: &mut History, name: &str) -> Option<f64> {
        h.execute(w, EditOperationLinks::new(w, "Op1", Some(name), None).expect("the tool change"));
        step(&params(w, "Op1"))
    }

    #[test]
    fn each_kind_of_cutter_takes_its_own_depth_and_the_page_says_why() {
        let bull = Tool { kind: ToolKind::BullNose, corner_r: 1.0, ..plain(10.0, 22.0) };
        let shell = Tool { center_cutting: false, ..plain(50.0, 12.0) };
        for (what, t, want, says) in [
            ("end mill", plain(10.0, 22.0), 5.0, "= 0.5 x D"),
            ("bull-nose", bull, 5.0, "= 0.5 x D"),
            ("short end mill", plain(16.0, 6.0), 6.0, "= the cutting length"),
            ("45 degree face mill", indexable(Some(45.0), 6.0), 2.0, "= 2.000 mm for a face mill"),
            ("square shoulder mill", indexable(Some(90.0), 9.0), 2.0, "= 2.000 mm for a face mill"),
            ("round-insert mill", indexable(None, 5.0), 2.0, "= 2.000 mm for a face mill"),
            ("high-feed mill", indexable(Some(15.0), 1.2), 1.2, "= the cutting length"),
            ("shell mill", shell, 2.0, "= 2.000 mm for a face mill"),
        ] {
            let (w, _) = doc(std::slice::from_ref(&t), false, |_| {});
            assert_eq!(step(&params(&w, "Op1")), Some(want), "{what}");
            assert_eq!(face_step(&t), Some(want), "{what}");
            assert_eq!(face_step_source(&t, None, want, Unit::Millimeters).as_deref(), Some(says), "{what}");
            assert_eq!(face_step_source(&t, None, want + 0.25, Unit::Millimeters), None, "{what}: a typed number claims no source");
        }
        // The page's words for a step of the tool's own values.
        let steel = Some(WorkMaterial::MildSteel);
        let rowed = Tool { cutting: vec![STEEL], ..plain(10.0, 22.0) };
        assert_eq!(face_step_source(&rowed, steel, 1.0, Unit::Millimeters).as_deref(), Some("from the tool's Mild steel values"));
        assert_eq!(face_step_source(&rowed, steel, 5.0, Unit::Millimeters), None);
    }

    #[test]
    fn the_step_follows_a_tool_change_and_a_typed_one_stays() {
        let rowed = Tool { cutting: vec![STEEL], ..plain(12.0, 26.0) };
        let tools = [plain(10.0, 22.0), indexable(Some(45.0), 6.0), plain(16.0, 32.0), rowed];
        let (w, mut h) = doc(&tools, true, |_| {});
        assert_eq!(step(&params(&w, "Op1")), Some(5.0));
        assert_eq!(to_tool(&w, &mut h, "T1"), Some(2.0), "to a face mill");
        assert_eq!(to_tool(&w, &mut h, "T2"), Some(8.0), "to a bigger end mill");
        assert_eq!(to_tool(&w, &mut h, "T3"), Some(1.0), "the tool's own step for mild steel wins");
        assert_eq!(to_tool(&w, &mut h, "T1"), Some(2.0), "and does not stick to the next tool");
        let (w, mut h) = doc(&tools, true, |p| {
            if let OpParams::Face { stepdown, .. } = p {
                *stepdown = Some(0.8);
            }
        });
        assert_eq!(to_tool(&w, &mut h, "T1"), Some(0.8), "a typed step stays");
    }

    #[test]
    fn material_first_and_last_give_the_same_step_with_and_without_a_row() {
        let rowed = Tool { cutting: vec![STEEL], ..plain(12.0, 26.0) };
        for (t, want) in [(plain(10.0, 22.0), 5.0), (indexable(Some(45.0), 6.0), 2.0), (rowed, 1.0)] {
            let (first, _) = doc(std::slice::from_ref(&t), true, |_| {});
            let (last, mut h) = doc(std::slice::from_ref(&t), false, |_| {});
            h.execute(&last, SetStockMaterial::new(&last, Some(WorkMaterial::MildSteel)).expect("steel"));
            assert_eq!((step(&params(&first, "Op1")), step(&params(&last, "Op1"))), (Some(want), Some(want)));
            // To a material without a row: back to the rule.
            h.execute(&last, SetStockMaterial::new(&last, Some(WorkMaterial::Brass)).expect("brass"));
            assert_eq!(step(&params(&last, "Op1")), face_step(&t));
        }
    }

    #[test]
    fn a_saved_face_keeps_its_depth_on_open_and_on_a_tool_change() {
        // Files of before: the whole cutting length, 0.5 mm, or none stated.
        for saved in [Some(22.0), Some(0.5), None] {
            let tools = [plain(10.0, 22.0), indexable(Some(45.0), 6.0)];
            let (w, _) = doc(&tools, true, |p| {
                if let OpParams::Face { stepdown, .. } = p {
                    *stepdown = saved;
                }
            });
            // A file of before does not remember what was typed.
            let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&w).expect("save")).expect("json");
            for e in file["entities"].as_array_mut().expect("entities") {
                if let Some(op) = e.get_mut("operation").and_then(|o| o.as_object_mut()) {
                    op.remove("origins");
                }
            }
            let old = new_world();
            project::open(&old, &file.to_string()).expect("open the old file");
            let text = project::save_text(&old).expect("save");
            let back = new_world();
            project::open(&back, &text).expect("open");
            assert_eq!(params(&back, "Op1"), params(&w, "Op1"), "{saved:?}: the file's numbers");
            assert_eq!(project::save_text(&back).expect("save again"), text);
            // 22 mm is over the 6 mm cutting length of the face mill: its own.
            let want = if saved == Some(22.0) { Some(2.0) } else { saved };
            assert_eq!(to_tool(&back, &mut History::default(), "T1"), want, "a depth that is not the rule's stays");
        }
    }
}
