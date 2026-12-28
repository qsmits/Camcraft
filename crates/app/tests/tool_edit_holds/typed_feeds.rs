//! The feeds that somebody typed, where the program lowers the speed of the tool: a
//! hold to the machine, "Use suggestion".
//! Provenance: our own tests; F = fz z n of any machining handbook.

use super::*;

/// "Use suggestion" lowers the speed of the tool or of the operation. A plunge feed
/// and a finish feed that were typed go down with it: at the old number each tooth
/// took 2.5 times what was typed.
#[test]
fn a_suggestion_keeps_what_the_other_feeds_were_typed_for() {
    let grade = |t: Tool| Tool { tool_material: Some(ToolMaterial::Hss), ..t };
    let tools = [("D10", grade(with(mill(10.0, 1, 5000.0, 400.0), &[CuttingRow::plain(Some(STEEL), 2228.0, 100.0)]))), ("D20", grade(mill(20.0, 1, 2228.0, 900.0)))];
    for own_speed in [None, Some(2228.0)] {
        let mut d = Doc::new(&tools, Some(STEEL), None);
        d.add("2D Contour", "D10");
        d.type_in(own_speed, |p| {
            if let OpParams::Contour { plunge_feed, finish_feed, .. } = p {
                (*plunge_feed, *finish_feed) = (35.0, Some(40.0));
            }
        });
        d.h.execute(&d.w, ApplyCuttingData::new(&d.w, "Op").expect("suggestion"));
        let slower = d.op().spindle_rpm.unwrap_or_else(|| d.tool("D10").cutting[0].rpm);
        assert!(slower < 2000.0, "the suggestion moved the speed: {slower}");
        let finish = |d: &Doc| if let OpParams::Contour { finish_feed, .. } = d.op().params { finish_feed } else { None };
        assert_eq!((d.feeds().1, finish(&d)), ((35.0 * slower / 2228.0).floor(), Some((40.0 * slower / 2228.0).floor())), "own speed {own_speed:?}");
        d.take("D20");
        let k = d.op().spindle_rpm.unwrap_or(2228.0) / 2228.0;
        let OpParams::Contour { plunge_feed, finish_feed, .. } = d.op().params else { panic!("a contour") };
        let at_most = |v: f64| (v * k.min(slower / 2228.0)).floor();
        // Whole numbers go down at each change.
        let near = |now: f64, v: f64| now <= at_most(v) && now >= at_most(v) - 1.0;
        assert!(near(plunge_feed, 35.0) && finish_feed.is_some_and(|f| near(f, 40.0)), "own speed {own_speed:?}: {plunge_feed} {finish_feed:?}");
        assert!(cutting::feed_of(&d.op().params).is_some_and(|f| f > 0.0));
    }
}

/// A lower speed of the tool takes each typed feed down, also one that the user types.
#[test]
fn each_typed_feed_goes_down_with_a_speed_that_the_program_lowers() {
    let typed = |d: &Doc| match &d.op().params {
        OpParams::Contour { feed, plunge_feed, finish_feed, links, .. } => [*feed, *plunge_feed, finish_feed.unwrap_or(0.0), links.approach.ramp_feed],
        other => panic!("a contour: {other:?}"),
    };
    let start = || {
        let mut d = Doc::new(&[("T", mill(6.0, 2, 12000.0, 1200.0))], None, None);
        d.add("2D Contour", "T");
        d.type_in(None, |p| {
            if let OpParams::Contour { feed, plunge_feed, finish_feed, links, .. } = p {
                (*feed, *plunge_feed, *finish_feed, links.approach.ramp_feed) = (600.0, 120.0, Some(300.0), 240.0);
            }
        });
        d
    };
    let (full, half) = ([600.0, 120.0, 300.0, 240.0], [300.0, 60.0, 150.0, 120.0]);
    let mut d = start();
    d.machine(Some(6000.0));
    assert_eq!((typed(&d), d.tool("T").rpm), (full, 12000.0), "another machine lowers no speed that posts: the post names it");
    d.edit("T", |t| t.shank_len += 1.0).expect("held");
    assert_eq!((typed(&d), d.tool("T").rpm), (half, 6000.0), "the hold of the tool");
    let op = d.op();
    let words = camcraft_app::operation::feed_hold::words(&d.w, &op, &d.tool("T")).expect("the page says it");
    assert_eq!(words, "the tool gives feed 600, plunge feed 150 mm/min (type it)");
    d.edit("T", |t| t.shank_len += 1.0);
    assert_eq!(typed(&d), half, "nothing goes down twice");
    d.h.undo(&d.w);
    d.h.undo(&d.w);
    assert_eq!(typed(&d), full, "undo");
    // Typed beside the S12000 of the tool, which the machine does not run.
    d.type_in(None, |p| {
        if let OpParams::Contour { feed, .. } = p {
            *feed = 500.0;
        }
    });
    d.edit("T", |t| t.shank_len += 1.0);
    assert_eq!(typed(&d), [250.0, 60.0, 150.0, 120.0]);
    // An axis limit held the feed, and then the speed goes down.
    let mut d = start();
    let axis = |n: &str| AxisLimits { name: n.into(), feed: Some(400.0), ..Default::default() };
    let m = Machine { model: "S".into(), kind: Some("mill".into()), axes: vec![axis("X"), axis("Y")], ..Default::default() };
    d.h.execute(&d.w, LoadMachine::new(&d.w, "s.mch".into(), Some(m)).expect("machine"));
    d.material(Some(STEEL));
    assert_eq!(typed(&d)[0], 400.0);
    d.machine(Some(6000.0));
    d.edit("T", |t| t.shank_len += 1.0);
    assert_eq!(typed(&d)[0], 300.0, "0.025 mm for each tooth, as it was typed");
    let mut d = start();
    d.edit("T", |t| t.rpm = 6000.0);
    assert_eq!(typed(&d), half, "a speed that the user types");
    // Its own speed is the word of the user: the post names one that is too high.
    let mut d = start();
    d.type_in(Some(12000.0), |_| {});
    d.machine(Some(6000.0));
    assert_eq!((typed(&d), d.op().spindle_rpm), (full, Some(12000.0)));
}

/// The hold reads the machine of the active setup. An operation on a setup with a
/// faster machine runs the tool too: its typed feed goes down with the held speed.
#[test]
fn the_hold_of_a_tool_lowers_a_typed_feed_on_another_setup() {
    let mut d = Doc::new(&[("T", mill(6.0, 2, 12000.0, 1200.0))], None, None);
    d.h.execute(&d.w, CreateSetup::new(&d.w, None, None).expect("setup"));
    d.add("2D Pocket", "T");
    d.type_in(None, |p| {
        if let OpParams::Pocket { feed, .. } = p {
            *feed = 600.0;
        }
    });
    let own = camcraft_app::setup::active(&d.w).expect("a setup");
    let fast = Machine { model: "F".into(), kind: Some("mill".into()), spindle_max: Some(15000.0), ..Default::default() };
    d.h.execute(&d.w, SetSetupMachine::new(&d.w, &own, Some(("f.mch".into(), Some(fast)))).expect("its machine"));
    d.h.execute(&d.w, CreateSetup::new(&d.w, None, None).expect("setup"));
    d.machine(Some(6000.0));
    assert_eq!(d.feeds().0, 600.0, "its own machine runs S12000");
    d.edit("T", |t| t.shank_len += 1.0).expect("held");
    assert_eq!((d.tool("T").rpm, d.feeds().0), (6000.0, 300.0));
}

/// A number that is typed after a change ends what was typed before it, also when
/// it is the number that the change left.
#[test]
fn a_new_typed_feed_ends_the_record_of_the_old_one() {
    let tools = [("A", mill(6.0, 2, 6000.0, 600.0)), ("B", mill(6.0, 2, 3000.0, 300.0)), ("C", mill(6.0, 2, 6000.0, 100.0))];
    let put = |d: &mut Doc, what: usize, v: f64| {
        d.type_in(None, |p| {
            if let OpParams::Contour { finish_feed, links, .. } = p {
                match what {
                    0 => *finish_feed = Some(v),
                    1 => links.approach.ramp_feed = v,
                    _ => links.approach.plunge_feed = v,
                }
            }
        });
    };
    let read = |d: &Doc, what: usize| match &d.op().params {
        OpParams::Contour { finish_feed, links, .. } => [finish_feed.unwrap_or(0.0), links.approach.ramp_feed, links.approach.plunge_feed][what],
        other => panic!("a contour: {other:?}"),
    };
    for what in 0..3 {
        let mut d = Doc::new(&tools, None, None);
        d.add("2D Contour", "A");
        put(&mut d, what, 300.0);
        d.take("B");
        assert_eq!(read(&d, what), 150.0);
        put(&mut d, what, 140.0);
        put(&mut d, what, 150.0);
        d.take("C");
        assert_eq!(read(&d, what), 150.0, "feed {what}: 300 is not what was typed last");
    }
}

/// "Use suggestion" on one operation lowers the speed of the tool: the typed feed of
/// the other operation goes with it.
#[test]
fn a_suggestion_on_one_operation_lowers_the_typed_feed_of_the_other() {
    let tool = Tool { tool_material: Some(ToolMaterial::Hss), ..with(mill(10.0, 1, 5000.0, 400.0), &[CuttingRow::plain(Some(STEEL), 2228.0, 100.0)]) };
    let mut d = Doc::new(&[("T", tool)], Some(STEEL), None);
    d.add("2D Contour", "T");
    d.type_in(None, |p| {
        if let OpParams::Contour { feed, .. } = p {
            *feed = 90.0;
        }
    });
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind"));
    seed_for_tool(&d.w, &mut p, &d.tool("T"));
    d.h.execute(&d.w, CreateOperation::new(&d.w, "Other", "T", SrcRef::Stock, p).expect("operation"));
    d.h.execute(&d.w, ApplyCuttingData::new(&d.w, "Other").expect("suggestion"));
    let slower = d.tool("T").cutting[0].rpm;
    assert!(slower < 2228.0, "{slower}");
    assert_eq!(d.feeds().0, (90.0 * slower / 2228.0).floor());
    // One that raises the speed raises no feed over the typed number.
    d.edit("T", |t| t.cutting[0].rpm = 300.0);
    d.type_in(None, |p| {
        if let OpParams::Contour { feed, .. } = p {
            *feed = 20.0;
        }
    });
    d.h.execute(&d.w, ApplyCuttingData::new(&d.w, "Other").expect("suggestion"));
    assert_eq!((d.tool("T").cutting[0].rpm, d.feeds().0), (slower, 20.0));
}

/// A feed that the chip table of another tool holds takes the own feed per tooth of that tool
/// at the speed that runs, and goes down with it.
#[test]
fn a_feed_that_gave_way_is_the_one_of_the_tool() {
    let grade = |t: Tool| Tool { tool_material: Some(ToolMaterial::Carbide), ..t };
    let small = grade(with(mill(3.0, 1, 2400.0, 120.0), &[CuttingRow::plain(Some(STEEL), 2400.0, 24.0)]));
    let mut d = Doc::new(&[("D16", grade(mill(16.0, 4, 2400.0, 800.0))), ("D3", small)], Some(STEEL), None);
    d.add("2D Pocket", "D16");
    d.type_in(None, |p| {
        if let OpParams::Pocket { feed, .. } = p {
            *feed = 880.0;
        }
    });
    d.take("D3");
    assert_eq!(d.feeds().0, 24.0, "its own 0.010 mm for its one tooth");
    d.edit("D3", |t| t.cutting[0].rpm = 6000.0);
    assert_eq!(d.feeds().0, 24.0);
    d.edit("D3", |t| t.cutting[0].rpm = 1500.0);
    assert_eq!(d.feeds().0, 24.0, "the row states F24 at S1500 now");
}

/// A suggestion takes the place of a typed speed also where that number stands already:
/// another tool gives its own speed, and nothing of the one that was typed before.
#[test]
fn a_suggestion_states_a_speed_that_stands_already() {
    let grade = |t: Tool| Tool { tool_material: Some(ToolMaterial::Carbide), ..t };
    let mut d = Doc::new(&[("D1", grade(mill(1.0, 2, 50000.0, 500.0))), ("D25", grade(mill(25.0, 2, 2292.0, 500.0)))], Some(ALU), Some(2600.0));
    d.add("2D Pocket", "D25");
    d.type_in(Some(3500.0), |_| {});
    d.take("D1");
    assert_eq!(d.op().spindle_rpm, Some(2600.0), "held to the machine");
    d.h.execute(&d.w, ApplyCuttingData::new(&d.w, "Op").expect("suggestion"));
    assert_eq!(d.op().spindle_rpm, Some(2600.0), "the machine holds the suggestion too");
    d.take("D25");
    assert_eq!(d.op().spindle_rpm, None, "nobody typed it: the S2292 of the tool");
}

/// A project of before does not say for which speed a feed was typed. On a machine that
/// is slower than the tool the higher speed counts: too low, never too high.
#[test]
fn a_typed_feed_of_a_project_of_before_counts_from_the_speed_of_its_tool() {
    let mut d = Doc::new(&[("T", mill(6.0, 2, 12000.0, 1200.0))], None, None);
    d.add("2D Pocket", "T");
    d.type_in(None, |p| {
        if let OpParams::Pocket { feed, .. } = p {
            *feed = 600.0;
        }
    });
    let mut file: serde_json::Value = serde_json::from_str(&camcraft_app::project::save_text(&d.w).expect("save")).expect("json");
    for e in file["entities"].as_array_mut().expect("entities") {
        if let Some(op) = e.get_mut("operation").and_then(|op| op.as_object_mut()) {
            assert!(op["origins"]["typed"].is_array(), "the file has it");
            op.remove("origins");
        }
    }
    let w = new_world();
    camcraft_app::project::open(&w, &file.to_string()).expect("open");
    let mut d = Doc { w, h: History::default() };
    d.machine(Some(6000.0));
    assert_eq!(d.feeds().0, 600.0);
    d.edit("T", |t| t.shank_len += 1.0);
    assert_eq!((d.tool("T").rpm, d.feeds().0), (6000.0, 300.0));
}

/// A patch that names a ramp or an entry feed states it, also with the number that a
/// change left.
#[test]
fn a_patch_that_names_a_ramp_feed_states_it() {
    let mut d = Doc::new(&[("A", mill(6.0, 2, 6000.0, 600.0)), ("B", mill(6.0, 2, 3000.0, 300.0)), ("C", mill(6.0, 2, 1500.0, 100.0))], None, None);
    let ramp = |d: &Doc| match &d.op().params {
        OpParams::Contour { links, .. } => links.approach.ramp_feed,
        other => panic!("a contour: {other:?}"),
    };
    d.add("2D Contour", "A");
    d.type_in(None, |p| {
        if let OpParams::Contour { links, .. } = p {
            links.approach.ramp_feed = 300.0;
        }
    });
    d.machine(Some(4000.0));
    d.take("B");
    assert_eq!(ramp(&d), 150.0);
    let patch = serde_json::json!({ "links": { "approach": { "ramp_feed": 150.0 } } });
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &patch).expect("patch"));
    d.take("C");
    assert_eq!(ramp(&d), 75.0);
}
