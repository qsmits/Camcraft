//! One run of `any_order`: the document, and the shadow of what CamCraft placed in it.
//! Provenance: our own tests.

use std::collections::BTreeMap;

use super::super::*;
use super::shadow::{Dice, Picture, Stands, across, bars_in, is_box, lowest, picture, stock};
use camcraft_app::commands::Command;
use camcraft_app::seat_check::facts::{On, vise_facts};
use camcraft_app::vise::ViseStyle;

/// What CamCraft placed: the vise (not of one that the user placed), the bars in it by
/// name, and the stock, at that time.
pub(super) type Mine = (Option<Stands>, Picture, [f64; 6]);

pub(super) struct Run {
    pub(super) w: World,
    pub(super) h: History,
    pub(super) d: Dice,
    pub(super) mine: BTreeMap<String, Mine>,
    /// The shadow of each step that can be undone, and of each that can be redone.
    pub(super) past: Vec<BTreeMap<String, Mine>>,
    pub(super) future: Vec<BTreeMap<String, Mine>>,
    pub(super) seen: BTreeMap<&'static str, usize>,
}

impl Run {
    pub(super) fn count(&mut self, what: &'static str) {
        *self.seen.entry(what).or_default() += 1;
    }

    pub(super) fn now(&self, setup: &str, vise: &str) -> Option<Mine> {
        let p = picture(&self.w, setup);
        let v = p.get(vise)?.clone();
        let bars = bars_in(&p, &v).into_iter().filter_map(|n| p.get(&n).cloned().map(|s| (n, s))).collect();
        Some((Some(v), bars, stock(&self.w, setup)?.0))
    }

    pub(super) fn is_mine(&self, setup: &str, vise: &str) -> bool {
        self.mine.get(vise).is_some_and(|m| self.now(setup, vise).as_ref() == Some(m))
    }

    /// What a step may move or take out: the vises that turn or rise with the part, and of
    /// the bars only those that CamCraft put into one of them and nobody touched.
    pub(super) fn bars_of_mine(&self, before: &Picture) -> Vec<String> {
        let own = self.mine.values().flat_map(|m| m.1.iter());
        own.filter(|(n, s)| before.get(*n) == Some(s)).map(|(n, _)| n.clone()).collect()
    }

    /// The user touched `name`: it is the user's, and the vise that had it too.
    pub(super) fn touched(&mut self, name: &str) {
        self.mine.retain(|v, m| v != name && !m.1.contains_key(name));
    }

    pub(super) fn execute(&mut self, cmd: impl Command + 'static) {
        self.past.push(self.mine.clone());
        self.future.clear();
        self.h.execute(&self.w, cmd);
    }

    pub(super) fn put_down(&mut self, setup: &str, vises: &[String]) {
        for v in vises {
            if let Some(m) = self.now(setup, v) {
                self.mine.insert(v.clone(), m);
            }
        }
    }

    /// CamCraft moved the bars in `vises`, which the user placed.
    pub(super) fn put_down_bars(&mut self, setup: &str, vises: &[String]) {
        for v in vises {
            self.mine.remove(v);
            if let Some(m) = self.now(setup, v).filter(|m| !m.1.is_empty()) {
                self.mine.insert(v.clone(), (None, m.1, m.2));
            }
        }
    }

    /// The page and the check say the same of every vise.
    pub(super) fn agrees(&mut self, setup: &'static str, k: u64, step: &str) {
        let what = || format!("job {k}, {setup}, after {step}");
        let found = seat_check::findings(&self.w);
        let p = picture(&self.w, setup);
        // What ends below the machine table, by the boxes.
        let table = fixture::table_box(&self.w, Some(setup)).map(|t| t.max.z);
        let low: Vec<String> = p.iter().filter(|(_, s)| table.is_some_and(|t| t - lowest(s) > 1e-3)).map(|(n, _)| n.clone()).collect();
        let mut said: Vec<String> = fixture::below_the_table(&self.w, Some(setup)).into_iter().map(|(n, _)| n).collect();
        said.sort();
        assert_eq!(said, low, "{}: the table at {table:?}", what());
        for f in vise_facts(&self.w, Some(setup)) {
            let v = &p[&f.vise];
            let against = found.iter().any(|s| s.setup == setup && (s.fixture == f.vise || bars_in(&p, v).contains(&s.fixture)));
            assert!(!(against && f.sound().is_some()), "{}: {f:?}", what());
            let boxed = held_stock::taken(&self.w, Some(setup)).is_none() && is_box(&self.w, setup);
            assert!(f.sound().is_none() || (boxed && self.is_mine(setup, &f.vise)), "{}: a word on what nobody knows: {f:?}", what());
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
