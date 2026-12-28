//! #9632: random commands over three setups, two tools (also with other edges) and three materials.
//!
//! The oracle, after each command, for the feed of each operation:
//! - a typed one is never above the number that was typed, and gives a tooth at most what it gave
//!   when it was typed;
//! - one that nobody typed gives a tooth at most what the tool states for the material of the
//!   block, and the plunge feed is at most a quarter of it.
//!
//! At the end undo gives the first document back and redo the last one.
//! Provenance: our own tests.

use std::collections::BTreeMap;

use camcraft_app::commands::operation::remember;
use camcraft_app::commands::turn_places::Places;
use camcraft_app::commands::{ChangeTool, PasteOperation, SetOperationSetup};
use camcraft_app::operation::OpParams;
use camcraft_app::schema::Operation;
use camcraft_app::cutting_rows;

use super::*;

const TINY: f64 = 1e-6;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, of: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("a small number") % of
    }
}

fn ops(d: &Doc) -> BTreeMap<String, Operation> {
    model::named_entities(&d.w).into_iter().filter_map(|(n, e)| Some((n, model::operation_of(&d.w, &e)?))).collect()
}

fn tool(d: &Doc, name: &str) -> Tool {
    model::find_by_name(&d.w, name).and_then(|e| model::tool_of(&d.w, &e)).expect("tool")
}

/// The edges of the tool.
fn edges(t: &Tool) -> f64 {
    t.flutes.map_or(1.0, f64::from)
}

/// The edges that pass in a minute.
fn teeth(d: &Doc, op: &Operation) -> f64 {
    let t = tool(d, &op.tool);
    posting::posted_rpm_in(&d.w, op, &t) * edges(&t)
}

/// The feed and the plunge feed.
fn pair(p: &OpParams) -> [f64; 2] {
    let OpParams::Face { feed, plunge_feed, .. } = p else { panic!("a Face") };
    [*feed, *plunge_feed]
}

/// The feed and the plunge feed that the user typed, and what each gave a tooth then.
type Typed = [(f64, f64); 2];

#[test]
fn no_command_raises_a_typed_feed_or_a_chip_over_the_tool() {
    let (mut his, mut its) = (0, 0);
    for seed in 0..60 {
        let (a, b) = sequence(seed);
        (his, its) = (his + a, its + b);
    }
    println!("{his} typed feeds and {its} of the tool compared");
    assert!(his > 1000 && its > 1000, "{his} {its}");
}

fn sequence(seed: u64) -> (usize, usize) {
    let mut dice = Dice(9632 + seed);
    let mut d = Doc::empty((4000.0, 1200.0), &[(STEEL, 1500.0, 120.0), (BRASS, 5000.0, 600.0)]);
    d.tool("T2", (3000.0, 1200.0), &[(BRASS, 4000.0, 240.0)]);
    let (first, mut done) = (project::save_text(&d.w).expect("save"), 0);
    let materials = [STEEL, BRASS, Some(WorkMaterial::Stainless304), None];
    let mut typed: BTreeMap<String, Typed> = BTreeMap::new();
    let mut clip: Option<(Operation, Places, Option<Typed>)> = None;
    for i in 1..=3 {
        d.setup(None);
        d.on(i);
        d.stock();
        done += 3;
    }
    let (mut said, mut compared, mut made) = (Vec::new(), (0, 0), 0);
    for _ in 0..40 {
        let (before, i) = (ops(&d), 1 + dice.roll(3));
        let some = before.keys().nth(dice.roll(before.len().max(1))).cloned();
        let m = materials[dice.roll(4)];
        let what = match (dice.roll(12), some) {
            (0 | 1, _) => {
                d.on(i);
                done += 1;
                let Ok(pick) = SetStockMaterial::new(&d.w, m) else { continue };
                d.h.execute(&d.w, pick);
                done += 1;
                format!("{m:?} for the stock of Setup{i}")
            }
            (2, _) => {
                let Ok(pick) = SetWorkMaterial::new(&d.w, m) else { continue };
                d.h.execute(&d.w, pick);
                done += 1;
                format!("{m:?} for the document")
            }
            (3 | 4, _) if i > 1 => {
                let to = [StockSource::Own, StockSource::FromPrevious][dice.roll(2)];
                let Ok(source) = SetSetupStockSource::new(&d.w, &name(i), to) else { continue };
                d.h.execute(&d.w, source);
                done += 1;
                format!("{to:?} for Setup{i}")
            }
            (5, _) => {
                if setup::stock_entity(&d.w, Some(&name(i))).is_some() {
                    d.delete_stock(i);
                    done += 1;
                    format!("the stock of Setup{i} is deleted")
                } else {
                    d.on(i);
                    d.stock();
                    done += 2;
                    format!("a stock for Setup{i}")
                }
            }
            (6, Some(op)) => {
                let (feed, plunge) = ([120.0, 240.0, 300.0, 600.0, 1200.0][dice.roll(5)], [100.0, 300.0][dice.roll(2)]);
                let Ok(edit) = EditOperationParams::with_params_patch(&d.w, &op, &json!({ "feed": feed, "plunge_feed": plunge })) else { continue };
                d.h.execute(&d.w, edit);
                done += 1;
                let teeth = teeth(&d, &before[&op]);
                typed.insert(op.clone(), [feed, plunge].map(|f| (f, f / teeth)));
                format!("F{feed} and F{plunge} typed for {op}")
            }
            (7, Some(op)) => {
                let Ok(to) = SetOperationSetup::new(&d.w, &op, Some(&name(i))) else { continue };
                d.h.execute(&d.w, to);
                done += 1;
                format!("{op} to Setup{i}")
            }
            (8, Some(op)) => {
                let it = remember(&d.w, &before[&op]);
                let places = Places::copy(&d.w, &it);
                clip = Some((it, places, typed.get(&op).copied()));
                continue;
            }
            (9, _) if clip.is_some() => {
                let Some((mut op, places, was)) = clip.clone() else { continue };
                let (key, mut notes) = (format!("Paste{made}"), Vec::new());
                places.place(&d.w, &key, &mut op, &mut notes).expect("place");
                let Ok(paste) = PasteOperation::new(&d.w, &key, op, notes) else { continue };
                d.h.execute(&d.w, paste);
                (made, done) = (made + 1, done + 1);
                typed.extend(was.map(|was| (key.clone(), was)));
                format!("paste {key}")
            }
            (10, Some(op)) => {
                let off = !before[&op].suppressed;
                d.h.execute(&d.w, EditOperationParams::with_suppressed(&d.w, &op, off).expect("on or off"));
                done += 1;
                format!("{op} off: {off}")
            }
            (11, _) => {
                let key = ["T", "T2"][dice.roll(2)];
                let t = tool(&d, key);
                let flutes = if t.flutes == Some(4) { 2 } else { 4 };
                let Ok(edit) = ChangeTool::new(&d.w, key, Tool { flutes: Some(flutes), ..t }) else { continue };
                d.h.execute(&d.w, edit);
                done += 1;
                format!("{key} with {flutes} edges")
            }
            _ => {
                d.on(i);
                let t = ["T", "T2"][dice.roll(2)];
                let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Face").expect("kind"));
                seed_for_tool(&d.w, &mut p, &tool(&d, t));
                done += 1;
                let key = format!("New{made}");
                let Ok(new) = CreateOperation::new(&d.w, &key, t, SrcRef::Stock, p) else { continue };
                d.h.execute(&d.w, new);
                (made, done) = (made + 1, done + 1);
                format!("{key} with {t} in Setup{i}")
            }
        };
        said.push(what);
        for (key, op) in ops(&d) {
            let t = tool(&d, &op.tool);
            let (teeth, now) = (teeth(&d, &op), pair(&op.params));
            let setup = op.setup.clone().unwrap_or_else(|| "Setup1".to_owned());
            let row = cutting_rows::row_in(&t, d.reads(setup[5..].parse().expect("a number"))).expect("a row");
            for (at, now) in now.into_iter().enumerate() {
                let tell = || format!("seed {seed}, {key} {}: F{now} at {teeth} edges a minute after {said:#?}", ["feed", "plunge"][at]);
                if let Some(typed) = typed.get(&key) {
                    let (top, chip) = typed[at];
                    assert!(now <= top + TINY && now / teeth <= chip + TINY, "typed F{top}, {chip} a tooth: {}", tell());
                    compared.0 += 1;
                } else {
                    let its = row.feed / (row.rpm * edges(&t)) * [1.0, 0.25][at];
                    assert!(now / teeth <= its + TINY, "the tool states {its}: {}", tell());
                    compared.1 += 1;
                }
            }
        }
    }
    let last = project::save_text(&d.w).expect("save");
    for _ in 0..done {
        assert!(d.h.undo(&d.w));
    }
    assert_eq!(project::save_text(&d.w).expect("save"), first, "seed {seed}: undo");
    while d.h.redo(&d.w) {}
    assert_eq!(project::save_text(&d.w).expect("save"), last, "seed {seed}: redo");
    compared
}
