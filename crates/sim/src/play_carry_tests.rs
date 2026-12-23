// Provenance: our own pins of the carried start of a playback, against the
// closed-form solid and against the checks' own carried field.
use super::*;
use crate::cl::MoveKind;
use crate::stock_sim::{CarriedStock, FieldBody, SimOp};

const CELL: f64 = 0.8;

/// A clock that stands still.
fn still() -> Duration {
    Duration::ZERO
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn cuboid(lo: Point3, hi: Point3) -> Vec<Triangle> {
    crate::geometry::cube(lo, hi).facets.to_vec()
}

fn op(name: &str, z: f64, y: f64) -> PlayOpPlan {
    let moves = vec![Move::new(MoveKind::Feed, p(-9.0, y, z), p(49.0, y, z), Some(500.0))];
    PlayOpPlan { name: name.into(), moves, radius: 4.0, ball: false, cone: None, corner: None, drill: false, rotary: None, lathe: None, undercut: None }
}

/// Turned over about X, then set down at a place off the lattice.
fn over() -> LatticeTurn {
    LatticeTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]], [3.37, 31.9, 21.43]).expect("a turn")
}

/// A quarter turn about Z.
fn quarter() -> LatticeTurn {
    LatticeTurn::from_matrix([[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], [-7.21, 0.55, 1.13]).expect("a turn")
}

/// The block 0..40 x 0..30 x 0..20 less a slot 8 wide about `y`, from `z` up.
fn inside(q: Point3, slots: &[(f64, f64)]) -> bool {
    let block = q.x > 0.0 && q.x < 40.0 && q.y > 0.0 && q.y < 30.0 && q.z > 0.0 && q.z < 20.0;
    block && !slots.iter().any(|(y, z)| (q.y - y).abs() < 4.0 && q.z > *z)
}

/// How far `q` is from each plane of that solid: nearer than a cell, the
/// lattice may read either side.
fn clear(q: Point3, slots: &[(f64, f64)]) -> bool {
    let near = |v: f64, at: f64| (v - at).abs() < CELL;
    let block = near(q.x, 0.0) || near(q.x, 40.0) || near(q.y, 0.0) || near(q.y, 30.0) || near(q.z, 0.0) || near(q.z, 20.0);
    !(block || slots.iter().any(|(y, z)| near(q.y, y - 4.0) || near(q.y, y + 4.0) || near(q.z, *z)))
}

fn grid() -> impl Iterator<Item = Point3> {
    (0..24).flat_map(|i| (0..18).flat_map(move |j| (0..14).map(move |k| p(-3.1 + f64::from(i) * 1.97, -2.3 + f64::from(j) * 1.93, -2.2 + f64::from(k) * 1.79))))
}

#[test]
fn the_cuts_of_a_setup_stand_where_the_turn_puts_them() {
    let stage = PlayStage { ops: vec![op("Slot", 12.0, 15.0)], turn: over() };
    let stock = start(&cuboid(p(0.0, 0.0, 0.0), p(40.0, 30.0, 20.0)), std::slice::from_ref(&stage), CELL, (still, &|| false)).expect("a start");
    let slots = [(15.0, 12.0)];
    let mut seen = 0;
    for q in grid().filter(|q| clear(*q, &slots)) {
        assert_eq!(stock.distance(over().apply(q)) < 0.0, inside(q, &slots), "at {q:?} of Setup1");
        seen += 1;
    }
    assert!(seen > 1000, "{seen}");
}

/// Two turns with a cut in each setup: the second one cuts in its own frame.
#[test]
fn a_chain_of_two_setups_keeps_both_cuts() {
    let first = PlayStage { ops: vec![op("One", 12.0, 15.0)], turn: over() };
    // In the second frame the block is y 1.9..31.9, z 1.43..21.43.
    let second = PlayStage { ops: vec![op("Two", 18.0, 6.0)], turn: quarter() };
    let stock = start(&cuboid(p(0.0, 0.0, 0.0), p(40.0, 30.0, 20.0)), &[first, second], CELL, (still, &|| false)).expect("a start");
    let slots = [(15.0, 12.0)];
    for q in grid().filter(|q| clear(*q, &slots)) {
        let r = over().apply(q);
        if [r.y - 2.0, r.y - 10.0, r.z - 18.0].iter().any(|d| d.abs() < CELL) {
            continue;
        }
        let want = inside(q, &slots) && !((r.y - 6.0).abs() < 4.0 && r.z > 18.0);
        assert_eq!(stock.distance(quarter().apply(r)) < 0.0, want, "at {q:?} of the first setup");
    }
}

/// The checks carry a field of their own through the same turn: the two agree
/// on each point that is more than a cell from a surface.
#[test]
fn it_is_the_body_that_the_checks_carry() {
    let block = cuboid(p(0.0, 0.0, 0.0), p(40.0, 30.0, 20.0));
    let one = op("Slot", 12.0, 15.0);
    let stock = start(&block, &[PlayStage { ops: vec![one.clone()], turn: over() }], CELL, (still, &|| false)).expect("a start");
    let lat = crate::stock_sim::lattice_of_grid(&crate::stock_sim::Dexel::from_facets(&block, CELL).expect("a grid"));
    let mut checks = CarriedStock::Field(Box::new(FieldBody::mesh(lat, &block, 4).expect("a field")));
    checks.simulate(&[SimOp { moves: &one.moves, radius: one.radius, ball: false, cone: None, corner: None }]).expect("cut");
    let body = checks.carry(&over()).expect("carried").into_body().expect("columns");
    let mut seen = 0;
    for iy in 0..body.dex.ny {
        for ix in 0..body.dex.nx {
            let (k, c) = (ix + iy * body.dex.nx, body.dex.center(ix, iy));
            let (floor, top) = if body.empty_at(k) { (f64::NAN, f64::NAN) } else { (body.floor_at(k), body.dex.top_at(k)) };
            for z in (0..30).map(|i| -2.03 + f64::from(i)) {
                let view = stock.distance(p(c.x, c.y, z));
                if view.abs() > CELL && !((z - floor).abs() < CELL || (z - top).abs() < CELL) {
                    assert_eq!(view < 0.0, z > floor && z < top, "at {c:?} {z}: {view}, column {floor}..{top}");
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 10_000, "{seen}");
}

#[test]
fn a_stop_and_a_rotary_operation_end_it_by_name() {
    let block = cuboid(p(0.0, 0.0, 0.0), p(40.0, 30.0, 20.0));
    let stage = PlayStage { ops: vec![op("Slot", 12.0, 15.0)], turn: over() };
    assert_eq!(start(&block, std::slice::from_ref(&stage), CELL, (still, &|| true)).err().as_deref(), Some(STOPPED));
    let mut turned = stage;
    turned.ops[0].rotary = Some(crate::verify::RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] });
    let why = start(&block, &[turned], CELL, (still, &|| false)).map(|_| ()).expect_err("refused");
    assert!(why.contains("Slot"), "{why}");
}

/// A start that would hold the playhead too long is given up by name.
#[test]
fn a_long_start_is_given_up() {
    static AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    fn slow() -> Duration {
        Duration::from_secs(AT.fetch_add(3, std::sync::atomic::Ordering::Relaxed))
    }
    let ops = (0..6).map(|i| op(&format!("Slot{i}"), 12.0, 4.0 + 4.0 * f64::from(i))).collect();
    let stage = PlayStage { ops, turn: over() };
    let block = cuboid(p(0.0, 0.0, 0.0), p(40.0, 30.0, 20.0));
    assert_eq!(start(&block, &[stage], CELL, (slow, &|| false)).err().as_deref(), Some(TOO_LONG));
}

/// The tiles are the walk of one thread, bit for bit, whatever their number.
#[test]
fn tiles_cut_the_same_field() {
    let block = build_stock(&cuboid(p(0.3, 0.2, 0.1), p(40.1, 30.7, 20.2)), CELL).expect("a block");
    let Stock::Field(field) = block else { panic!("a field") };
    let ops: Vec<PlayOpPlan> = (0..5).map(|i| op(&format!("Slot{i}"), 9.0 + f64::from(i), 3.0 + 5.7 * f64::from(i))).collect();
    let go = || Ok(Duration::ZERO);
    let cut = |field: &SdfField| {
        let mut whole = Stock::Field(field.clone());
        ops.iter().for_each(|op| cut_op(&mut whole, op, &go).expect("cut"));
        let Stock::Field(f) = whole else { panic!("a field") };
        f
    };
    let one = cut(&field);
    for n in [1, 3, threads().saturating_mul(3), 500] {
        let tiles = field.tiles(n);
        assert!(!tiles.is_empty() && tiles.len() <= n);
        let mut joined = field.clone();
        for tile in tiles {
            joined.join_tile(tile, cut(&field.in_tile(tile)));
        }
        let mut seen = 0;
        for i in 0..60 {
            for j in 0..46 {
                for k in 0..34 {
                    let q = p(-3.0 + f64::from(i) * 0.79, -3.0 + f64::from(j) * 0.81, -3.0 + f64::from(k) * 0.83);
                    assert_eq!(joined.distance(q).to_bits(), one.distance(q).to_bits(), "{n} tiles, at {q:?}");
                    seen += usize::from(one.distance(q) < 0.0);
                }
            }
        }
        assert!(seen > 10_000);
    }
}
