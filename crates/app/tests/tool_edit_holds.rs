//! A command that lowers the speed of a tool to the machine takes its feeds
//! along: nobody gets more feed per tooth than somebody stated. The steps of a row
//! go with their tool, and a suggestion keeps what the other feeds were typed for.
//!
//! Gate map: covers app::commands::tool (ChangeTool, hold, clamp), app::operation
//! (numbers, number_records, tool_seed), app::commands (follow, ApplyCuttingData).
//! Provenance: our own tests; F = fz z n of any machining handbook.

use camcraft_app::commands::{AddTool, ApplyCuttingData, ChangeTool, CreateOperation, CreateSetup, DuplicateTool, EditOperationLinks, EditOperationParams, GenerateOperation, History, LoadMachine, SetSetupMachine, SetStock, SetStockMaterial};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{cutting, model};
use flecs_ecs::prelude::World;

#[path = "tool_edit_holds/typed_feeds.rs"]
mod typed_feeds;

const STEEL: WorkMaterial = WorkMaterial::MildSteel;
const ALU: WorkMaterial = WorkMaterial::Aluminium6061;

fn sized(name: &str, d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
    let corner_r = t.corner_r * d / t.diameter;
    Tool { diameter: d, corner_r, flutes: Some(z), rpm, feed, flute_len: 3.0 * d, shank_d: d, cutting: Vec::new(), tool_material: None, ..t }
}

fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    sized("EM-1000-4FL", d, z, rpm, feed)
}

fn with(t: Tool, rows: &[CuttingRow]) -> Tool {
    Tool { cutting: rows.to_vec(), ..t }
}

struct Doc {
    w: World,
    h: History,
}

impl Doc {
    /// The tools come before the machine: they keep the speeds that they state.
    fn new(tools: &[(&str, Tool)], material: Option<WorkMaterial>, max: Option<f64>) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        for (n, t) in tools {
            d.h.execute(&d.w, AddTool::new(&d.w, n, t.clone()).expect("tool"));
        }
        let m = Machine { model: "M".into(), kind: Some("mill".into()), spindle_max: max, ..Default::default() };
        d.h.execute(&d.w, LoadMachine::new(&d.w, "m.mch".into(), Some(m)).expect("machine"));
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        if material.is_some() {
            d.material(material);
        }
        d
    }

    fn material(&mut self, m: Option<WorkMaterial>) {
        self.h.execute(&self.w, SetStockMaterial::new(&self.w, m).expect("material"));
    }

    fn machine(&mut self, max: Option<f64>) {
        let m = Machine { model: "N".into(), kind: Some("mill".into()), spindle_max: max, ..Default::default() };
        let path = format!("n{}.mch", max.unwrap_or(0.0));
        self.h.execute(&self.w, LoadMachine::new(&self.w, path, Some(m)).expect("machine"));
    }

    fn add(&mut self, kind: &str, tool: &str) {
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
        seed_for_tool(&self.w, &mut p, &self.tool(tool));
        self.h.execute(&self.w, CreateOperation::new(&self.w, "Op", tool, SrcRef::Stock, p).expect("operation"));
    }

    fn tool(&self, name: &str) -> Tool {
        model::find_by_name(&self.w, name).and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    fn op(&self) -> Operation {
        model::find_by_name(&self.w, "Op").and_then(|e| model::operation_of(&self.w, &e)).expect("operation")
    }

    fn change(&self, name: &str, edit: impl FnOnce(&mut Tool)) -> Result<ChangeTool, String> {
        let mut t = self.tool(name);
        edit(&mut t);
        ChangeTool::new(&self.w, name, t).map_err(|e| e.to_string())
    }

    /// The edit, and the line that it says.
    fn edit(&mut self, name: &str, edit: impl FnOnce(&mut Tool)) -> Option<String> {
        let cmd = self.change(name, edit).expect("tool edit");
        let note = cmd.hold_note();
        self.h.execute(&self.w, cmd);
        note
    }

    fn take(&mut self, tool: &str) {
        self.h.execute(&self.w, EditOperationLinks::new(&self.w, "Op", Some(tool), None).expect("tool change"));
    }

    fn type_in(&mut self, speed: Option<f64>, edit: impl FnOnce(&mut OpParams)) {
        let mut p = self.op().params;
        edit(&mut p);
        self.h.execute(&self.w, EditOperationParams::with_params_and_spindle_rpm(&self.w, "Op", p, speed, false).expect("typed"));
    }

    /// (feed, plunge feed).
    fn feeds(&self) -> (f64, f64) {
        match self.op().params {
            OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Drill { feed, plunge_feed, .. } | OpParams::Contour { feed, plunge_feed, .. } => (feed, plunge_feed),
            other => panic!("no feeds: {other:?}"),
        }
    }

    /// (depth per pass, stepover).
    fn steps(&self) -> (f64, f64) {
        match self.op().params {
            OpParams::Face { stepdown, stepover, .. } => (stepdown.expect("a staged face"), stepover),
            OpParams::MultiAxisRough { stepdown, stepover, .. } => (stepdown, stepover),
            other => panic!("no steps: {other:?}"),
        }
    }
}

/// A tool that is faster than the spindle: an edit of its shank lowers the speed
/// that it states, and the feed with it. The operation keeps its numbers.
#[test]
fn an_edit_that_lowers_the_speed_of_a_tool_lowers_its_feed() {
    let drill = Tool { flute_len: 20.0, ..sized("DR-0600", 2.0, 2, 28000.0, 500.0) };
    let row = with(mill(2.0, 4, 28000.0, 1800.0), &[CuttingRow::plain(Some(ALU), 60000.0, 3000.0)]);
    for (what, tool, kind, material, feeds) in [
        ("a mill", mill(2.0, 4, 28000.0, 1800.0), "2D Pocket", None, (642.0, 160.0)),
        ("a drill", drill, "Drill", None, (178.0, 178.0)),
        ("the row of a material", row, "2D Pocket", Some(ALU), (500.0, 125.0)),
    ] {
        let mut d = Doc::new(&[("T", tool.clone())], material, Some(10000.0));
        d.add(kind, "T");
        assert_eq!(d.feeds(), feeds, "{what}, new");
        let before = d.op();
        let note = d.edit("T", |t| t.shank_len += 5.0).expect("the hold is said");
        assert!(note.contains("(chip load kept)"), "{what}: {note}");
        assert_eq!(d.feeds(), feeds, "{what}, after the edit: {note}");
        let (stated, now) = (tool, d.tool("T"));
        for (a, b) in [((stated.rpm, stated.feed), (now.rpm, now.feed))].into_iter().chain(stated.cutting.iter().zip(&now.cutting).map(|(a, b)| ((a.rpm, a.feed), (b.rpm, b.feed)))) {
            assert_eq!(b, (10000.0, (a.1 * 10000.0 / a.0).floor()), "{what}: each pair keeps its feed per tooth");
        }
        d.h.undo(&d.w);
        assert_eq!((d.op(), d.tool("T")), (before, stated), "{what}: one undo step");
    }
}

/// The pages of an operation edit its tool through the same door, and a copy of the
/// tool states what the first one states.
#[test]
fn the_flutes_the_grade_and_a_copy_keep_the_feed_per_revolution() {
    let mut d = Doc::new(&[("T", mill(2.0, 4, 28000.0, 1800.0))], None, Some(10000.0));
    d.add("2D Pocket", "T");
    let cmd = DuplicateTool::new(&d.w, "T").expect("copy");
    let copy = cmd.name().to_owned();
    d.h.execute(&d.w, cmd);
    d.take(&copy);
    assert_eq!(d.feeds(), (642.0, 160.0), "the copy");
    d.edit(&copy, |t| t.tool_material = Some(ToolMaterial::Carbide));
    assert_eq!(d.feeds(), (642.0, 160.0), "Tool material");
    d.take("T");
    d.edit("T", |t| t.flutes = Some(3));
    assert_eq!(d.feeds(), (642.0, 160.0), "Flutes");
}

/// What is typed in the tool: a feed is one for the speed beside it; a speed alone
/// that the machine cannot run does not lower a feed that the tool can take.
#[test]
fn a_typed_speed_or_feed_of_a_tool_is_held_as_a_pair() {
    let fast = || Doc::new(&[("T", mill(2.0, 4, 28000.0, 1800.0))], None, Some(10000.0));
    let pair = |d: &Doc| (d.tool("T").rpm, d.tool("T").feed);
    let mut d = fast();
    d.edit("T", |t| t.feed = 2500.0);
    assert_eq!(pair(&d), (10000.0, 892.0), "F2500 was typed for S28000");
    let mut d = fast();
    d.edit("T", |t| t.feed = 1000.0);
    assert_eq!(pair(&d), (10000.0, 357.0), "and F1000 too");
    let mut d = fast();
    d.edit("T", |t| t.rpm = 30000.0);
    assert_eq!(pair(&d), (10000.0, 642.0), "never more per tooth than the tool stated");
    let mut d = fast();
    d.edit("T", |t| (t.rpm, t.feed) = (30000.0, 3000.0));
    assert_eq!(pair(&d), (10000.0, 1000.0));
    let mut d = Doc::new(&[("T", mill(6.0, 4, 9500.0, 1800.0))], None, Some(12000.0));
    let note = d.edit("T", |t| t.rpm = 30000.0);
    assert_eq!(pair(&d), (12000.0, 1800.0), "less per tooth than at S9500");
    assert_eq!(note.as_deref(), Some("spindle speed 30000 rpm held to the machine's maximum 12000"));
    // An inch document says its own unit.
    let mut d = fast();
    camcraft_app::units::set(&d.w, camcraft_app::units::Unit::Inches);
    let note = d.edit("T", |t| t.shank_len += 1.0);
    assert_eq!(note.as_deref(), Some("spindle speed 28000 rpm held to the machine's maximum 10000; feed 70.87 -> 25.28 in/min (chip load kept)"));
}

/// A pair that is over the table also at the held speed refuses the edit by name,
/// for a feed that nobody typed too.
#[test]
fn a_held_pair_over_the_table_still_refuses_the_edit() {
    let row = |feed: f64| with(Tool { tool_material: Some(ToolMaterial::Carbide), ..mill(2.0, 4, 28000.0, 1800.0) }, &[CuttingRow::plain(Some(ALU), 60000.0, feed)]);
    let mut d = Doc::new(&[("T", row(9000.0))], Some(ALU), Some(10000.0));
    d.add("2D Pocket", "T");
    let before = d.tool("T");
    let why = d.change("T", |t| t.shank_len += 5.0).err().expect("0.0375 mm per tooth");
    assert!(why.contains("Op runs 1500 at the held 10000 rpm") && why.contains("over the material's stated 0.0167"), "{why}");
    assert_eq!(d.tool("T"), before);
    let mut d = Doc::new(&[("T", row(3000.0))], Some(ALU), Some(10000.0));
    d.add("2D Pocket", "T");
    let why = d.change("T", |t| t.cutting[0].feed = 9000.0).err().expect("the feed that lands is judged, not the one of before");
    assert!(why.contains("Op runs 1500 at the held 10000 rpm"), "{why}");
    d.edit("T", |t| t.shank_len += 5.0);
    assert_eq!(d.feeds().0, 500.0, "0.0125 is inside the table");
}

/// A turning tool that states a cutting speed and a feed per revolution has no
/// feed per minute that goes with its rpm.
#[test]
fn a_turning_tool_keeps_its_feed() {
    let data = camcraft_app::tools::TurningData { vc: 200.0, feed_per_rev: 0.1, max_rpm: None };
    let t = catalog().into_iter().find(|(n, _)| *n == "TN-1600-0R8").map(|(_, t)| t).expect("catalog tool");
    let feed = t.feed;
    let mut d = Doc::new(&[("T", Tool { turning: Some(data), ..t })], None, Some(1000.0));
    d.edit("T", |t| t.shank_len += 1.0);
    assert_eq!((d.tool("T").rpm, d.tool("T").feed), (1000.0, feed));
}

/// The step and the stepover of a row belong to its tool and its material.
#[test]
fn the_steps_of_a_row_do_not_stay_with_another_tool_or_material() {
    let row = CuttingRow { stepdown: Some(6.0), stepover: Some(8.0), ..CuttingRow::plain(Some(STEEL), 2000.0, 400.0) };
    let mut d = Doc::new(&[("D16", with(mill(16.0, 4, 3000.0, 800.0), &[row])), ("D3", mill(3.0, 2, 12000.0, 600.0))], Some(STEEL), None);
    d.add("Face", "D16");
    assert_eq!(d.steps(), (6.0, 8.0));
    d.take("D3");
    assert_eq!(d.steps(), (0.5, 1.5), "those of a new Face with the 3 mm mill");
    d.take("D16");
    assert_eq!(d.steps(), (6.0, 8.0));
    d.material(Some(ALU));
    assert_eq!(d.steps(), (0.5, 3.0), "aluminium has no row");

    let ball = |d: f64, rows: &[CuttingRow]| with(sized("BN-0600", d, 2, 9000.0, 600.0), rows);
    let mut d = Doc::new(&[("B16", ball(16.0, &[CuttingRow { stepover: Some(2.0), ..row }])), ("B3", ball(3.0, &[]))], Some(STEEL), None);
    d.add("Multi-Axis Rough", "B16");
    assert_eq!(d.steps(), (6.0, 2.0));
    d.take("B3");
    assert_eq!(d.steps().0, 1.5, "half the diameter of the ball");
    assert!(d.steps().1 <= 1.5, "{:?}", d.steps());
}

/// A row that states more than its tool can cut (the tool of an old file: the
/// editor refuses it) is held to the tool, and in a Face to the flat of its tip.
#[test]
fn a_step_is_never_deeper_than_the_flutes_or_wider_than_the_cutter() {
    let row = CuttingRow { stepdown: Some(30.0), stepover: Some(12.0), ..CuttingRow::plain(None, 2000.0, 400.0) };
    let start = |tool: Tool| {
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Face").expect("kind"));
        seed_for_tool(&new_world(), &mut p, &tool);
        let OpParams::Face { stepdown, stepover, .. } = p else { panic!("a face") };
        (stepdown, stepover)
    };
    let flat = Tool { flute_len: 9.0, ..with(mill(6.0, 4, 3000.0, 800.0), &[row]) };
    assert_eq!(start(flat.clone()), (Some(9.0), 6.0));
    let nose = catalog().into_iter().find(|(n, _)| *n == "BB-0600-R1").map(|(_, t)| t).expect("catalog tool");
    assert_eq!(start(Tool { flute_len: 9.0, cutting: vec![row], ..nose }), (Some(9.0), 4.0), "the corner radius cuts no flat");
}

/// Whole mm/min go down: never more for each tooth than the tool states, also when
/// the speed comes back. A feed under 1 mm/min is not made up: it is refused.
#[test]
fn a_lowered_feed_is_rounded_down_and_never_made_up() {
    for (feed, held, back) in [(210.0, 10.0, 210.0), (30.0, 1.0, 30.0)] {
        let mut d = Doc::new(&[("T", mill(0.5, 1, 60000.0, feed))], None, Some(3000.0));
        d.add("2D Pocket", "T");
        assert_eq!(d.feeds().0, held, "F{feed} at S60000, new");
        d.edit("T", |t| t.shank_len += 1.0);
        assert_eq!((d.tool("T").feed, d.feeds().0), (held, held));
        d.machine(None);
        d.type_in(Some(60000.0), |_| {});
        assert!(d.feeds().0 <= back && d.feeds().1 <= back / 4.0, "F{feed}: {:?}", d.feeds());
    }
    let mut d = Doc::new(&[("T", mill(6.0, 1, 60000.0, 5.0))], None, Some(3000.0));
    d.add("Face", "T");
    let why = d.change("T", |t| t.shank_len += 1.0).err().expect("F0.25");
    assert!(why.contains("5 mm/min at 60000 rpm is 0.25 mm/min at the machine's 3000 rpm"), "{why}");
    assert_eq!(d.tool("T").feed, 5.0);
    // With a speed that the machine runs only the feed is left to name.
    d.type_in(Some(3000.0), |_| {});
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("path"));
    let named = camcraft_app::operation::feed_rating::problems(&d.w);
    assert!(named.iter().any(|l| l.starts_with("Op: feed 0.25 mm/min is under")), "{named:?}");
}

/// The feed beside a new speed that the machine does not run was right for the
/// speed of before.
#[test]
fn a_held_speed_that_was_typed_lower_does_not_raise_the_feed_per_tooth() {
    let row = |t: Tool| with(t, &[CuttingRow::plain(Some(STEEL), 12000.0, 1200.0)]);
    for (tool, material) in [(mill(6.0, 2, 12000.0, 1200.0), None), (row(mill(6.0, 2, 12000.0, 1200.0)), Some(STEEL))] {
        let mut d = Doc::new(&[("T", tool)], material, Some(6000.0));
        d.add("2D Pocket", "T");
        assert_eq!(d.feeds().0, 600.0);
        d.edit("T", |t| match t.cutting.first_mut() {
            Some(r) if material.is_some() => r.rpm = 8000.0,
            _ => t.rpm = 8000.0,
        });
        assert_eq!(d.feeds().0, 600.0, "{material:?}: 0.050 mm for each tooth, as before");
    }
}

/// A tool that is added is held with the row of the material, not only with its
/// running pair.
#[test]
fn a_tool_that_is_added_is_held_with_its_row() {
    let mut d = Doc::new(&[], Some(STEEL), Some(6000.0));
    let mut add = AddTool::new(&d.w, "T", with(mill(6.0, 2, 9000.0, 900.0), &[CuttingRow::plain(Some(STEEL), 12000.0, 1200.0), CuttingRow::plain(Some(ALU), 20000.0, 4000.0)])).expect("tool");
    let said = add.clamp_to_spindle(&d.w).expect("held");
    d.h.execute(&d.w, add);
    let t = d.tool("T");
    let of = |m| t.cutting.iter().find(|r| r.material == Some(m)).map(|r| (r.rpm, r.feed));
    assert_eq!((of(STEEL), of(ALU)), (Some((6000.0, 600.0)), Some((20000.0, 4000.0))), "{said}");
    d.add("2D Pocket", "T");
    assert_eq!((camcraft_app::posting::posted_rpm_in(&d.w, &d.op(), &t), d.feeds().0), (6000.0, 600.0));
}
