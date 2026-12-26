//! Another tool on an operation (the owner's decision of 23 Dec): a typed
//! surface speed and the feed per tooth stay, the speed and the feeds are
//! calculated for the new diameter and flutes. A table: old tool, new tool,
//! what is typed, and the S, F and words that must come out.
//!
//! Gate map: covers app::tool_change, app::commands (EditOperationLinks),
//! app::operation::face_step (the Face's stepover).
//! Provenance: our own tests; the numbers are Vc = pi D n and F = fz z n.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationLinks, History, LoadMachine, SetStock, SetStockMaterial};
use camcraft_app::machine::Machine;
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{cutting, model};
use flecs_ecs::prelude::World;

/// A carbide end mill: diameter, flutes, its own S and F.
fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool");
    Tool { diameter: d, flutes: Some(z), rpm, feed, flute_len: 20.0, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..base }
}

fn drill(d: f64, rpm: f64, feed: f64) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog tool");
    Tool { diameter: d, rpm, feed, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..base }
}

/// An operation `kind` with `old`, made as the app makes it, changed by
/// `typed`, then moved to `new` by the command. The operation after it, and
/// the command's words.
fn change(kind: &str, old: &Tool, new: &Tool, material: Option<WorkMaterial>, max_rpm: Option<f64>, typed: impl Fn(&mut Operation)) -> (Operation, Option<String>, World, History) {
    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, AddTool::new(&w, "OLD", old.clone()).expect("old"));
    h.execute(&w, AddTool::new(&w, "NEW", new.clone()).expect("new"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    if material.is_some() {
        h.execute(&w, SetStockMaterial::new(&w, material).expect("material"));
    }
    if let Some(max) = max_rpm {
        let m = Machine { model: "M".into(), kind: Some("mill".into()), spindle_max: Some(max), ..Default::default() };
        h.execute(&w, LoadMachine::new(&w, "m.mch".into(), Some(m)).expect("machine"));
    }
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
    seed_for_tool(&w, &mut p, old);
    h.execute(&w, CreateOperation::new(&w, "Op", "OLD", SrcRef::Stock, p).expect("op"));
    let entity = model::find_by_name(&w, "Op").expect("op");
    let mut op = model::operation_of(&w, &entity).expect("op");
    typed(&mut op);
    h.execute(&w, camcraft_app::commands::EditOperationParams::with_params_and_spindle_rpm(&w, "Op", op.params, op.spindle_rpm, false).expect("typed"));
    let cmd = EditOperationLinks::new(&w, "Op", Some("NEW"), None).expect("the tool change");
    let kept = cmd.kept().map(str::to_owned);
    h.execute(&w, cmd);
    (model::operation_of(&w, &entity).expect("op"), kept, w, h)
}

/// (S that posts, main feed, plunge feed).
fn numbers(w: &World, op: &Operation, new: &Tool) -> (f64, f64, f64) {
    let s = camcraft_app::posting::posted_rpm_in(w, op, new);
    match &op.params {
        OpParams::Drill { feed, plunge_feed, .. } | OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Face { feed, plunge_feed, .. } => (s, *feed, *plunge_feed),
        p => (s, cutting::feed_of(p).unwrap_or(f64::NAN), f64::NAN),
    }
}

fn set_feeds(op: &mut Operation, f: f64, plunge: Option<f64>) {
    if let OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Drill { feed, plunge_feed, .. } = &mut op.params {
        (*feed, *plunge_feed) = (f, plunge.unwrap_or(*plunge_feed));
    }
}

/// One row: the name, the kind, both tools, the typed S and (F, plunge), the
/// machine's maximum, and the S, F, plunge and words that come out.
struct Row {
    what: &'static str,
    kind: &'static str,
    old: Tool,
    new: Tool,
    speed: Option<f64>,
    feed: Option<(f64, Option<f64>)>,
    max: Option<f64>,
    out: (f64, f64, f64),
    says: Option<&'static str>,
}

#[test]
fn the_table_of_a_tool_change() {
    let d6 = mill(6.0, 2, 8000.0, 800.0);
    let row = |what, new: &Tool, speed, feed, max, out, says| Row { what, kind: "2D Pocket", old: mill(10.0, 4, 5000.0, 1000.0), new: new.clone(), speed, feed, max, out, says };
    let rows = [
        // Nothing typed: the new tool's own numbers, and nothing to say.
        row("nothing typed", &d6, None, None, None, (8000.0, 800.0, 200.0), None),
        // S3820 on 10 mm is Vc 120; F764 is 0.05 per tooth.
        row("speed and feed typed", &d6, Some(3820.0), Some((764.0, Some(191.0))), None, (6367.0, 637.0, 159.0), Some("Vc 120 kept: 6367 rpm · 0.050 mm/tooth kept: F637")),
        // Nobody typed the feed: the new tool's 800 / (8000 x 2) at the speed that stays.
        row("speed typed", &d6, Some(3820.0), None, None, (6367.0, 637.0, 159.0), Some("Vc 120 kept: 6367 rpm · 0.050 mm/tooth of NEW: F637")),
        // Twice the diameter and more per tooth: the small tool does not get it.
        Row { old: mill(10.0, 4, 5800.0, 3000.0), ..row("speed typed, a small tool", &mill(6.0, 4, 9500.0, 1800.0), Some(4000.0), None, None, (6667.0, 1263.0, 316.0), Some("Vc 126 kept: 6667 rpm · 0.047 mm/tooth of NEW: F1263")) },
        Row { old: mill(10.0, 4, 5800.0, 3000.0), ..row("speed typed, the plunge feed too", &mill(6.0, 4, 9500.0, 1800.0), Some(4000.0), Some((3000.0, Some(400.0))), None, (6667.0, 1263.0, 400.0), Some("Vc 126 kept: 6667 rpm · 0.047 mm/tooth of NEW: F1263")) },
        // The tool's own S8000; the typed F600 at S5000 is 0.03; the plunge is the new tool's.
        row("feed typed", &d6, None, Some((600.0, None)), None, (8000.0, 480.0, 200.0), Some("0.030 mm/tooth kept: F480")),
        // The machine: the feed per tooth holds at the speed that is left.
        row("over the spindle", &d6, Some(3820.0), Some((764.0, Some(191.0))), Some(5000.0), (5000.0, 500.0, 125.0), Some("Vc 120 needs 6367 rpm: held to the machine's 5000 · 0.050 mm/tooth kept: F500")),
        // The same diameter: the speed stays without a word, the flutes count.
        row("more flutes", &mill(10.0, 6, 5000.0, 1500.0), Some(3820.0), Some((764.0, Some(191.0))), None, (3820.0, 1146.0, 287.0), Some("0.050 mm/tooth kept: F1146")),
        row("the same size", &mill(10.0, 4, 4000.0, 900.0), Some(3820.0), Some((764.0, Some(191.0))), None, (3820.0, 764.0, 191.0), None),
        // A tool that states no flutes: per revolution.
        row("no flutes stated", &Tool { flutes: None, ..d6.clone() }, None, Some((600.0, None)), None, (8000.0, 800.0, 200.0), Some("F800 of NEW taken, not raised to F960 (0.120 mm/rev)")),
        // Drills: per revolution, and the feed that posts is the plunge feed.
        Row { what: "drill", kind: "Drill", old: drill(6.0, 3000.0, 450.0), new: drill(10.0, 2000.0, 400.0), speed: Some(2650.0), feed: Some((318.0, Some(318.0))), max: None, out: (1590.0, 191.0, 191.0), says: Some("Vc 50 kept: 1590 rpm · 0.120 mm/rev kept: F191") },
        Row { what: "drill, nothing typed", kind: "Drill", old: drill(6.0, 3000.0, 450.0), new: drill(10.0, 2000.0, 400.0), speed: None, feed: None, max: None, out: (2000.0, 400.0, 400.0), says: None },
    ];
    for r in rows {
        let (op, kept, w, mut h) = change(r.kind, &r.old, &r.new, None, r.max, |op| {
            op.spindle_rpm = r.speed;
            if let Some((f, plunge)) = r.feed {
                set_feeds(op, f, plunge);
            }
        });
        let got = numbers(&w, &op, &r.new);
        eprintln!("{}: {got:?} {kept:?}", r.what);
        assert_eq!(got, r.out, "{}", r.what);
        assert_eq!(kept.as_deref(), r.says, "{}", r.what);
        assert_eq!(op.spindle_rpm.is_some(), r.speed.is_some(), "{}: a speed is stated only when one was typed", r.what);
        h.undo(&w);
        let back = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("op");
        assert_eq!((back.tool.as_str(), back.spindle_rpm), ("OLD", r.speed), "{}: one undo step", r.what);
    }
}

/// The chip law of #8151: a typed 0.11 mm per tooth of a 16 mm cutter is too much for
/// one of 3 mm in steel, which takes its own; then nothing is over the table.
#[test]
fn a_feed_per_tooth_that_the_new_tool_cannot_take_gives_way_to_its_own() {
    let steel = Some(WorkMaterial::MildSteel);
    let row = CuttingRow::plain(steel, 12000.0, 240.0);
    let small = Tool { cutting: vec![row], ..mill(3.0, 2, 12000.0, 600.0) };
    let (op, kept, w, _) = change("2D Pocket", &mill(16.0, 4, 2400.0, 800.0), &small, steel, None, |op| {
        op.spindle_rpm = Some(2000.0);
        set_feeds(op, 880.0, Some(220.0));
    });
    // Vc 101 on 3 mm is S10667; the tool's own 0.010 mm per tooth is F213.
    let got = numbers(&w, &op, &small);
    assert_eq!((got.0, got.1), (10667.0, 213.0), "{kept:?}");
    assert_eq!(kept.as_deref(), Some("Vc 101 kept: 10667 rpm · 0.110 mm/tooth is too much for NEW: 0.010 mm/tooth taken, F213"));
    assert!(got.2 <= got.1, "the plunge feed gives way too: {}", got.2);
    assert_eq!(camcraft_app::chip_pair::problem(&w, "Op", &op, &small, got.0), None);
}

/// A typed stepover of a Face is a share of the cutter and keeps it. One that
/// nobody typed is the start value of the kind, the same with each cutter.
#[test]
fn the_stepover_of_a_face_keeps_its_share_of_the_diameter() {
    for (typed, want) in [(None, 3.0), (Some(4.0), 20.0)] {
        let (op, ..) = change("Face", &mill(10.0, 4, 5000.0, 1000.0), &mill(50.0, 5, 1200.0, 900.0), None, None, |op| {
            if let (OpParams::Face { stepover, .. }, Some(v)) = (&mut op.params, typed) {
                *stepover = v;
            }
        });
        let OpParams::Face { stepover, .. } = op.params else { panic!("a Face") };
        assert_eq!(stepover, want, "{typed:?}");
    }
}

/// Each stated feed is judged by itself: the typed plunge feed is over the
/// table of the small tool, the typed feed is not, so only the plunge gives way.
#[test]
fn a_typed_feed_does_not_give_way_for_the_plunge_feed() {
    let steel = Some(WorkMaterial::MildSteel);
    let small = Tool { cutting: vec![CuttingRow::plain(steel, 12000.0, 240.0)], ..mill(3.0, 2, 12000.0, 600.0) };
    let (op, kept, w, _) = change("2D Pocket", &mill(16.0, 4, 2400.0, 800.0), &small, steel, None, |op| set_feeds(op, 96.0, Some(960.0)));
    // 96 / (2400 x 4) is 0.010; at S12000 with two flutes F240. The plunge would be F2400.
    let (_, feed, plunge) = numbers(&w, &op, &small);
    assert_eq!(feed, 240.0, "{kept:?}");
    assert!(plunge < 2400.0, "the plunge gives way: {plunge}");
    assert_eq!(kept, Some(format!("0.010 mm/tooth kept: F240 · plunge feed too much for NEW: F{plunge:.0} taken")));
}

/// The other cutting feeds that the operation states go with the feed; an
/// "Auto" entry feed stays Auto. An inch document reads SFM and inches.
#[test]
fn the_finish_and_the_ramp_feed_go_the_same_way_and_inches_read_as_inches() {
    let (old, new) = (mill(10.0, 4, 5000.0, 1000.0), mill(5.0, 2, 8000.0, 800.0));
    let (op, ..) = change("2D Contour", &old, &new, None, None, |op| {
        op.spindle_rpm = Some(4000.0);
        if let OpParams::Contour { feed, finish_feed, .. } = &mut op.params {
            (*feed, *finish_feed) = (800.0, Some(400.0));
        }
        let links = op.params.links_mut().expect("links");
        (links.approach.ramp_feed, links.approach.plunge_feed) = (200.0, 0.0);
    });
    // Twice the speed on half the flutes: each feed keeps its mm/min.
    let OpParams::Contour { feed, finish_feed, .. } = &op.params else { panic!("a contour") };
    assert_eq!((op.spindle_rpm, *feed, *finish_feed), (Some(8000.0), 800.0, Some(400.0)));
    let mut p = op.params.clone();
    let links = p.links_mut().expect("links");
    assert_eq!((links.approach.ramp_feed, links.approach.plunge_feed), (200.0, 0.0));

    let (op, _, w, _) = change("2D Pocket", &old, &old, None, None, |op| {
        op.spindle_rpm = Some(3820.0);
        set_feeds(op, 764.0, Some(191.0));
    });
    camcraft_app::units::set(&w, camcraft_app::units::Unit::Inches);
    let changed = camcraft_app::tool_change::on_tool_change(&w, &op, Some(&old), "NEW", &mill(6.0, 2, 8000.0, 800.0));
    let words = changed.kept.expect("words");
    assert!(words.starts_with("394 SFM kept: 6367 rpm") && words.contains("0.00197 in/tooth kept: F25.08"), "{words}");
}

/// What stays and what follows, for the four ways that a speed and a feed can
/// be typed, with another tool and with another material. The table of the
/// decision records #8143 and #8151.
#[test]
fn what_was_typed_stays_and_the_rest_follows() {
    let steel = Some(WorkMaterial::MildSteel);
    let large = Tool { cutting: vec![CuttingRow::plain(steel, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) };
    let small = mill(6.0, 4, 9500.0, 1800.0);
    // The typed S and F; then (S, F) with the small tool, and in steel.
    let rows = [
        (None, None, (9500.0, 1800.0), (1500.0, 120.0)),
        (Some(4000.0), None, (6667.0, 1263.0), (4000.0, 320.0)),
        (None, Some(2900.0), (9500.0, 2900.0), (1500.0, 750.0)),
        (Some(4000.0), Some(2900.0), (6667.0, 2900.0), (4000.0, 2900.0)),
    ];
    for (speed, feed, with_tool, in_steel) in rows {
        let typed = |op: &mut Operation| {
            op.spindle_rpm = speed;
            if let Some(f) = feed {
                set_feeds(op, f, None);
            }
        };
        let (op, _, w, _) = change("2D Pocket", &large, &small, None, None, typed);
        let (s, f, _) = numbers(&w, &op, &small);
        assert_eq!((s, f), with_tool, "S {speed:?} F {feed:?}, the small tool");
        // The first tool, and then the material.
        let (_, _, w, mut h) = change("2D Pocket", &large, &small, None, None, typed);
        h.undo(&w);
        h.execute(&w, SetStockMaterial::new(&w, steel).expect("steel"));
        let op = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("op");
        let (s, f, _) = numbers(&w, &op, &large);
        assert_eq!((s, f), in_steel, "S {speed:?} F {feed:?}, steel");
    }
}

/// The limit on the owner's rule: a typed feed goes down with a larger, slower
/// tool, and is never raised above itself or the new tool's own. Several tools
/// after each other: each step counts from the number that was typed, so the
/// first tool gives it again.
#[test]
fn a_typed_feed_is_never_raised_over_itself_or_the_tools_own() {
    let tools = [(10.0, 5800.0, 3000.0), (16.0, 3000.0, 1500.0), (6.0, 9500.0, 1800.0), (3.0, 12000.0, 900.0)];
    let tool = |d: f64| tools.iter().find(|t| t.0 == d).map(|(d, s, f)| mill(*d, 4, *s, *f)).expect("a tool of the table");
    let run = |speed: Option<f64>, typed: f64, plunge: f64, way: &[f64], inches: bool| {
        let (w, mut h) = (new_world(), History::default());
        for (d, ..) in tools {
            h.execute(&w, AddTool::new(&w, &format!("D{d}"), tool(d)).expect("tool"));
        }
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        if inches {
            camcraft_app::units::set(&w, camcraft_app::units::Unit::Inches);
        }
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind"));
        seed_for_tool(&w, &mut p, &tool(way[0]));
        h.execute(&w, CreateOperation::new(&w, "Op", &format!("D{}", way[0]), SrcRef::Stock, p).expect("op"));
        let op = || model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("op");
        let mut first = op();
        set_feeds(&mut first, typed, Some(plunge));
        h.execute(&w, camcraft_app::commands::EditOperationParams::with_params_and_spindle_rpm(&w, "Op", first.params, speed, false).expect("typed"));
        let mut kept = None;
        for d in &way[1..] {
            let cmd = EditOperationLinks::new(&w, "Op", Some(&format!("D{d}")), None).expect("the tool change");
            kept = cmd.kept().map(str::to_owned);
            h.execute(&w, cmd);
        }
        (numbers(&w, &op(), &tool(way[way.len() - 1])), kept.unwrap_or_default())
    };
    // The smaller, faster tool: both typed feeds stay.
    let (got, words) = run(None, 2900.0, 700.0, &[10.0, 6.0], false);
    assert_eq!(got, (9500.0, 2900.0, 700.0), "{words}");
    assert_eq!(words, "F2900 kept, not raised to F4750 (0.125 mm/tooth)");
    // The larger, slower one: down, with the feed per tooth.
    assert_eq!(run(None, 2900.0, 700.0, &[10.0, 16.0], false).0, (3000.0, 1500.0, 362.0));
    // Under the tool's own there is room to follow the feed per tooth.
    assert_eq!(run(None, 500.0, 100.0, &[10.0, 6.0], false).0, (9500.0, 819.0, 164.0));
    assert_eq!(run(None, 500.0, 100.0, &[10.0, 6.0, 10.0], false).0, (5800.0, 500.0, 100.0));
    // F1500 on the 16 mm tool between them changes nothing for the 6 mm tool.
    let (got, words) = run(None, 2900.0, 700.0, &[10.0, 16.0, 6.0], false);
    assert_eq!((got, words.as_str()), ((9500.0, 2900.0, 700.0), "F2900 kept, not raised to F4750 (0.125 mm/tooth)"));
    // Back again: the number that was typed.
    assert_eq!(run(None, 2900.0, 700.0, &[10.0, 6.0, 10.0], false).0, (5800.0, 2900.0, 700.0));
    // An inch document has the same numbers, in its own words.
    let (got, words) = run(None, 2900.0, 700.0, &[10.0, 6.0], true);
    assert_eq!(got, (9500.0, 2900.0, 700.0));
    assert!(words.starts_with("F114.17 kept, not raised to F187.01 (") && words.contains("in/tooth"), "{words}");
    // Each way back to the first tool ends with what was typed.
    let ways: [&[f64]; 6] = [&[10.0, 16.0, 6.0, 10.0], &[10.0, 6.0, 16.0, 10.0], &[10.0, 3.0, 10.0], &[16.0, 3.0, 6.0, 16.0], &[6.0, 10.0, 16.0, 3.0, 6.0], &[3.0, 16.0, 3.0]];
    for way in ways {
        for speed in [None, Some(4000.0)] {
            for (feed, plunge) in [(300.0, 60.0), (1700.0, 500.0), (2900.0, 700.0), (4800.0, 3000.0)] {
                let ((s, f, p), _) = run(speed, feed, plunge, way, false);
                assert_eq!((f, p), (feed, plunge), "{way:?} S{speed:?}: S{s}");
                assert!(speed.is_none_or(|typed| typed == s), "{way:?} S{speed:?}: S{s}");
            }
        }
    }
}

/// What was typed is remembered until the user types again: another number for
/// that feed, or another speed. The next tool then counts from what stood there.
#[test]
fn what_was_typed_before_ends_with_the_next_typed_number() {
    let (small, large) = (mill(10.0, 2, 3000.0, 600.0), mill(20.0, 2, 1500.0, 400.0));
    let retyped = |edit: fn(&mut Operation)| {
        let (op, _, w, mut h) = change("2D Contour", &small, &large, None, None, |op| {
            if let OpParams::Contour { feed, finish_feed, .. } = &mut op.params {
                (*feed, *finish_feed) = (500.0, Some(300.0));
            }
        });
        let mut next = op.clone();
        edit(&mut next);
        h.execute(&w, camcraft_app::commands::EditOperationParams::with_params_and_spindle_rpm(&w, "Op", next.params, next.spindle_rpm, false).expect("typed again"));
        h.execute(&w, EditOperationLinks::new(&w, "Op", Some("OLD"), None).expect("back"));
        let op = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("op");
        let OpParams::Contour { feed, finish_feed, .. } = op.params else { panic!("a contour") };
        (op.spindle_rpm, feed, finish_feed)
    };
    assert_eq!(retyped(|_| {}), (None, 500.0, Some(300.0)), "F250 and F150 on the large tool, and back");
    // Typed on the large tool: 0.033 and 0.027 mm per tooth, twice the speed.
    // The feed can go up to the 600 of the small tool, the finish feed not.
    let feeds = |op: &mut Operation| {
        if let OpParams::Contour { feed, finish_feed, .. } = &mut op.params {
            (*feed, *finish_feed) = (100.0, Some(80.0));
        }
    };
    assert_eq!(retyped(feeds), (None, 200.0, Some(80.0)));
    // S750 on 20 mm is S1500 on 10 mm. F250 was typed for S750 from then on: the
    // small tool gives its own F300 at S1500 at most.
    assert_eq!(retyped(|op| op.spindle_rpm = Some(750.0)), (Some(1500.0), 300.0, Some(150.0)));
}
