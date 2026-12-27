//! Any order of steps over one to three vises, parallels and two setups. After each
//! step: nothing that the user placed went along with a stock; what the page says of a
//! hold agrees with the seat check, and with a reading of the box by hand; no two
//! fixtures share a space that did not before; a step that is refused or only planned
//! leaves the saved file as it was, byte for byte.
//! The shadow here is its own: it writes down what CamCraft placed at the time, and asks
//! no record of the document.
//! Provenance: our own tests.

use std::collections::BTreeMap;

use super::*;
use camcraft_app::commands::{
    Command, DeleteFixture, MoveFixture, TurnFixture, UpdateModel, vise_follow::StockInVise, vise_raise::RaiseInVise, vise_refit::TurnInVise, vise_turn_place::TurnAndPlace,
};
use camcraft_app::seat_check::facts::{On, vise_facts};
use camcraft_app::vise::ViseStyle;

#[path = "any_order_shadow.rs"]
mod shadow;
use shadow::{Dice, Stands, across, bars_in, clashes, differ, imported, picture, stock};

const SETUPS: [&str; 2] = ["Setup1", "Setup2"];

/// What CamCraft placed: the vise, the bars in it and the stock, at that time.
type Mine = (Stands, Vec<Stands>, [f64; 6]);

struct Run {
    w: World,
    h: History,
    d: Dice,
    mine: BTreeMap<String, Mine>,
    /// The shadow of each step that can be undone, and of each that can be redone.
    past: Vec<BTreeMap<String, Mine>>,
    future: Vec<BTreeMap<String, Mine>>,
    seen: BTreeMap<&'static str, usize>,
}

impl Run {
    fn count(&mut self, what: &'static str) {
        *self.seen.entry(what).or_default() += 1;
    }

    fn now(&self, setup: &str, vise: &str) -> Option<Mine> {
        let p = picture(&self.w, setup);
        let v = p.get(vise)?.clone();
        let mut bars: Vec<Stands> = bars_in(&p, &v).iter().filter_map(|n| p.get(n).cloned()).collect();
        bars.sort_by(|a, b| format!("{:?}", a.at).cmp(&format!("{:?}", b.at)));
        Some((v, bars, stock(&self.w, setup)?.0))
    }

    fn is_mine(&self, setup: &str, vise: &str) -> bool {
        self.mine.get(vise).is_some_and(|m| self.now(setup, vise).as_ref() == Some(m))
    }

    fn execute(&mut self, cmd: impl Command + 'static) {
        self.past.push(self.mine.clone());
        self.future.clear();
        self.h.execute(&self.w, cmd);
    }

    fn put_down(&mut self, setup: &str, vises: &[String]) {
        for v in vises {
            if let Some(m) = self.now(setup, v) {
                self.mine.insert(v.clone(), m);
            }
        }
    }

    /// The page and the check say the same of every vise.
    fn agrees(&mut self, setup: &'static str, k: u64, step: &str) {
        let what = || format!("job {k}, {setup}, after {step}");
        let found = seat_check::findings(&self.w);
        let p = picture(&self.w, setup);
        for f in vise_facts(&self.w, Some(setup)) {
            let v = &p[&f.vise];
            let against = found.iter().any(|s| s.setup == setup && (s.fixture == f.vise || bars_in(&p, v).contains(&s.fixture)));
            assert!(!(against && f.sound().is_some()), "{}: {f:?}", what());
            let Some((b, _)) = stock(&self.w, setup) else {
                assert!(f.seat.is_none());
                continue;
            };
            let Some(seat) = f.sound() else { continue };
            // By hand: both jaws at the faces of the box, stock along the jaws, and what
            // carries it at its lowest face.
            let q = v.vise.as_ref().expect("a vise");
            let (along, over) = across(&v.at, &b).unwrap_or_else(|| panic!("{}: skew and sound", what()));
            let jaws = if matches!(q.style, ViseStyle::Standard) { (-q.opening, 0.0) } else { (-0.5 * q.opening, 0.5 * q.opening) };
            let near = |a: f64, b: f64| (a - b).abs() <= 1.1e-3;
            assert!(near(over.0, jaws.0) && near(over.1, jaws.1), "{}: {over:?} in {jaws:?}", what());
            assert!(along.1.min(0.5 * q.jaw_width) - along.0.max(-0.5 * q.jaw_width) > 0.0, "{}: nothing along the jaws", what());
            let under = match &seat.on {
                On::Steel { height, .. } => *height,
                _ => 0.0,
            };
            assert!(near(v.at.pos.z + under, b[2]), "{}: {f:?} at {:?}, stock {b:?}", what(), v.at.pos);
            let reach = q.jaw_height - q.seat_height();
            assert!(near(seat.grip, (v.at.pos.z + reach).min(b[5]) - b[2]), "{}: {seat:?}", what());
            assert!(f.above.is_some_and(|a| near(a, b[5] - v.at.pos.z - reach)), "{}", what());
            *self.seen.entry("sound").or_default() += 1;
        }
    }
}

fn job(k: u64, steps: u64) -> BTreeMap<&'static str, usize> {
    let mut d = Dice(k.wrapping_mul(7919).wrapping_add(31));
    let side = [60.0, 80.0, 100.0, 150.0, 240.0];
    let block = |d: &mut Dice| StockShape::Box { dx: d.of(&side).unwrap_or(60.0), dy: d.of(&side).unwrap_or(60.0), dz: d.mm(20, 40) };
    let first = block(&mut d);
    let (w, h) = bare(None, (d.roll(2) == 0).then_some(AlignPreset::FlipX), first);
    let mut r = Run { w, h, d, mine: BTreeMap::new(), past: Vec::new(), future: Vec::new(), seen: BTreeMap::new() };
    r.h = History::default();
    for _ in 0..steps {
        let setup = SETUPS[usize::from(r.d.roll(4) == 0)];
        activate_quietly(&mut r, setup);
        let before = picture(&r.w, setup);
        let others = picture(&r.w, SETUPS[usize::from(setup == SETUPS[0])]);
        let file = project::save_text(&r.w).expect("saves");
        let vises: Vec<String> = before.iter().filter(|(_, s)| s.vise.is_some()).map(|(n, _)| n.clone()).collect();
        let bars: Vec<String> = before.iter().filter(|(_, s)| s.bars.is_some()).map(|(n, _)| n.clone()).collect();
        let any: Vec<String> = before.keys().cloned().collect();
        let step: &'static str;
        let mut refused = false;
        let mut whole: Option<Vec<String>> = None;
        match r.d.roll(20) {
            0..=2 if vises.len() < 3 => {
                let all: Vec<ViseParams> = vise::presets().map(|s| s.half_open()).collect();
                let mut p = r.d.of(&all).expect("listed");
                if let ViseStyle::SelfCentering(sc) = &mut p.style
                    && r.d.roll(3) > 0
                {
                    (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, 3.0, 1.5);
                }
                let turn = 90.0 * r.d.roll(4) as f64;
                if r.d.roll(3) == 0 {
                    step = "a vise by position";
                    let to = at(r.d.mm(-250, 250), r.d.mm(-60, 60), 0.0);
                    let cmd = InsertVise::new(&r.w, &p, Some(setup), VisePlacement::At(to)).expect("a place");
                    r.execute(cmd);
                } else if r.d.roll(3) == 0 {
                    step = "turn and place";
                    match TurnAndPlace::new(&r.w, setup, &p, turn) {
                        Ok(cmd) => {
                            whole = Some(cmd.moved().to_vec());
                            let (new, mine) = (cmd.vise().to_owned(), mine_of(&r, setup, &vises));
                            r.execute(cmd);
                            r.put_down(setup, &mine);
                            r.put_down(setup, &[new]);
                        }
                        Err(_) => refused = true,
                    }
                } else {
                    step = "a fitted vise";
                    match InsertVise::new(&r.w, &p, Some(setup), VisePlacement::FitStockTurned(turn)) {
                        Ok(cmd) => {
                            let name = cmd.name().to_owned();
                            r.execute(cmd);
                            r.put_down(setup, &[name]);
                        }
                        Err(_) => refused = true,
                    }
                }
            }
            3..=6 => {
                step = "stock";
                let to = at(r.d.mm(-4, 4), r.d.mm(-4, 4), r.d.mm(-2, 2));
                let set = SetStock::new(&r.w, block(&mut r.d), to).expect("a stock");
                let mine = mine_of(&r, setup, &vises);
                let cmd = StockInVise::new(&r.w, Some(setup), set);
                assert_eq!(project::save_text(&r.w).expect("saves"), file, "job {k}: a plan of the stock");
                let moved = cmd.moved().to_vec();
                // Nothing that the user placed: a vise that is not CamCraft's, bars in none
                // of its vises.
                let free: Vec<String> = mine.iter().cloned().chain(mine.iter().flat_map(|v| bars_in(&before, &before[v]))).collect();
                assert!(moved.iter().all(|n| free.contains(n)), "job {k}: {moved:?} went, {free:?} are CamCraft's");
                if !moved.is_empty() {
                    r.count("followed");
                }
                whole = Some(moved.clone());
                r.execute(cmd);
                let went: Vec<String> = mine.into_iter().filter(|v| moved.contains(v) || r.now(setup, v).is_some_and(|m| m.0 == r.mine[v].0 && vise_sound(&r.w, setup, v))).collect();
                r.put_down(setup, &went);
            }
            7..=9 => {
                step = "turn the part";
                let deg = [[0.0, 0.0, 90.0], [0.0, 0.0, 180.0], [180.0, 0.0, 0.0], [0.0, 180.0, 0.0]][r.d.roll(4) as usize];
                let mine = mine_of(&r, setup, &vises);
                match TurnInVise::new(&r.w, setup, deg, TurnPivot::PartCentre) {
                    Ok(cmd) => {
                        whole = Some(cmd.moved().to_vec());
                        let went: Vec<String> = cmd.refitted().iter().map(|c| c.vise.clone()).filter(|v| mine.contains(v)).collect();
                        r.execute(cmd);
                        r.put_down(setup, &went);
                        r.count("turned");
                    }
                    Err(_) => refused = true,
                }
            }
            10 | 11 => {
                step = "raise";
                let Some(v) = r.d.of(&vises) else { continue };
                let mine = r.is_mine(setup, &v);
                match RaiseInVise::new(&r.w, Some(setup), &v, r.d.mm(0, 20)) {
                    Ok(cmd) => {
                        whole = Some(cmd.moved().to_vec());
                        r.execute(cmd);
                        let now = picture(&r.w, setup);
                        assert!(bars_in(&now, &now[&v]).len() <= 1, "job {k}: a second pair in {v}");
                        if mine {
                            r.put_down(setup, &[v]);
                        }
                        r.count("raised");
                    }
                    Err(_) => refused = true,
                }
            }
            12 | 13 => {
                step = "place";
                let Some(n) = r.d.of(&any) else { continue };
                let mut to = before[&n].at;
                match r.d.roll(3) {
                    0 => to.pos.x += r.d.mm(-60, 60),
                    1 => to.pos.y += r.d.mm(-5, 5),
                    _ => to.pos.z += r.d.mm(-3, 3),
                }
                let cmd = if r.d.roll(2) == 0 { MoveFixture::new(&r.w, &n, to) } else { MoveFixture::locating(&r.w, &n, to) };
                r.execute(cmd.expect("a place"));
            }
            14 => {
                step = "quarter turn of a fixture";
                let Some(n) = r.d.of(&any) else { continue };
                let cmd = TurnFixture::new(&r.w, &n, 2, 90.0).expect("turns");
                r.execute(cmd);
            }
            15 => {
                step = "typed opening";
                let Some(v) = r.d.of(&vises) else { continue };
                let open = r.d.of(&side).unwrap_or(60.0) + r.d.mm(0, 3);
                match SetVise::opening(&r.w, &v, open) {
                    Ok(cmd) => r.execute(cmd),
                    Err(_) => refused = true,
                }
            }
            16 => {
                step = "import over it";
                let Some(n) = r.d.of(&vises) else { continue };
                let mut steel = before[&n].steel.clone();
                steel.extend(cube(Point3::new(200.0, 0.0, 0.0), Point3::new(210.0, 10.0, 10.0)).facets.iter().copied());
                let cmd = UpdateModel::new(&r.w, &n, Mesh::from_facets(steel)).expect("imports");
                r.execute(cmd);
            }
            17 => {
                step = "put the part in the vise";
                let Some(v) = r.d.of(&vises) else { continue };
                match SeatFixture::new(&r.w, &v) {
                    Ok(cmd) => {
                        whole = Some(cmd.moved().to_vec());
                        r.execute(cmd);
                        r.put_down(setup, &[v]);
                        r.count("seated");
                    }
                    Err(_) => refused = true,
                }
            }
            18 if r.d.roll(3) == 0 => {
                step = "delete";
                let Some(n) = r.d.of(&bars) else { continue };
                let cmd = DeleteFixture::new(&r.w, &n).expect("deletes");
                r.execute(cmd);
            }
            _ => {
                let redo = r.d.roll(2) == 0 && !r.future.is_empty();
                step = if redo { "redo" } else { "undo" };
                if redo {
                    assert!(r.h.redo(&r.w));
                    let was = std::mem::replace(&mut r.mine, r.future.pop().unwrap_or_default());
                    r.past.push(was);
                } else if !r.past.is_empty() {
                    assert!(r.h.undo(&r.w), "job {k}");
                    let was = std::mem::replace(&mut r.mine, r.past.pop().unwrap_or_default());
                    r.future.push(was);
                }
            }
        }
        if refused {
            assert_eq!(project::save_text(&r.w).expect("saves"), file, "job {k}: {step} was refused");
            r.count("refused");
            continue;
        }
        r.count(step);
        let now = picture(&r.w, setup);
        if let Some(said) = whole {
            assert_eq!(differ(&before, &now), said, "job {k}: {step} names each fixture that moved");
            assert!(imported(&before).all(|(n, s)| now.get(n).is_some_and(|t| t.steel == s.steel)), "job {k}: {step} took an imported shape away");
            let was = clashes(&before);
            let new: Vec<_> = clashes(&now).into_iter().filter(|c| !was.contains(c)).collect();
            assert!(new.is_empty(), "job {k}: {step} brings {new:?} into one space");
        }
        if !["undo", "redo"].contains(&step) {
            assert_eq!(picture(&r.w, SETUPS[usize::from(setup == SETUPS[0])]), others, "job {k}: {step} in {setup} moved steel of the other setup");
        }
        for s in SETUPS {
            r.agrees(s, k, step);
        }
    }
    r.seen
}

fn vise_sound(w: &World, setup: &str, vise: &str) -> bool {
    vise_facts(w, Some(setup)).iter().any(|f| f.vise == vise && f.sound().is_some())
}

/// The vises that stand as CamCraft placed them, by the shadow.
fn mine_of(r: &Run, setup: &str, vises: &[String]) -> Vec<String> {
    vises.iter().filter(|v| r.is_mine(setup, v)).cloned().collect()
}

/// The active setup is where the stock is set; it is not a step of the job.
fn activate_quietly(r: &mut Run, setup: &str) {
    if let Ok(cmd) = ActivateSetup::new(&r.w, Some(setup)) {
        cmd.apply(&r.w);
    }
}

fn run(from: u64, jobs: u64, steps: u64) {
    let mut all: BTreeMap<&'static str, usize> = BTreeMap::new();
    for k in from..from + jobs {
        for (what, n) in job(k, steps) {
            *all.entry(what).or_default() += n;
        }
    }
    println!("{jobs} jobs of {steps} steps from {from}: {all:?}");
    for what in ["followed", "turned", "raised", "seated", "sound", "refused", "turn and place", "import over it", "undo", "redo"] {
        assert!(all.get(what).is_some_and(|n| *n > 0), "no {what}: {all:?}");
    }
}

#[test]
fn steps_in_any_order_keep_the_word_of_the_user_and_of_the_check() {
    run(0, 24, 30);
}

/// The long run: `CAMCRAFT_JOBS` jobs from `CAMCRAFT_FROM`.
#[test]
#[ignore = "minutes: the same steps, many more jobs"]
fn many_steps_in_any_order() {
    let of = |k: &str, or: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    run(of("CAMCRAFT_FROM", 1000), of("CAMCRAFT_JOBS", 2000), 40);
}

/// A vise at the side, with nothing in it, has no word on a turn: the stock that the
/// turned setup takes over then waits for an operation, and nobody needs it.
#[test]
fn a_spare_vise_does_not_stop_a_turn_whose_stock_is_not_known() {
    let (world, mut h) = bare(None, None, RAW);
    activate(&world, &mut h, "Setup1");
    h.execute(&world, CreateOperation::new(&world, "Top", TOOL, SrcRef::Stock, face(27.0)).expect("an operation, not generated"));
    activate(&world, &mut h, "Setup2");
    let own = SetStock::new(&world, RAW, Location::default()).expect("its own stock");
    h.execute(&world, own);
    let cmd = InsertVise::new(&world, &low_vise(12.0), Some("Setup2"), VisePlacement::At(at(400.0, 0.0, 0.0))).expect("at the side");
    let (name, was) = (cmd.name().to_owned(), at(400.0, 0.0, 0.0));
    h.execute(&world, cmd);
    assert!(vise_facts(&world, Some("Setup2")).iter().all(|f| f.spare), "{:?}", vise_facts(&world, Some("Setup2")));
    let turn = TurnInVise::new(&world, "Setup2", [180.0, 0.0, 0.0], TurnPivot::PartCentre).expect("turns over");
    assert!(turn.moved().is_empty() && turn.left() == [name.clone()]);
    h.execute(&world, turn);
    assert!(held_stock::standing(&world, Some("Setup2")).is_err(), "the stock is not known then");
    assert_eq!(model::transform_of(&world, &model::find_by_name(&world, &name).expect("there")), Some(was));
}

/// A question that waits for the user on an operation (a new version of the part, #8811)
/// is there after each step that a twin tried out, and after its undo.
#[test]
fn a_review_note_outlives_each_step() {
    let (world, mut h) = bare(None, None, RAW);
    activate(&world, &mut h, "Setup1");
    h.execute(&world, CreateOperation::new(&world, "Top", TOOL, SrcRef::Stock, face(27.0)).expect("an operation"));
    let e = model::find_by_name(&world, "Top").expect("there");
    let mut meta = model::operation_meta_of(&world, &e);
    meta.needs_review.push("check the places".to_owned());
    e.entity_view(&world).set(meta);
    let asks = |what: &str| assert!(model::operation_meta_of(&world, &e).needs_review.contains(&"check the places".to_owned()), "{what}");
    let cmd = InsertVise::new(&world, &low_vise(12.0), Some("Setup1"), VisePlacement::FitStock).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    asks("a vise");
    let set = SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 60.0, dz: 29.0 }, Location::default()).expect("a stock");
    let step = StockInVise::new(&world, Some("Setup1"), set);
    assert_eq!(step.moved(), std::slice::from_ref(&name));
    h.execute(&world, step);
    asks("a stock");
    h.execute(&world, RaiseInVise::new(&world, Some("Setup1"), &name, 19.0).expect("raises"));
    asks("raised");
    h.execute(&world, TurnInVise::new(&world, "Setup1", [180.0, 0.0, 0.0], TurnPivot::PartCentre).expect("turns"));
    asks("turned");
    while h.undo(&world) && model::find_by_name(&world, &name).is_some() {
        asks("undone");
    }
}
