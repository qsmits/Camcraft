//! Random chains of every door, with fixed seeds. After each step: each
//! automatic number is what one row of the tool gives at the speed that holds,
//! each typed one is as it was (or has its line), and an undo gives the state
//! before, exactly.
//! Provenance: our own test; the oracle for the feed is F = row F x S / row S.

use std::collections::BTreeMap;

use camcraft_app::commands::{ActivateSetup, ChangeTool, Command, CreateSetup, EditOperationPage, PageEdit, SetOperationSetup, SetUnits, SetWorkMaterial};
use camcraft_app::cutting_law::{self, At};
use camcraft_app::operation::Family;
use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::posting;
use camcraft_app::tools::ToolKind;
use camcraft_app::{cutting, cutting_hole, cutting_rows, setup, tool_change, units};

use super::*;

const CHAINS: u64 = 2000;
const STEPS: usize = 6;
const NUMBERS: [Number; 9] = [Number::Feed, Number::Plunge, Number::Stepover, Number::Stepdown, Number::Helix, Number::Lead, Number::Peck, Number::Ramp, Number::LeadPct];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() >> 11).unwrap_or(0) % n.max(1)
    }

    fn pick<T: Clone>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())].clone()
    }
}

/// Mills of four and two flutes, a face mill, two drills and two keyseat
/// cutters; with a row for the material, with one for another, and with none;
/// the tool's own material stated or not.
fn tools() -> Vec<(&'static str, Tool)> {
    let alu = Some(WorkMaterial::ALL[0]);
    let keyseat = catalog().into_iter().map(|(_, t)| t).find(|t| t.kind == ToolKind::Keyseat).expect("a keyseat cutter");
    let of = |t: Tool, d: f64, z: Option<u32>, tm, rows: &[CuttingRow]| Tool { diameter: d, flutes: z, tool_material: tm, cutting: rows.to_vec(), ..t };
    let carbide = Some(ToolMaterial::Carbide);
    let em = || shipped("EM-1000-4FL", &[]);
    let dr = || shipped("DR-0600", &[]);
    vec![
        ("M4", of(em(), 10.0, Some(4), None, &[CuttingRow { stepdown: Some(1.0), stepover: Some(4.0), ..row(STEEL, 1500.0, 120.0) }, row(BRASS, 12000.0, 2400.0)])),
        ("M2", of(em(), 6.0, Some(2), carbide, &[row(STEEL, 3000.0, 600.0)])),
        ("M4b", of(em(), 6.0, Some(4), None, &[row(STEEL, 3000.0, 600.0), row(BRASS, 12000.0, 2400.0)])),
        ("Bare", of(em(), 8.0, None, None, &[])),
        ("FaceMill", Tool { center_cutting: false, ..of(em(), 50.0, Some(5), carbide, &[row(alu, 4000.0, 2000.0), row(STEEL, 900.0, 450.0)]) }),
        ("D1", of(dr(), 6.0, Some(2), None, &[row(STEEL, 1500.0, 150.0), row(alu, 6000.0, 1200.0)])),
        ("D2", of(dr(), 8.0, Some(2), carbide, &[])),
        // Shipped, as it is: without a row the suggestion is the source. The
        // drill states its material only here (the catalog leaves it open).
        ("Ship", em()),
        ("ShipDrill", Tool { tool_material: Some(ToolMaterial::Hss), ..shipped("DR-1000", &[]) }),
        ("ShipBare", shipped("DR-0800", &[])),
        ("K1", of(keyseat.clone(), keyseat.diameter, keyseat.flutes, None, &[row(STEEL, 800.0, 100.0)])),
        ("K2", of(keyseat.clone(), keyseat.diameter * 1.2, keyseat.flutes, carbide, &[])),
    ]
}

/// The kinds that a tool of the list can make on plain stock, by the kinds
/// list; and each kind that takes a spinning tool states its cutting feed.
fn kinds(w: &World) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    for (i, info) in KindInfo::ALL.iter().enumerate() {
        for (name, t) in tools() {
            if !info.tool_kinds.contains(&t.kind) {
                continue;
            }
            let mut p = seed_params(i);
            seed_for_tool(w, &mut p, &tool(w, name));
            if CreateOperation::new(w, "Probe", name, SrcRef::Stock, p).is_ok() {
                out.push((i, name));
            }
        }
    }
    out
}

/// Every kind of the list whose tools turn the spindle to cut has a cutting
/// feed that the law reaches, and a typed speed on it is a typed Vc.
#[test]
fn every_spinning_kind_of_the_list_is_in_the_law() {
    let (w, _) = doc(&[], None);
    let mut seen = 0;
    for (i, info) in KindInfo::ALL.iter().enumerate() {
        let Some(t) = catalog().into_iter().map(|(_, t)| t).find(|t| info.tool_kinds.contains(&t.kind) && posting::spins_spindle(t.kind)).filter(|_| info.family() != Family::Turn) else { continue };
        let p = seed_params(i);
        if posting::feed_depends_on_spindle(&p, Some(t.kind)) {
            continue; // a tap: its feed is its pitch times the speed
        }
        let t = Tool { cutting: Vec::new(), flutes: Some(4), rpm: 5000.0, feed: 1000.0, ..t };
        let bigger = Tool { diameter: t.diameter * 2.0, ..t.clone() };
        let of = |p: &OpParams| cutting_hole::hole_feed(p).or_else(|| cutting::feed_of(p));
        let base = Operation { tool: "T".into(), src: SrcRef::Stock, params: p, stamp: None, setup: None, area: Default::default(), coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: Some(2500.0), origins: Default::default() };
        let given = Operation { params: cutting_law::automatic(&base.params, &At::with(&w, &base, t.clone())), ..base.clone() };
        assert_eq!(of(&given.params), Some(500.0), "{}: F1000 of S5000 at the typed S2500", info.label);
        let changed = tool_change::on_tool_change(&w, &given, Some(&t), "U", &bigger);
        assert_eq!(changed.spindle_rpm, Some(1250.0), "{}: the same Vc on twice the diameter", info.label);
        seen += 1;
    }
    assert!(seen > 20, "{seen} kinds");
}

fn names(w: &World) -> Vec<String> {
    setup::operation_order(w).into_iter().map(|(n, _)| n).collect()
}

/// (S, F) of a shipped tool's general values.
fn general_of(name: &str) -> (f64, f64) {
    tools().into_iter().find(|(n, _)| *n == name).map(|(_, t)| (t.rpm, t.feed)).expect("listed")
}

/// What breaks the law in the document as it stands.
fn faults(w: &World) -> Vec<String> {
    let mut out = Vec::new();
    for name in names(w) {
        let o = op(w, &name);
        let at = At::of(w, &o).expect("its tool");
        let auto = cutting_law::automatic(&o.params, &at);
        for n in NUMBERS {
            if o.origins.of(n) == Origin::Given && !cutting_law::same_number(&auto, &o.params, n) {
                out.push(format!("{name}: {n:?} is not the row's: {:?} / {:?}", o.params, auto));
            }
        }
        // The feed again, without the law's own code.
        let feed = cutting_hole::hole_feed(&o.params).or_else(|| cutting::feed_of(&o.params)).expect("a feed");
        let main = if matches!(o.params, OpParams::Drill { .. }) { Number::Plunge } else { Number::Feed };
        let r = cutting_rows::row_in(&at.tool, at.material).expect("a row");
        // The source: the tool's row for the material; the suggestion for a
        // shipped tool that has none and states its material; the general row.
        let as_shipped = ["Ship", "ShipDrill"].contains(&o.tool.as_str()) && at.tool == tools().into_iter().find(|(n, _)| *n == o.tool).map(|(_, t)| Tool { rpm: at.tool.rpm, feed: at.tool.feed, cutting: at.tool.cutting.clone(), ..t }).expect("listed");
        let untouched = as_shipped && cutting_rows::row_in(&at.tool, None).map(|r| (r.rpm, r.feed)) == Some(general_of(&o.tool));
        let suggested = (untouched && r.material.is_none() && at.material.is_some()).then(|| cutting::suggest(w, &name).ok()).flatten();
        let (row_s, row_f) = match &suggested {
            Some(s) => (s.rpm, s.feed),
            // A hole is rated by the lower of the row and the running feed (#2724).
            None => (r.rpm, if main == Number::Plunge && at.material == at.document { r.feed.min(at.tool.feed) } else { r.feed }),
        };
        let typed_s = cutting_law::typed_rpm(&o);
        let posted = posting::posted_rpm_in(w, &o, &at.tool);
        if (posted - typed_s.unwrap_or(row_s)).abs() > 1e-6 {
            out.push(format!("{name}: S{posted}, the source of F has S{row_s} (typed {typed_s:?})"));
        }
        let want = typed_s.map_or(row_f, |s| (row_f * s / row_s).round().max(1.0));
        if o.origins.of(main) == Origin::Given && (feed - want).abs() > 1e-6 && !matches!(o.params, OpParams::Thread { .. }) {
            out.push(format!("{name}: F{feed}, one source gives F{want} ({r:?} / {suggested:?})"));
        }
    }
    out
}

/// The typed numbers and speeds of the document.
fn typed_numbers(w: &World) -> BTreeMap<String, (Operation, Vec<Number>)> {
    names(w)
        .into_iter()
        .map(|n| {
            let o = op(w, &n);
            let typed = NUMBERS.into_iter().filter(|x| o.origins.of(*x) == Origin::Typed).collect();
            (n, (o, typed))
        })
        .collect()
}

/// One step: what it is, and the operation whose typed numbers it may change
/// (its own edit, or one with a line).
type Done = Option<(String, Option<String>)>;

fn run(w: &World, h: &mut History, said: String, may: Option<String>, c: Result<impl Command + 'static, camcraft_app::commands::CommandError>) -> Done {
    let c = c.ok()?;
    h.execute(w, c);
    Some((said, may))
}

fn at_tool(w: &World, o: &Operation) -> Option<Tool> {
    model::find_by_name(w, &o.tool).and_then(|e| model::tool_of(w, &e))
}

/// (feed, plunge feed) as the file has them.
fn feed_pair(p: &OpParams) -> (f64, f64) {
    let v = project::params_to_json(p);
    let f = v.as_object().and_then(|k| k.values().next()).cloned().unwrap_or_default();
    (f["feed"].as_f64().unwrap_or(0.0), f["plunge_feed"].as_f64().unwrap_or(0.0))
}

fn edit_number(p: &mut OpParams, rng: &mut Rng) {
    let k = [0.5, 0.75, 1.25][rng.below(3)];
    match (rng.below(3), p) {
        (0, OpParams::Drill { plunge_feed, .. }) => *plunge_feed = (*plunge_feed * k).round().max(1.0),
        (0, p) => {
            if let Some(f) = cutting::feed_mut(p) {
                *f = (*f * k).round().max(1.0);
            }
        }
        (1, OpParams::Face { plunge_feed, .. } | OpParams::Pocket { plunge_feed, .. } | OpParams::Drill { plunge_feed, .. }) => *plunge_feed = (*plunge_feed * k).round().max(1.0),
        (_, p) => {
            if let Some(d) = cutting_rows::steps_mut(p).0 {
                *d *= k;
            }
        }
    }
}

fn step(w: &World, h: &mut History, rng: &mut Rng, copies: &mut Vec<Operation>, serial: usize) -> Done {
    let materials = [STEEL, BRASS, Some(WorkMaterial::ALL[0]), None];
    let all: Vec<&str> = tools().into_iter().map(|(n, _)| n).collect();
    let name = rng.pick(&names(w));
    let o = op(w, &name);
    let speed = [None, Some(700.0), Some(1500.0), Some(2600.0)][rng.below(4)];
    match rng.below(16) {
        0 => {
            let m = rng.pick(&materials);
            run(w, h, format!("stock {m:?}"), None, SetStockMaterial::new(w, m))
        }
        1 => {
            let m = rng.pick(&materials);
            run(w, h, format!("document {m:?}"), None, SetWorkMaterial::new(w, m))
        }
        2 | 3 => {
            let t = rng.pick(&all);
            let c = EditOperationLinks::new(w, &name, Some(t), None).ok()?;
            // Typed numbers move with a line only.
            let may = c.kept().is_some().then(|| name.clone());
            let said = format!("link {name} to {t}: {:?}", c.kept());
            h.execute(w, c);
            Some((said, may))
        }
        4 => run(w, h, format!("speed {name} {speed:?}"), Some(name.clone()), EditOperationParams::with_spindle_rpm(w, &name, speed)),
        5 => {
            let mut p = o.params;
            edit_number(&mut p, rng);
            run(w, h, format!("type on {name}"), Some(name.clone()), EditOperationParams::new(w, &name, p))
        }
        6 => {
            // The page: another tool, then a number typed, then Apply.
            let t = rng.pick(&all);
            let old = At::of(w, &o)?.tool;
            let c = tool_change::on_tool_change(w, &o, Some(&old), t, &tool(w, t));
            let mut p = c.params.clone();
            edit_number(&mut p, rng);
            let origins = c.origins.edited(&c.params, &p);
            let edit = PageEdit { tool: Some(t.to_owned()), params: Some(p), spindle_rpm: Some(c.spindle_rpm), origins: Some(origins), ..PageEdit::default() };
            run(w, h, format!("page {name} to {t}"), Some(name.clone()), EditOperationPage::new(w, &name, &edit))
        }
        7 => {
            copies.push(o);
            Some((format!("copy {name}"), None))
        }
        8 => {
            let copy = rng.pick(copies);
            let target = setup::names(w).get(rng.below(2)).cloned();
            run(w, h, format!("paste {} into {target:?}", copy.tool), None, PasteOperation::new(w, &format!("P{serial}"), Operation { setup: target, ..copy }, Vec::new()))
        }
        9 => {
            let target = setup::names(w).get(rng.below(2)).cloned();
            run(w, h, format!("move {name} to {target:?}"), None, SetOperationSetup::new(w, &name, target.as_deref()))
        }
        10 => run(w, h, format!("save in the tool by {name}"), Some(name.clone()), ApplyCuttingData::in_tool(w, &name)),
        11 => run(w, h, format!("apply the suggestion on {name}"), Some(name.clone()), ApplyCuttingData::new(w, &name)),
        12 => {
            // The tool itself: a row, its own numbers, its size or its flutes.
            let t = rng.pick(&all);
            let mut next = tool(w, t);
            match rng.below(4) {
                0 => {
                    if let Some(r) = next.cutting.first_mut() {
                        (r.rpm, r.feed) = (r.rpm + 100.0, r.feed + 30.0);
                    }
                }
                1 => (next.rpm, next.feed) = (next.rpm - 100.0, next.feed - 10.0),
                2 => next.diameter *= 0.9,
                _ => next.cutting.clear(),
            }
            run(w, h, format!("edit {t}"), None, ChangeTool::new(w, t, next))
        }
        13 => {
            // A new operation with named numbers: a start value of the kind, the
            // tool's own number, or another one.
            let new = format!("N{serial}");
            let t = at_tool(w, &o)?;
            let mut p = seed_params(o.params.kind().ordinal());
            let start = feed_pair(&p);
            seed_for_tool(w, &mut p, &t);
            let own = feed_pair(&p);
            let (f, pl) = [start, own, (333.0, 77.0)][rng.below(3)];
            let patch = [serde_json::json!({ "feed": f }), serde_json::json!({ "plunge_feed": pl }), serde_json::json!({ "feed": f, "plunge_feed": pl })][rng.below(3)].clone();
            let c = CreateOperation::with_params_patch(w, &new, &o.tool, SrcRef::Stock, p, Some(&patch)).ok()?;
            h.execute(w, c);
            let made = op(w, &new);
            let now = feed_pair(&made.params);
            for (key, n, stated, is) in [("feed", Number::Feed, f, now.0), ("plunge_feed", Number::Plunge, pl, now.1)] {
                if patch.get(key).is_some() {
                    assert_eq!((is, made.origins.of(n)), (stated, Origin::Typed), "{key} was named at the creation of {new}: {:?}", made.params);
                }
            }
            Some((format!("create {new} with {patch}"), None))
        }
        14 => {
            // Drilled points with a named feed.
            let t = rng.pick(&["D1", "D2", "ShipDrill", "ShipBare"]);
            let patch = serde_json::json!({ "plunge_feed": 300.0 });
            let spec = camcraft_app::hole_pattern_op::HolePatternSpec {
                kind: camcraft_app::hole_pattern_op::HoleKind::Drill,
                tool: t.to_owned(),
                name: format!("H{serial}"),
                points: vec![camcraft_app::geo2d::Point2::new(5.0, 5.0)],
                diameter: tool(w, t).diameter,
                depth: 5.0,
                top: 20.0,
                through: false,
                patch: patch.as_object().expect("an object").clone(),
                spot: None,
            };
            camcraft_app::hole_pattern_op::add(w, h, spec, &camcraft_app::hole_pattern_op::apply_fields).ok()?;
            let made = op(w, &format!("H{serial}"));
            assert_eq!((feed_pair(&made.params).1, made.origins.of(Number::Plunge)), (300.0, Origin::Typed), "the named feed of the pattern");
            Some((format!("pattern on {t}"), None))
        }
        _ => run(w, h, format!("patch {name}"), Some(name.clone()), EditOperationParams::with_params_patch(w, &name, &serde_json::json!({ "spindle_rpm": speed }))),
    }
}

#[test]
fn no_chain_of_doors_breaks_the_law() {
    let (mut steps, mut doors) = (0usize, BTreeMap::<String, usize>::new());
    let mut wrong: Vec<String> = Vec::new();
    // The kinds and tools do not change with the chain.
    let list = {
        let all = tools();
        let (w, _) = doc(&all, None);
        kinds(&w)
    };
    let of_kinds: std::collections::BTreeSet<&str> = list.iter().map(|(i, _)| KindInfo::ALL[*i].label).collect();
    assert!(["Face", "2D Pocket", "Drill", "Slot Undercut"].iter().all(|k| of_kinds.contains(k)), "{of_kinds:?}");
    for seed in 1..=CHAINS {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let all = tools();
        let (w, mut h) = doc(&all, None);
        for source in [None, Some("Setup1")] {
            h.execute(&w, CreateSetup::new(&w, None, source).expect("setup"));
        }
        for s in ["Setup2", "Setup1"] {
            if setup::active(&w).as_deref() != Some(s) {
                h.execute(&w, ActivateSetup::new(&w, Some(s)).expect("activate"));
            }
            h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
            if let Ok(c) = SetStockMaterial::new(&w, [STEEL, BRASS, None][rng.below(3)]) {
                h.execute(&w, c);
            }
        }
        if seed % 2 == 0 {
            h.execute(&w, SetUnits::new(&w, units::Unit::Inches).expect("inches"));
        }
        for i in 0..2 {
            let (kind, t) = rng.pick(&list);
            add(&w, &mut h, KindInfo::ALL[kind].label, &format!("A{i}"), t);
        }
        let mut copies = vec![op(&w, "A0")];
        let mut told = Vec::new();
        for n in 0..STEPS {
            let before = project::save_text(&w).expect("save");
            let (typed, depth) = (typed_numbers(&w), h.done_len());
            let Some((said, may)) = step(&w, &mut h, &mut rng, &mut copies, n) else { continue };
            steps += 1;
            *doors.entry(said.split(' ').next().unwrap_or_default().to_owned()).or_default() += 1;
            told.push(said);
            let mut bad = faults(&w);
            for (name, (was, numbers)) in &typed {
                // A suggestion shows a speed and a cut feed: a typed plunge feed
                // stays typed, and is never raised.
                if ["save", "apply"].iter().any(|k| told.last().is_some_and(|s| s.starts_with(k))) && numbers.contains(&Number::Plunge) && !matches!(was.params, OpParams::Drill { .. }) {
                    let now = op(&w, name);
                    if now.origins.of(Number::Plunge) != Origin::Typed || feed_pair(&now.params).1 > feed_pair(&was.params).1 {
                        bad.push(format!("{name}: the suggestion took the typed plunge feed"));
                    }
                }
                if may.as_ref() == Some(name) {
                    continue;
                }
                let now = op(&w, name);
                bad.extend(numbers.iter().filter(|n| !cutting_law::same_number(&was.params, &now.params, **n)).map(|n| format!("{name}: the typed {n:?} moved without a line")));
                if cutting_law::typed_rpm(was) != cutting_law::typed_rpm(&now) {
                    bad.push(format!("{name}: the speed moved without a line"));
                }
            }
            if h.done_len() > depth {
                let after = project::save_text(&w).expect("save");
                h.undo(&w);
                if project::save_text(&w).expect("save") != before {
                    bad.push("the undo is not the state before".to_owned());
                }
                h.redo(&w);
                if project::save_text(&w).expect("save") != after {
                    bad.push("the redo is not the state after".to_owned());
                }
            }
            if !bad.is_empty() {
                wrong.push(format!("chain {seed}, {told:?}:\n  {}", bad.join("\n  ")));
                break;
            }
        }
    }
    eprintln!("{CHAINS} chains, {steps} steps over {of_kinds:?}: {doors:?}");
    assert!(wrong.is_empty(), "{} chains break the law; the first ones:\n{}", wrong.len(), wrong.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
    assert!(steps > 6000 && doors.values().all(|n| *n > 50) && doors.len() >= 11, "every door was used: {steps}, {doors:?}");
}

/// A command that changes a tool, a material, a setup or a speed and knows
/// nothing of the law: the history settles its operations all the same.
#[test]
fn a_command_that_forgets_the_law_is_settled_by_the_history() {
    struct Raw(fn(&World), String);
    impl Command for Raw {
        fn apply(&self, w: &World) {
            (self.0)(w);
        }
        fn invert(&self, w: &World) {
            let back = new_world();
            project::open(&back, &self.1).expect("open");
            for (n, e) in model::named_entities(w) {
                let Some(was) = model::find_by_name(&back, &n) else { continue };
                if let Some(o) = model::operation_of(&back, &was) {
                    e.entity_view(w).set(Operation { stamp: model::operation_of(w, &e).and_then(|o| o.stamp), ..o });
                }
                if let Some(tool) = model::tool_of(&back, &was) {
                    e.entity_view(w).set(camcraft_app::schema::ToolDef { tool, number: model::tool_number_of(&back, &was) });
                }
                if n == "Stock" {
                    camcraft_app::stock_material::land(w, "Stock", camcraft_app::stock_material::of_entity(&back, &was));
                }
            }
        }
    }
    fn change(w: &World, f: fn(&mut Operation)) {
        let e = model::find_by_name(w, "A").expect("op");
        let mut o = model::operation_of(w, &e).expect("op");
        f(&mut o);
        e.entity_view(w).set(o);
    }
    type Change = fn(&World);
    let raws: [(&str, Change); 4] = [
        ("tool", |w| change(w, |o| o.tool = "M2".into())),
        ("speed", |w| change(w, |o| o.spindle_rpm = Some(700.0))),
        ("material", |w| camcraft_app::stock_material::land(w, "Stock", BRASS)),
        ("the tool's row", |w| {
            let e = model::find_by_name(w, "M4").expect("tool");
            let mut t = model::tool_of(w, &e).expect("tool");
            t.cutting[0].feed = 333.0;
            e.entity_view(w).set(camcraft_app::schema::ToolDef { tool: t, number: model::tool_number_of(w, &e) });
        }),
    ];
    for (what, raw) in raws {
        let (w, mut h) = doc(&tools(), STEEL);
        add(&w, &mut h, "2D Pocket", "A", "M4");
        let (text, was) = (project::save_text(&w).expect("save"), cut(&w, "A"));
        h.execute(&w, Raw(raw, text.clone()));
        assert_eq!(faults(&w), Vec::<String>::new(), "{what}");
        assert_ne!(cut(&w, "A"), was, "{what}: else this proves nothing");
        h.undo(&w);
        assert_eq!(cut(&w, "A"), was, "{what}: undone");
    }
}
