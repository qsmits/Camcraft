//! When the clear verdict of a fixture is worked out again, and how long a path may be.
//! Provenance: our own tests over our own scene.

use std::sync::Arc;

use super::*;

/// The names of the parts of the key that differ between two states of the document.
fn moved(a: &[(&'static str, u64)], b: &[(&'static str, u64)]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = a.iter().filter(|x| !b.contains(x)).chain(b.iter().filter(|x| !a.contains(x))).map(|(n, _)| *n).collect();
    out.dedup();
    out
}

/// What the replay reads is in its key, part by part: each input, changed, moves its own part (and so the
/// verdict is worked out again); a command that changes none of them leaves every part. A part that is taken out
/// of the key, or that reads nothing, leaves its change with no part that moves: this test goes red. The inputs:
/// the operation, its status, its path, its pattern folders, the tool, its holder, the machine and its table,
/// and for each fixture its name, definition, chord error, shape and pose.
#[test]
fn each_input_of_the_replay_moves_its_own_part_of_the_key_and_nothing_else_does() {
    use camcraft_app::commands::{ChangeTool, CreatePatternFolder, DeleteEntity, MoveFixture, SetFixtureFixed, SetToolBody};
    use camcraft_app::fixture_clear::{clear_key, clear_key_parts};
    use camcraft_app::schema::{PatternKind, PatternOrder};
    let base = || {
        let (mut state, (x0, y0, x1)) = face_world();
        add_fixture(&mut state, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
        select(&mut state, "Face1");
        (state, (x0, y0, x1))
    };
    let parts = |s: &State| clear_key_parts(&s.world, "Face1");
    let (state, _) = base();
    let k0 = clear_key(&state.world, "Face1");
    let p0 = parts(&state);
    // A document version that moves, and a change that the replay does not read, keep every part.
    let mut same = base().0;
    same.doc_version += 7;
    same.history.execute(&same.world, ImportModel::from_mesh("Spare", Mesh::from_facets(cube(p(900.0, 900.0, 0.0), p(910.0, 910.0, 10.0)))));
    assert_eq!(parts(&same), p0, "a version that moves and a model that is no fixture: same parts");
    assert_eq!(clear_key(&same.world, "Face1"), k0, "and the same key");

    type Change = Box<dyn Fn(&mut State, (f64, f64, f64))>;
    let changes: Vec<(&[&str], Change)> = vec![
        (&["fixture pose"], Box::new(|s, (x0, y0, _)| {
            let at = Location { pos: p(x0 + 5.0, y0, 0.0), ..Location::default() };
            s.history.execute(&s.world, MoveFixture::new(&s.world, "ClampFar", at).expect("move"));
        })),
        (&["fixture definition"], Box::new(|s, _| {
            let fixed = model::find_by_name(&s.world, "ClampFar").and_then(|e| camcraft_app::fixture::def_of(&s.world, &e)).is_some_and(|d| d.fixed);
            s.history.execute(&s.world, SetFixtureFixed::new(&s.world, "ClampFar", !fixed).expect("fixed"));
        })),
        (&["fixture shape"], Box::new(|s, (x0, y0, x1)| {
            s.history.execute(&s.world, DeleteEntity::new(&s.world, "ClampFar").expect("delete"));
            add_fixture(s, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 270.0, 21.0));
        })),
        (&["fixture error"], Box::new(|s, _| {
            let e = model::find_by_name(&s.world, "ClampFar").expect("fixture");
            camcraft_app::model_fidelity::set(&s.world, &e, Some(2.0));
        })),
        (&["fixture name"], Box::new(|s, (x0, y0, x1)| add_fixture(s, "ClampTwo", p(x0, y0 - 600.0, -5.0), p(x1, y0 - 580.0, 21.0)))),
        (&["machine", "table"], Box::new(|s, _| {
            s.pending.push_back(CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
            s.settle();
        })),
        (&["holder"], Box::new(|s, _| {
            s.history.execute(&s.world, SetToolBody::library(&s.world, "EM-0400-2FL", "BT40 ER32", None, None).expect("holder"));
        })),
        (&["tool"], Box::new(|s, _| {
            let e = model::find_by_name(&s.world, "EM-0400-2FL").expect("tool");
            let t = model::tool_of(&s.world, &e).expect("record");
            s.history.execute(&s.world, ChangeTool::new(&s.world, "EM-0400-2FL", camcraft_app::tools::Tool { shank_d: t.shank_d + 0.5, ..t }).expect("tool"));
        })),
        (&["operation", "path"], Box::new(|s, _| {
            let e = model::find_by_name(&s.world, "Face1").expect("op");
            let mut op = model::operation_of(&s.world, &e).expect("params");
            if let OpParams::Face { stepover, .. } = &mut op.params {
                *stepover = 4.0;
            }
            s.pending.push_back(CommandKind::EditOperationParams { name: "Face1".into(), params: op.params });
            s.pending.push_back(CommandKind::GenerateOperation("Face1".into()));
            s.settle();
        })),
        (&["operation", "status"], Box::new(|s, _| {
            let e = model::find_by_name(&s.world, "Face1").expect("op");
            let mut op = model::operation_of(&s.world, &e).expect("params");
            if let OpParams::Face { feed, .. } = &mut op.params {
                *feed += 100.0;
            }
            s.pending.push_back(CommandKind::EditOperationParams { name: "Face1".into(), params: op.params });
            s.settle();
        })),
        (&["status"], Box::new(|s, _| {
            let w = &s.world;
            s.history.execute(w, camcraft_app::commands::SetStock::new(w, camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 19.0 }, Location::default()).expect("stock"));
        })),
        (&["folders"], Box::new(|s, _| {
            let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 285.0 };
            let w = &s.world;
            s.history.execute(w, CreatePatternFolder::new(w, &kind, PatternOrder::ByTool, &["Face1".to_owned()]).expect("folder"));
        })),
    ];
    for (names, change) in &changes {
        let (mut s, at) = base();
        change(&mut s, at);
        s.doc_version += 1;
        let now = moved(&p0, &parts(&s));
        for n in *names {
            assert!(now.contains(n), "{names:?}: the part '{n}' must move, the parts that moved are {now:?}");
        }
        assert_ne!(clear_key(&s.world, "Face1"), k0, "{names:?}: the key must move");
    }
}

/// A command that changes none of the inputs keeps the verdict that was worked out (the same list, not a new
/// one); a change of an input works it out again. The facets of a mesh are not read again for a command that
/// leaves the mesh as it is.
#[test]
fn a_command_that_changes_none_of_the_inputs_keeps_the_verdict() {
    let (mut state, (x0, y0, x1)) = face_world();
    add_fixture(&mut state, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
    select(&mut state, "Face1");
    let first = state.fixtures_clear_of("Face1");
    assert_eq!(*first, vec!["ClampFar".to_owned()], "the setup");
    for _ in 0..3 {
        state.doc_version += 1;
        assert!(Arc::ptr_eq(&state.fixtures_clear_of("Face1"), &first), "a version that moves and nothing that the replay reads: the verdict stays");
    }
    add_fixture(&mut state, "ClampTwo", p(x0, y0 - 600.0, -5.0), p(x1, y0 - 580.0, 21.0));
    let now = state.fixtures_clear_of("Face1");
    assert!(!Arc::ptr_eq(&now, &first), "a fixture more: worked out again");
    assert_eq!(*now, vec!["ClampFar".to_owned(), "ClampTwo".to_owned()]);
}

/// A path of more than `MAX_MOVES` moves gives no verdict: the fixture stays solid.
#[test]
fn a_path_that_is_too_long_gives_no_verdict() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
    use camcraft_app::fixture_clear::MAX_MOVES;
    use camcraft_app::schema::Toolpath;
    let (mut state, (x0, y0, x1)) = face_world();
    add_fixture(&mut state, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
    assert_eq!(camcraft_app::fixture_clear::clear_of(&state.world, "Face1"), vec!["ClampFar".to_owned()], "the setup: clear");
    for (n, listed) in [(MAX_MOVES, 1), (MAX_MOVES + 1, 0)] {
        let w = &state.world;
        let e = model::find_by_name(w, "Face1").expect("op");
        let moves: Vec<Move> = (0..n).map(|i| Move::new(MoveKind::Feed, p(i as f64 * 1e-4, 1.0, 19.5), p(i as f64 * 1e-4 + 1e-4, 1.0, 19.5), Some(1200.0))).collect();
        let mut op = model::operation_of(w, &e).expect("op");
        e.entity_view(w).set(Toolpath::new(ClPath::new(moves), Vec::new()));
        op.stamp = Some(camcraft_app::operation::op_stamp(w, &op, "Face1").expect("stamp"));
        e.entity_view(w).set(op);
        assert_eq!(camcraft_app::fixture_clear::clear_of(&state.world, "Face1").len(), listed, "{n} moves");
    }
}

/// A path that stays near a fixture for more moves than the cost limit lets (the moves that come near, times
/// the facets of the mesh and a base), and a mesh with more facets, give no verdict: the fixture stays solid.
/// Just under the limit the verdict is given.
#[test]
fn a_path_near_a_mesh_over_the_cost_limit_gives_no_verdict() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
    use camcraft_app::fixture_clear::{MAX_NEAR_WORK, NEAR_BASE};
    use camcraft_app::schema::Toolpath;
    let listed = |moves: usize, jaw: (usize, usize, usize)| {
        let (mut state, (x0, y0, _)) = face_world();
        let mut tris = grid_box(p(x0 - 23.0, y0 - 10.0, -5.0), p(x0 - 3.0, y0 + 70.0, 21.0), jaw);
        tris.extend(grid_box(p(x0 + 63.0, y0 - 10.0, -5.0), p(x0 + 83.0, y0 + 70.0, 21.0), jaw));
        let facets = tris.len() as u64;
        state.history.execute(&state.world, ImportModel::from_mesh("Vise", Mesh::from_facets(tris)));
        state.history.execute(&state.world, TagFixture::new(&state.world, "Vise", None).expect("mark"));
        let w = &state.world;
        let e = model::find_by_name(w, "Face1").expect("op");
        let path: Vec<Move> = (0..moves).map(|i| Move::new(MoveKind::Feed, p(1.0 + (i % 50) as f64 * 1e-3, 1.0, 19.5), p(1.0 + (i % 50) as f64 * 1e-3 + 1e-3, 1.0, 19.5), Some(1200.0))).collect();
        let mut op = model::operation_of(w, &e).expect("op");
        e.entity_view(w).set(Toolpath::new(ClPath::new(path), Vec::new()));
        op.stamp = Some(camcraft_app::operation::op_stamp(w, &op, "Face1").expect("stamp"));
        e.entity_view(w).set(op);
        (camcraft_app::fixture_clear::clear_of(&state.world, "Face1").len(), facets)
    };
    let (_, small) = listed(10, (1, 1, 2));
    let at_limit = (MAX_NEAR_WORK / (NEAR_BASE + small)) as usize;
    assert!(at_limit < camcraft_app::fixture_clear::MAX_MOVES, "the move limit comes after the cost limit: {at_limit}");
    assert_eq!(listed(at_limit, (1, 1, 2)).0, 1, "at the limit: a verdict");
    assert_eq!(listed(at_limit + 1, (1, 1, 2)).0, 0, "one move over it: none");
    // A mesh of more facets lowers the limit of moves.
    let (_, big) = listed(10, (50, 50, 50));
    let fewer = (MAX_NEAR_WORK / (NEAR_BASE + big)) as usize;
    assert!(fewer < at_limit, "more facets, fewer moves");
    assert_eq!(listed(fewer, (50, 50, 50)).0, 1, "a big mesh, at its limit");
    assert_eq!(listed(fewer + 1, (50, 50, 50)).0, 0, "a big mesh, one move over it");
}

/// A closed box of `nx` x `ny` x `nz` cells on its three axes, two facets a cell on each face: every face has
/// the same corners on a shared edge, so the mesh is closed. `4 (nx ny + ny nz + nx nz)` facets.
fn grid_box(lo: Point3, hi: Point3, (nx, ny, nz): (usize, usize, usize)) -> Vec<Triangle> {
    let at = |i: usize, n: usize, a: f64, b: f64| a + (b - a) * i as f64 / n as f64;
    let mut out = Vec::new();
    // Each face: the axis it stands on, its fixed side, and the two axes of its grid.
    for (axis, side) in [(0, false), (0, true), (1, false), (1, true), (2, false), (2, true)] {
        let (u, v) = match axis { 0 => (1, 2), 1 => (0, 2), _ => (0, 1) };
        let n = [nx, ny, nz];
        let (l, h) = ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]);
        for i in 0..n[u] {
            for j in 0..n[v] {
                let corner = |a: usize, b: usize| {
                    let mut c = [0.0; 3];
                    c[axis] = if side { h[axis] } else { l[axis] };
                    c[u] = at(a, n[u], l[u], h[u]);
                    c[v] = at(b, n[v], l[v], h[v]);
                    p(c[0], c[1], c[2])
                };
                let (p00, p10, p11, p01) = (corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1));
                // The turn of the corners is outward on the high side of an axis pair that is (0,1) or (1,2) (or the reverse).
                let flip = side != (axis == 1);
                if flip {
                    out.extend([Triangle::new(p00, p10, p11), Triangle::new(p00, p11, p01)]);
                } else {
                    out.extend([Triangle::new(p00, p11, p10), Triangle::new(p00, p01, p11)]);
                }
            }
        }
    }
    out
}

/// The cost of the clear verdict on the window's thread, for a path of 49,000 moves and one fixture of two jaws
/// that is one closed mesh (about 40, 60,000 and 607,000 facets), with the path outside the box of the fixture and
/// inside it between the jaws: the first read (the selection), a command that changes nothing of it (the key), and
/// a frame. Evidence only (`--ignored --nocapture`, a release build).
#[test]
#[ignore = "measurement: run by hand with --ignored --nocapture"]
fn the_cost_of_the_clear_verdict_of_a_long_path() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
    use camcraft_app::schema::Toolpath;
    use std::time::Instant;
    let n = 49_000_usize;
    for (jaw, label) in [((1, 1, 2), "40"), ((50, 50, 50), "60,000"), ((159, 159, 159), "606,744")] {
        for inside in [false, true] {
            let (mut state, (x0, y0, x1)) = face_world();
            let (a, b) = if inside { (-23.0, 63.0) } else { (-323.0, -237.0) };
            let mut tris = grid_box(p(x0 + a, y0 - 10.0, -5.0), p(x0 + a + 20.0, y0 + 70.0, 21.0), jaw);
            tris.extend(grid_box(p(x0 + b, y0 - 10.0, -5.0), p(x0 + b + 20.0, y0 + 70.0, 21.0), jaw));
            let facets = tris.len();
            state.history.execute(&state.world, ImportModel::from_mesh("Vise", Mesh::from_facets(tris)));
            state.history.execute(&state.world, TagFixture::new(&state.world, "Vise", None).expect("mark"));
            let _ = x1;
            let w = &state.world;
            let e = model::find_by_name(w, "Face1").expect("op");
            let moves: Vec<Move> = (0..n)
                .map(|i| {
                    let (row, col) = (i / 1000, i % 1000);
                    let (s, t) = (col as f64 * 0.06, (col + 1) as f64 * 0.06);
                    let y = (row as f64 * 0.1).min(59.0);
                    Move::new(MoveKind::Feed, p(if row % 2 == 0 { s } else { 60.0 - s }, y, 19.5), p(if row % 2 == 0 { t } else { 60.0 - t }, y, 19.5), Some(1200.0))
                })
                .collect();
            let mut op = model::operation_of(w, &e).expect("op");
            e.entity_view(w).set(Toolpath::new(ClPath::new(moves), Vec::new()));
            op.stamp = Some(camcraft_app::operation::op_stamp(w, &op, "Face1").expect("stamp"));
            e.entity_view(w).set(op);
            state.doc_version += 1;
            let t = Instant::now();
            let first = state.fixtures_clear_of("Face1");
            let selection = t.elapsed();
            state.doc_version += 1;
            let t = Instant::now();
            let _ = state.fixtures_clear_of("Face1");
            let nothing = t.elapsed();
            let t = Instant::now();
            for _ in 0..1000 {
                let _ = state.fixtures_clear_of("Face1");
            }
            let frame = t.elapsed() / 1000;
            let t = Instant::now();
            let _ = camcraft_app::fixture_clear::clear_key(&state.world, "Face1");
            let key = t.elapsed();
            eprintln!("COST {n} moves, {facets} facets ({label}), path {}: listed {}; selection {selection:?}; a command that changes nothing of it {nothing:?}; the key alone {key:?}; a frame {frame:?}", if inside { "inside the box" } else { "outside" }, first.len());
        }
    }
}
