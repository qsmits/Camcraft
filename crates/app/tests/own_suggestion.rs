//! "Use suggestion" changes one operation, and "Save in the tool" the tool. The suggested feed
//! that the page shows is the one that posts, also for a hole cycle.
//!
//! Gate map: covers app::commands (ApplyCuttingData), app::cutting (suggest_own),
//! app::cutting_hole (held_to_tool), app::operation (recipe, feed_rating).
//! Provenance: our own tests; F = fz z n of any machining handbook.

use camcraft_app::commands::{AddTool, ApplyCuttingData, CreateOperation, EditOperationParams, History, SetStock, SetStockMaterial};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, feed_hold, feed_rating, recipe, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{cutting, model, posting};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);
const ALU: Option<WorkMaterial> = Some(WorkMaterial::Aluminium6061);

struct Doc {
    w: World,
    h: History,
}

/// The speed that posts, the cutting feed (of a Drill: the one that posts), the plunge feed.
type Runs = (f64, f64, f64);

impl Doc {
    /// `ops` operations of `kind`, A, B and so on, with the user's own tool T.
    fn new(tool: Tool, kind: &str, ops: &[&str], material: Option<WorkMaterial>) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        d.h.execute(&d.w, AddTool::new(&d.w, "T", tool).expect("tool"));
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        d.material(material);
        for name in ops {
            let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
            seed_for_tool(&d.w, &mut p, &d.tool());
            d.h.execute(&d.w, CreateOperation::new(&d.w, name, "T", SrcRef::Stock, p).expect("operation"));
        }
        d
    }

    fn material(&mut self, m: Option<WorkMaterial>) {
        self.h.execute(&self.w, SetStockMaterial::new(&self.w, m).expect("material"));
    }

    fn patch(&mut self, name: &str, patch: Value) {
        self.h.execute(&self.w, EditOperationParams::with_params_patch(&self.w, name, &patch).expect("patch"));
    }

    fn tool(&self) -> Tool {
        model::find_by_name(&self.w, "T").and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    fn op(&self, name: &str) -> Operation {
        model::find_by_name(&self.w, name).and_then(|e| model::operation_of(&self.w, &e)).expect("operation")
    }

    fn runs(&self, name: &str) -> Runs {
        let op = self.op(name);
        let (feed, plunge) = match op.params {
            OpParams::Pocket { feed, plunge_feed, .. } => (feed, plunge_feed),
            OpParams::Drill { plunge_feed, .. } => (plunge_feed, plunge_feed),
            _ => panic!("a pocket or a drill"),
        };
        (posting::posted_rpm_in(&self.w, &op, &self.tool()), feed, plunge)
    }

    fn line(&self, name: &str) -> String {
        recipe::line(&self.w, &self.op(name), &self.tool()).unwrap_or_default()
    }

    fn own(&mut self, name: &str) {
        self.h.execute(&self.w, ApplyCuttingData::own(&self.w, name).expect("a suggestion"));
    }

    fn save(&mut self, name: &str) {
        self.h.execute(&self.w, ApplyCuttingData::in_tool(&self.w, name).expect("a suggestion"));
    }
}

fn shipped(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

/// The user's own cutter: general values, no row for a material.
fn mine() -> Tool {
    Tool { feed: 2000.0, ..shipped("EM-1000-4FL") }
}

#[test]
fn use_suggestion_changes_this_operation_only_in_one_step() {
    let mut d = Doc::new(mine(), "2D Pocket", &["A", "B"], STEEL);
    let (before, tool) = ((d.op("A"), d.op("B")), d.tool());
    d.own("A");
    assert_eq!(d.runs("A"), (5889.0, 1413.0, 353.0));
    assert_eq!((d.op("B"), d.tool()), (before.1.clone(), tool.clone()), "the tool and its other operation");
    assert!(d.op("A").stamp.is_none(), "the path is out of date");
    assert_eq!(d.line("A"), "Mild steel \u{b7} suggested values");
    let warned = |name: &str| recipe::missing(&d.w, &d.op(name), &d.tool()).map(|m| (m.rest, m.remedy)).expect("a warning");
    assert_eq!(warned("A"), ("The suggestion runs: S5889 F1413.".to_owned(), recipe::Remedy::SaveInTool));
    assert_eq!(warned("B").1, recipe::Remedy::UseSuggestion);
    assert!(ApplyCuttingData::own(&d.w, "A").is_err(), "it runs already");
    let more = feed_hold::words(&d.w, &d.op("A"), &d.tool());
    assert_eq!(more, None, "the general values of the tool are no advice beside it");
    d.h.undo(&d.w);
    assert_eq!((d.op("A"), d.op("B"), d.tool()), (before.0, before.1, tool), "one undo step");
    d.h.redo(&d.w);
    // Nobody typed the numbers: with another material the operation takes what its tool gives.
    d.material(ALU);
    assert_eq!((d.runs("A"), d.line("A").as_str()), (d.runs("B"), "Aluminium 6061 \u{b7} general values of the tool"));
}

/// A plunge feed that nobody typed is a quarter of the suggested feed. A typed one above it
/// comes down to it, and one below it stays.
#[test]
fn a_typed_plunge_feed_above_the_suggestion_comes_down_to_it() {
    for (typed, want) in [(1900.0, 1413.0), (90.0, 90.0)] {
        let mut d = Doc::new(mine(), "2D Pocket", &["A"], STEEL);
        d.patch("A", json!({ "plunge_feed": typed }));
        d.own("A");
        assert_eq!(d.runs("A"), (5889.0, 1413.0, want), "typed {typed}");
    }
    let mut d = Doc::new(Tool { feed: 8000.0, ..mine() }, "2D Pocket", &["A"], Some(WorkMaterial::Stainless304));
    assert_eq!(d.runs("A").2, 1250.0);
    d.own("A");
    assert_eq!(d.runs("A"), (2865.0, 516.0, 129.0), "nobody typed it");
}

#[test]
fn save_in_the_tool_writes_the_tool_and_its_operations_follow() {
    let mut d = Doc::new(mine(), "2D Pocket", &["A", "B", "C"], STEEL);
    d.patch("C", json!({ "spindle_rpm": 3000.0, "feed": 400.0 }));
    let warned = |name: &str| recipe::missing(&d.w, &d.op(name), &d.tool()).is_some();
    assert_eq!((warned("B"), warned("C")), (true, true), "also beside a speed and a feed that the user typed");
    let words = recipe::missing(&d.w, &d.op("C"), &d.tool()).map(|m| m.text());
    assert_eq!(words.as_deref(), Some("T has no values for mild steel. You typed S3000 F400. Suggested: S5889 F1413."));
    d.own("A");
    let (own, typed) = (d.runs("A"), d.runs("C"));
    d.save("A");
    let row = d.tool().cutting.into_iter().find(|r| r.material == STEEL).expect("a row for steel");
    assert_eq!((row.rpm, row.feed), (5889.0, 1413.0));
    assert_eq!((d.runs("A"), d.runs("B"), d.runs("C")), (own, own, typed), "B follows the tool; what was typed stays");
    assert_eq!(d.line("B"), "Mild steel \u{b7} values from the tool");
    assert!(ApplyCuttingData::in_tool(&d.w, "A").is_err(), "the tool has them already");
    d.h.undo(&d.w);
    assert_eq!(d.tool(), mine());
}

/// The post refuses a drill feed over the one that the tool states. So the suggestion for the
/// operation alone is held to that, and what the page shows is what posts. "Save in the tool"
/// gives the tool the whole feed.
#[test]
fn a_drill_runs_the_suggested_feed_that_is_shown() {
    let drill = |feed: f64| Tool { feed, tool_material: Some(ToolMaterial::Hss), cutting: Vec::new(), ..shipped("DR-0600") };
    let mut held = 0;
    for (feed, material) in [(115.0, ALU), (115.0, STEEL), (5000.0, ALU), (5000.0, STEEL)] {
        let mut d = Doc::new(drill(feed), "Drill", &["A", "B"], material);
        let whole = cutting::suggest(&d.w, "A").expect("a suggestion");
        let shown = cutting::suggest_own(&d.w, "A").expect("a suggestion");
        assert_eq!((shown.rpm, shown.feed), (whole.rpm, whole.feed.min(feed)));
        assert_eq!(shown.notes.iter().any(|n| n.contains("that T states")), whole.feed > feed, "{:?}", shown.notes);
        held += usize::from(whole.feed > feed);
        let (other, tool) = (d.op("B"), d.tool());
        let warned = recipe::missing(&d.w, &d.op("A"), &d.tool()).expect("a warning").text();
        assert!(warned.ends_with(&format!("Suggested: S{:.0} F{:.0}.", shown.rpm, shown.feed)), "{warned}");
        d.own("A");
        assert_eq!(d.runs("A"), (shown.rpm, shown.feed, shown.feed), "F{feed} in {material:?}");
        assert_eq!((d.op("B"), d.tool()), (other, tool));
        assert_eq!(feed_rating::problems(&d.w), Vec::<String>::new());
        d.save("B");
        assert_eq!(d.runs("B"), (whole.rpm, whole.feed, whole.feed));
        assert_eq!(feed_rating::problems(&d.w), Vec::<String>::new());
    }
    assert!(held > 0, "a feed that the tool holds");
}

/// The drill table does not speak for a mill, and the post refuses its feed for a mill that
/// drills. So there is no suggestion to click; the warning stays.
#[test]
fn a_mill_that_drills_gets_no_suggestion() {
    let mill = Tool { feed: 200.0, rpm: 4000.0, tool_material: Some(ToolMaterial::Carbide), flutes: Some(4), cutting: Vec::new(), ..shipped("CM-1000-90") };
    let d = Doc::new(mill, "Drill", &["A"], STEEL);
    let why = cutting::suggest(&d.w, "A").err().unwrap_or_default();
    assert!(why.contains("the drill table does not speak for"), "{why}");
    assert!(ApplyCuttingData::own(&d.w, "A").is_err());
    let m = recipe::missing(&d.w, &d.op("A"), &d.tool()).expect("a warning");
    assert_ne!(m.remedy, recipe::Remedy::UseSuggestion);
}
