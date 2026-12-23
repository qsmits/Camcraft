//! Part turn 1. Keep the identity of each selected bore, even when two swap places.
//! Gate map: covers ui::op_draft, ui::state_history, ui::state_paste.
//! Provenance: original two-bore plate and integer quarter-turn oracle.

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetOperationSetup, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::stock::StockShape;
use camcraft_app::{model, posting};

use super::{live, open};
use crate::state::{CommandKind, State, UiTarget};

type XY = (i32, i32);
type Ids = &'static [usize];
const SETUPS: [&str; 2] = ["Setup1", "Setup2"];
const CUT: &str = "Drill1";
const COPY: &str = "Drill1 Copy";

// Two adjoining 30 mm squares. Use a coarse, closed wall around each
// through hole. A 6 mm pilot fits even across the polygon's flats.
fn plate(centres: [XY; 2]) -> Mesh {
    let mut faces = Vec::new();
    let mut quad = |a, b, c, d| {
        faces.push(Triangle::new(a, b, c));
        faces.push(Triangle::new(a, c, d));
    };
    for ((x, y), cell) in centres.into_iter().zip([-15.0, 15.0]) {
        let wall = |i: i32, z| {
            let angle = std::f64::consts::PI * (f64::from(i % 12) / 6.0 - 0.25);
            Point3::new(f64::from(x) + 4.0 * angle.cos(), f64::from(y) + 4.0 * angle.sin(), z)
        };
        let rim = |i: i32, z| {
            let t = -15.0 + 10.0 * f64::from(i % 3);
            let (x, y) = match (i % 12) / 3 {
                0 => (15.0, t),
                1 => (-t, 15.0),
                2 => (-15.0, -t),
                _ => (t, -15.0),
            };
            Point3::new(cell + x, y, z)
        };
        for i in 0..12 {
            let j = i + 1;
            quad(wall(i, 5.0), rim(i, 5.0), rim(j, 5.0), wall(j, 5.0));
            quad(wall(i, -5.0), wall(j, -5.0), rim(j, -5.0), rim(i, -5.0));
            quad(wall(i, 5.0), wall(j, 5.0), wall(j, -5.0), wall(i, -5.0));
            if rim(i, 5.0).x != 0.0 || rim(j, 5.0).x != 0.0 {
                quad(rim(i, -5.0), rim(j, -5.0), rim(j, 5.0), rim(i, 5.0));
            }
        }
    }
    Mesh::from_facets(faces)
}

fn fixture(centres: [XY; 2]) -> State {
    let mut st = State::new();
    let w = &st.world;
    let h = &mut st.history;
    h.execute(w, ImportModel::from_mesh("Plate", plate(centres)));
    h.execute(w, CreateSetup::new(w, None, None).unwrap());
    let stock = StockShape::Box { dx: 60.0, dy: 30.0, dz: 10.0 };
    h.execute(w, SetStock::new(w, stock, Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() }).unwrap());
    let (tool, drill) = camcraft_app::tools::catalog().into_iter().find(|(t, _)| *t == "DR-0600").unwrap();
    h.execute(w, AddTool::new(w, tool, drill).unwrap());
    let src = SrcRef::Entity("Plate".into());
    let mut params = operation::seed_params(OpType::Drill.ordinal());
    let OpParams::Drill { holes, top_z, clearance_z, bottom_z, retract_z, feed, plunge_feed, .. } = &mut params else { panic!("Drill") };
    *holes = operation::holes_of(w, Some(SETUPS[0]), &src).unwrap();
    holes.sort_by(|a, b| a.xy.x.total_cmp(&b.xy.x));
    (*top_z, *clearance_z, *bottom_z, *retract_z) = (Height::fixed(5.0), Height::fixed(25.0), None, None);
    (*feed, *plunge_feed) = (115.0, 115.0);
    h.execute(w, CreateOperation::new(w, CUT, tool, src, params).unwrap());
    h.execute(w, CreateSetup::new(w, None, Some(SETUPS[0])).unwrap());
    h.execute(w, AlignPartToSetup::turn_by(w, SETUPS[1], [0.0, 0.0, 90.0], TurnPivot::WcsOrigin).unwrap());
    h.clear();
    open(&mut st, CUT);
    st
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Turn(u8), Flip, Move, Keep(usize), Copy, Paste, Apply, Undo, Redo,
}

// Vary the order of the motions, where an edit is made and how long it
// stays pending. Sometimes copy both, sometimes copy the applied subset.
fn steps(mut seed: u32) -> Vec<Step> {
    use Step::*;
    let mut choose = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % n
    };
    let mut plan = vec![Turn(1), Turn(2), Turn(3), Flip, Move];
    for i in 1..plan.len() {
        plan.swap(i, choose(i + 1));
    }
    let edit = 1 + choose(4);
    plan.insert(edit, Keep(choose(2)));
    let undo = edit + 1 + choose(plan.len() - edit);
    plan.splice(undo..undo, [Undo, Redo]);
    let apply = undo + 2 + choose(plan.len() - undo - 1);
    plan.insert(apply, Apply);
    let paste = apply + 1 + choose(plan.len() - apply);
    plan.insert(paste, Paste);
    let copy = if choose(2) == 0 { choose(edit + 1) } else { apply + 1 + choose(paste - apply) };
    plan.insert(copy, Copy);
    let replay = 1 + choose(plan.len());
    plan.splice(replay..replay, [Undo, Redo]);
    plan
}

#[derive(Clone, Copy)]
struct Document {
    // The array index is the permanent identity, even after a 180° turn.
    centres: [[XY; 2]; 2],
    setup: usize,
    stored: Ids,
    pasted: Option<(usize, Ids)>,
}

impl Document {
    fn check(&self, st: &State, pending: Option<Ids>, context: &str) {
        let places = |params: &OpParams, setup: usize, ids: Ids| {
            let OpParams::Drill { holes, .. } = params else { panic!("Drill") };
            assert_eq!(holes.len(), ids.len(), "{context}");
            for (hole, &id) in holes.iter().zip(ids) {
                let (x, y) = self.centres[setup][id];
                let miss = (hole.xy.x - f64::from(x)).hypot(hole.xy.y - f64::from(y));
                assert!(miss < 1e-6 && (hole.entry_z - 5.0).abs() < 1e-6 && (hole.floor_z + 5.0).abs() < 1e-6,
                    "{context} hole {id} should be ({x}, {y}) through the plate, got {hole:?}");
            }
        };
        let check_stored = |name, setup: usize, ids| {
            let op = live(st, name);
            assert_eq!(op.setup.as_deref(), Some(SETUPS[setup]), "{context}");
            places(&op.params, setup, ids);
        };
        check_stored(CUT, self.setup, self.stored);
        assert_eq!(st.op_ui.name, CUT);
        places(&st.op_ui.params, self.setup, pending.unwrap_or(self.stored));
        if let Some((setup, ids)) = self.pasted {
            check_stored(COPY, setup, ids);
        } else {
            assert!(model::find_by_name(&st.world, COPY).is_none(), "{context}");
        }
    }

    // Sample one-hole in-memory posts too. Follow modal XY up to the
    // cycle call, independently of how the post splits the approach.
    fn check_program(&self, st: &State) {
        let mut h = History::default();
        h.execute(&st.world, GenerateOperation::new(&st.world, CUT).unwrap());
        let nc = posting::post_setup_unwritten(&st.world).unwrap().program;
        let (x, y) = self.centres[self.setup][self.stored[0]];
        let (mut a, mut b) = (None, None);
        let mut cycles = 0;
        for line in nc.lines() {
            let mut drill = false;
            for word in line.split_whitespace() {
                if let Some(v) = word.strip_prefix('X') {
                    a = v.parse::<f64>().ok();
                } else if let Some(v) = word.strip_prefix('Y') {
                    b = v.parse::<f64>().ok();
                } else if matches!(word, "G73" | "G81" | "G83") {
                    drill = true;
                }
            }
            if drill {
                assert_eq!((a, b), (Some(f64::from(x)), Some(f64::from(y))), "{nc}");
                cycles += 1;
            }
        }
        assert_eq!(cycles, 1, "{nc}");
        assert!(h.undo(&st.world));
    }
}

fn chains((centres, seed): ([XY; 2], u32), samples: std::ops::Range<u32>) {
    use Step::*;
    let mut st = fixture(centres);
    for chain in samples {
        let plan = steps(seed + chain);
        let mut doc = Document {
            centres: [centres, centres.map(|(x, y)| (-y, x))],
            setup: 0,
            stored: &[0, 1],
            pasted: None,
        };
        let (mut pending, mut clip) = (None, None);
        let (mut done, mut redo) = (Vec::new(), Vec::new());
        for (index, &step) in plan.iter().enumerate() {
            let before = doc;
            let setup = doc.setup;
            match step {
                Turn(_) | Flip => {
                    let angles = match step {
                        Turn(n) => [0.0, 0.0, 90.0 * f64::from(n)],
                        _ => [180.0, 0.0, 0.0],
                    };
                    // An external command can land without applying the page.
                    st.execute_edit(AlignPartToSetup::turn_by(&st.world, SETUPS[setup], angles, TurnPivot::WcsOrigin).unwrap());
                    doc.centres[setup] = doc.centres[setup].map(|(x, y)| match step {
                        Turn(1) => (-y, x),
                        Turn(2) => (-x, -y),
                        Turn(3) => (y, -x),
                        Flip => (x, -y),
                        _ => unreachable!(),
                    });
                }
                Move => {
                    doc.setup = 1 - setup;
                    st.execute_edit(SetOperationSetup::new(&st.world, CUT, Some(SETUPS[doc.setup])).unwrap());
                }
                Keep(id) => {
                    let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("Drill") };
                    holes.remove(1 - id);
                    pending = Some(if id == 0 { &[0][..] } else { &[1][..] });
                }
                Copy => {
                    st.copy_operation(CUT);
                    clip = Some(doc.stored);
                }
                Paste => {
                    st.paste_operation_into(Some(SETUPS[1 - setup]));
                    st.drain_window_commands();
                    doc.pasted = Some((1 - setup, clip.unwrap()));
                    st.ui_target = UiTarget::Operation(CUT.into());
                }
                Apply => {
                    st.apply_operation_params(CUT);
                    st.drain_window_commands();
                    doc.stored = pending.take().unwrap();
                    if chain % 100 == 0 {
                        doc.check_program(&st);
                    }
                }
                Undo if !done.is_empty() => {
                    st.run(CommandKind::Undo);
                    redo.push(doc);
                    doc = done.pop().unwrap();
                }
                Redo if !redo.is_empty() => {
                    st.run(CommandKind::Redo);
                    done.push(doc);
                    doc = redo.pop().unwrap();
                }
                Undo | Redo => st.run(if matches!(step, Undo) { CommandKind::Undo } else { CommandKind::Redo }),
            }
            if matches!(step, Turn(_) | Flip | Move | Paste | Apply) {
                done.push(before);
                redo.clear();
            }
            st.sync_ops_ui();
            let context = format!("chain {} through {index}: {plan:?}", seed + chain);
            assert_eq!(st.history.done_len(), done.len(), "{context}: {}", *st.status);
            doc.check(&st, pending, &context);
        }
        while st.history.can_undo() {
            assert!(st.history.undo(&st.world));
        }
        st.history.clear();
        st.doc_version += 1;
        st.sync_ops_ui();
    }
}

// Four disjoint ranges per plate keep each debug test short. Every
// hundredth chain also generates and reads the in-memory NC program.
const SYMMETRIC: ([XY; 2], u32) = ([(-15, -3), (15, 3)], 0x37a5_efe2);
const ASYMMETRIC: ([XY; 2], u32) = ([(-17, 3), (14, 1)], 0x86d0_7721);

#[test]
fn part_turn_1_symmetric_hole_chains() {
    chains(SYMMETRIC, 0..250);
}

#[test]
fn part_turn_1_symmetric_hole_chains_250() {
    chains(SYMMETRIC, 250..500);
}

#[test]
fn part_turn_1_symmetric_hole_chains_500() {
    chains(SYMMETRIC, 500..750);
}

#[test]
fn part_turn_1_symmetric_hole_chains_750() {
    chains(SYMMETRIC, 750..1000);
}

#[test]
fn part_turn_1_asymmetric_hole_chains() {
    chains(ASYMMETRIC, 0..250);
}

#[test]
fn part_turn_1_asymmetric_hole_chains_250() {
    chains(ASYMMETRIC, 250..500);
}

#[test]
fn part_turn_1_asymmetric_hole_chains_500() {
    chains(ASYMMETRIC, 500..750);
}

#[test]
fn part_turn_1_asymmetric_hole_chains_750() {
    chains(ASYMMETRIC, 750..1000);
}

#[path = "op_draft_turn.rs"]
mod turn;
