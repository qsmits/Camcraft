//! What the window keeps between two frames is what it reads anew, after each
//! kind of change: the parallels, the vise, the stock, the zero, a hole, the tool,
//! its size and its holder, a deleted operation, each with undo and redo, and
//! another project. The changes go through the history alone, without the window's
//! own counter; the Tools branch is folded, so its count and mark are read too.
//! Gate map: covers ui::egui_app::issues_card, ui::operation_state, ui::frame_cache.
//! Provenance: CamCraft's frame cost rule (#2238), our own plate.

use std::fmt::Write as _;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, ChangeTool, Command, CreateOperation, DeleteEntity, EditOperationLinks, EditOperationParams,
    ImportModel, SetAccessory, SetStock, SetToolBody, SetVise, SetWcsOrigin,
};
use camcraft_app::operation::{self, OpType};
use camcraft_app::{fixture, project};

use super::*;
use crate::egui_app::browser_setup_props::Prop;
use crate::egui_app::browser_tree::browser_rows;
use crate::egui_app::issues_card::{rows, seat_rows};
use crate::frame_cache::hole_marks;
use crate::operation_state::{OperationState, cached_estimate};

const SETUP: &str = "Setup1";
const CHUCK: &str = "BT40 Keyless drill chuck 1-13 mm";

fn tool(name: &str) -> camcraft_app::tools::Tool {
    camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == name).expect("catalog tool").1
}

fn run(st: &mut State, cmd: impl Command + 'static) {
    st.history.execute(&st.world, cmd);
}

/// The plate on parallels in a vise, with two sizes drilled.
fn job() -> (State, String) {
    let mut st = ShellUi::fresh().state;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    let import = ImportModel::new(&path).expect("interface plate");
    let part = SrcRef::Entity(import.name().to_owned());
    run(&mut st, import);
    st.run(CommandKind::StockFitSides { sides: [1.0; 6] });
    let params = camcraft_app::vise::size("6 in").expect("vise").half_open();
    let vise = params.base_name();
    st.run(CommandKind::TurnPartPlaceVise { setup: SETUP.into(), params, yaw_deg: 0.0 });
    let params = Accessory::default_of("parallels").expect("parallels");
    let placement = AccessoryPlacement::UnderStockInVise { vise: vise.clone(), above: 5.0 };
    st.run(CommandKind::InsertAccessory { setup: Some(SETUP.into()), params, placement });
    assert!(st.status.starts_with("placed "), "{}", st.status);
    let all = operation::holes_of(&st.world, Some(SETUP), &part).expect("holes");
    for (name, cutter) in [("Drill1", "DR-0550"), ("Drill2", "DR-0800")] {
        let t = tool(cutter);
        let mut params = operation::seed_params(OpType::Drill.ordinal());
        operation::seed_for_tool(&st.world, &mut params, &t);
        operation::seed_for_part(&st.world, Some(SETUP), &mut params);
        if let OpParams::Drill { holes, .. } = &mut params {
            *holes = all.iter().copied().filter(|h| (2.0 * h.radius - t.diameter).abs() < 0.05).collect();
            assert!(!holes.is_empty(), "{cutter}");
        }
        let add = AddTool::new(&st.world, cutter, t).expect("tool");
        run(&mut st, add);
        let new = CreateOperation::new(&st.world, name, cutter, part.clone(), params).expect("operation");
        run(&mut st, new);
        st.run(CommandKind::GenerateOperation(name.into()));
        st.settle();
    }
    st.sync_ops_ui();
    st.set_prop_open(SETUP, Prop::Tools, false);
    (st, vise)
}

/// The page, the Browser, the Issues card, the Checks and the Post window.
fn said(st: &mut State, vise: &str) -> String {
    let mut out = String::new();
    for name in ["Drill1", "Drill2"] {
        let Some(e) = model::find_by_name(&st.world, name) else { continue };
        let os = OperationState::read(st, &e);
        let est = cached_estimate(st, &e, os.word);
        let page = crate::egui_app::op_page::status_text(st, name);
        writeln!(out, "page {name} {os:?} {est:?} {:?} {:?}", page.0, page.2).expect("text");
    }
    // A worker recognizes the holes of a new pose: an answer is compared, not a wait.
    while hole_marks::read(st).pending {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let marks = hole_marks::read(st);
    writeln!(out, "marks {} {:?}", marks.all_made, marks.lines).expect("text");
    let fit = seat_rows::parallels(st, Some(SETUP), vise).map(|p| (p.pair, p.fixed, p.above_floor, p.current_above, p.opening));
    writeln!(out, "parallels {fit:?}").expect("text");
    writeln!(out, "opening {:?} box {:?}", seat_rows::opening_of(st, vise), seat_rows::box_of(st, Some(SETUP))).expect("text");
    for r in browser_rows(st).0 {
        writeln!(out, "browser {} | {} | {} | {:?} | {:?} | {:?}", r.label, r.suffix, r.subtitle, r.folded_count, r.state, r.live).expect("text");
    }
    for r in rows::collect(st) {
        writeln!(out, "issue {r:?}").expect("text");
    }
    for r in st.check_rows() {
        writeln!(out, "check {r:?}").expect("text");
    }
    let dlg = crate::egui_app::post_dialog::PostDialogState::open(st);
    writeln!(out, "post {:?}", st.hold_verdict(&dlg)).expect("text");
    out
}

/// The kept answer and the one of a window that kept nothing are the same.
fn check(st: &mut State, vise: &str, what: &str) -> String {
    let warm = said(st, vise);
    st.checks_cache = Default::default();
    st.frame_cache = Default::default();
    st.post_jobs.hold = Default::default();
    let cold = said(st, vise);
    for (a, b) in warm.lines().zip(cold.lines()) {
        assert!(a == b, "{what}:\nkept {}\nread {}", a.chars().take(900).collect::<String>(), b.chars().take(900).collect::<String>());
    }
    assert_eq!(warm.lines().count(), cold.lines().count(), "{what}");
    for (name, e) in model::named_entities(&st.world) {
        if model::is_operation(&st.world, &e) {
            let kept = operation::first_traverse_entity_warnings_cached(&st.world, &e);
            assert_eq!(*kept, operation::first_traverse_entity_warnings(&st.world, &e), "{what}: {name}");
        }
    }
    warm
}

/// One change, its undo and its redo. The window has read the state before each.
fn change(st: &mut State, vise: &str, what: &str, edit: impl FnOnce(&mut State)) {
    let before = check(st, vise, what);
    let doc = st.doc_version;
    edit(st);
    assert_eq!(st.doc_version, doc, "{what}: only the history says that something changed");
    let after = check(st, vise, what);
    assert_ne!(before, after, "{what} changes nothing that is shown");
    assert!(st.history.undo(&st.world));
    assert_eq!(check(st, vise, &format!("{what}, undone")), before, "{what}: undo");
    assert!(st.history.redo(&st.world));
    assert_eq!(check(st, vise, &format!("{what}, again")), after, "{what}: redo");
    assert!(st.history.undo(&st.world));
}

#[test]
fn what_is_kept_follows_the_workholding_the_stock_and_the_zero() {
    let (mut st, vise) = job();
    let v = vise.as_str();
    change(&mut st, v, "parallels of another height", |st| {
        let pair = |e: &camcraft_app::world::Entity| fixture::def_of(&st.world, e).and_then(|d| d.accessory);
        let (name, e) = fixture::tagged(&st.world, Some(SETUP)).into_iter().find(|(_, e)| pair(e).is_some()).expect("parallels");
        let Some(Accessory::Parallels { height, thickness, length, spacing }) = pair(&e) else { panic!("parallels") };
        let next = Accessory::Parallels { height: height + 4.0, thickness, length, spacing };
        let cmd = SetAccessory::new(&st.world, &name, next).expect("taller");
        run(st, cmd);
    });
    change(&mut st, v, "jaws further open", |st| {
        let e = model::find_by_name(&st.world, v).expect("vise");
        let mut p = fixture::def_of(&st.world, &e).and_then(|d| d.vise).expect("vise");
        p.opening += 3.0;
        let cmd = SetVise::new(&st.world, v, p).expect("opened");
        run(st, cmd);
    });
    change(&mut st, v, "a larger stock", |st| {
        let e = camcraft_app::setup::stock_entity(&st.world, Some(SETUP)).expect("stock");
        let Some(camcraft_app::stock::StockShape::Box { dx, dy, dz }) = model::stock_def_of(&st.world, &e) else { panic!("block") };
        let at = model::transform_of(&st.world, &e).expect("place");
        let cmd = SetStock::new(&st.world, camcraft_app::stock::StockShape::Box { dx, dy: dy + 6.0, dz: dz + 5.0 }, at).expect("stock");
        run(st, cmd);
    });
    change(&mut st, v, "a work zero in the stock", |st| {
        // Nobody placed it before: the step makes it, and its undo takes it away.
        let mut at = camcraft_app::schema::Location::default();
        at.pos.z = 7.0;
        let cmd = SetWcsOrigin::for_setup(&st.world, Some(SETUP), at).expect("zero").with_stock_source(&st.world, Some(SETUP));
        run(st, cmd);
    });
}

#[test]
fn what_is_kept_follows_the_tools_the_holes_and_another_project() {
    let (mut st, vise) = job();
    let v = vise.as_str();
    change(&mut st, v, "one hole less", |st| {
        let e = model::find_by_name(&st.world, "Drill2").expect("Drill2");
        let mut params = model::operation_of(&st.world, &e).expect("operation").params;
        if let OpParams::Drill { holes, .. } = &mut params {
            let _ = holes.pop();
        }
        let cmd = EditOperationParams::new(&st.world, "Drill2", params).expect("holes");
        run(st, cmd);
    });
    change(&mut st, v, "the other tool", |st| {
        let cmd = EditOperationLinks::new(&st.world, "Drill2", Some("DR-0550"), None).expect("tool");
        run(st, cmd);
    });
    change(&mut st, v, "a tool of another size", |st| {
        let next = camcraft_app::tools::Tool { diameter: 7.0, ..tool("DR-0800") };
        let cmd = ChangeTool::new(&st.world, "DR-0800", next).expect("size");
        run(st, cmd);
    });
    change(&mut st, v, "a drill chuck", |st| {
        let cmd = SetToolBody::library(&st.world, "DR-0800", CHUCK, None, Some(90.0)).expect("chuck");
        run(st, cmd);
    });
    change(&mut st, v, "an operation deleted", |st| {
        let cmd = DeleteEntity::new(&st.world, "Drill2").expect("delete");
        run(st, cmd);
    });

    // Another project in the same window: none of the answers of this one.
    let text = project::save_text(&st.world).expect("save");
    let cmd = DeleteEntity::new(&st.world, "Drill1").expect("delete");
    run(&mut st, cmd);
    let fewer = project::save_text(&st.world).expect("save");
    for (text, there) in [(&fewer, false), (&text, true)] {
        let _ = said(&mut st, v);
        project::open(&st.world, text).expect("open");
        st.history.clear();
        let now = check(&mut st, v, "another project");
        assert_eq!(now.contains("page Drill1 "), there, "Drill1 is in the project: {there}");
    }
}

/// Setup3 takes over what Setup2 left of the block of Setup1. A change of Setup2
/// alone moves the stock top of Setup3, or takes its stock away: the height and its
/// note follow. `height_memo` has a key of its own, so it is compared by itself.
#[test]
fn a_height_follows_a_change_of_the_setup_in_the_middle_of_a_carry() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupMachine, SetSetupRelative, SetSetupStockSource};
    use camcraft_app::geometry::{Point3, cube};
    use camcraft_app::operation::HeightReference;
    use camcraft_app::schema::Location;
    use camcraft_app::setup_stock::StockSource;
    use camcraft_app::stock::StockShape;

    let job = || {
        let mut st = ShellUi::blank().state;
        let part = ImportModel::from_mesh("part", cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 15.0)));
        run(&mut st, part);
        let block = |st: &mut State, dz: f64| {
            let cmd = SetStock::new(&st.world, StockShape::Box { dx: 60.0, dy: 60.0, dz }, Location::default()).expect("stock");
            run(st, cmd);
        };
        block(&mut st, 20.0);
        for (name, from) in [("Setup1", None), ("Setup2", Some("Setup1")), ("Setup3", Some("Setup2"))] {
            let cmd = CreateSetup::new(&st.world, Some(name), from).expect(name);
            run(&mut st, cmd);
        }
        for name in ["Setup2", "Setup3"] {
            let cmd = SetSetupStockSource::new(&st.world, name, StockSource::FromPrevious).expect(name);
            run(&mut st, cmd);
        }
        // The copies of Setup2 and Setup3 stay 20 high, the block is 19.
        let first = ActivateSetup::new(&st.world, Some("Setup1")).expect("Setup1");
        run(&mut st, first);
        block(&mut st, 19.0);
        st
    };
    let ctx = Some("Setup3");
    let top = Height { reference: HeightReference::TopOfStock, offset: 0.0 };
    let mut params = operation::seed_params(OpType::Drill.ordinal());
    if let OpParams::Drill { top_z, .. } = &mut params {
        *top_z = top;
    }
    let readings = |st: &State| {
        let kept = crate::height_memo::height(&st.world, ctx, Some(&SrcRef::Stock), None, top).ok();
        let fresh = operation::resolve_height(&st.world, ctx, Some(&SrcRef::Stock), top);
        let note = crate::height_memo::unresolved_note(&st.world, ctx, Some(&SrcRef::Stock), &params);
        let missing = operation::resolve_params(&st.world, ctx, Some(&SrcRef::Stock), &params).is_err();
        ((kept, note.is_some()), (fresh, missing))
    };
    let mut wrong = Vec::new();
    for what in ["its own stock", "a 30-degree turn", "a lathe"] {
        let mut st = job();
        let (initial, before) = readings(&st);
        assert_eq!(before.0, Some(19.0), "{what}: initial stock");
        assert_eq!(initial, before, "{what}: initial reading");
        match what {
            "its own stock" => {
                let cmd = SetSetupStockSource::new(&st.world, "Setup2", StockSource::Own).expect(what);
                run(&mut st, cmd);
            }
            "a lathe" => {
                let cmd = SetSetupMachine::builtin(&st.world, "Setup2", "Lathe").expect(what);
                run(&mut st, cmd);
            }
            _ => {
                let cmd = SetSetupRelative::link(&st.world, "Setup2", "Setup1", [30.0, 0.0, 0.0]).expect(what);
                run(&mut st, cmd);
            }
        }
        let (kept, fresh) = readings(&st);
        eprintln!("{what}: before {before:?}, fresh {fresh:?}, kept {kept:?} (height, unresolved)");
        // A setup may support tilted carries. In that case the two turns
        // cancel and the original height is still correct.
        if what != "a 30-degree turn" {
            assert_ne!(fresh.0, before.0, "{what}: test did not change the stock height");
        }
        if kept != fresh {
            wrong.push(format!("{what}: kept {kept:?}, expected {fresh:?}"));
        }
        assert!(st.history.undo(&st.world));
        assert_eq!(readings(&st), (before, before), "{what}: undo");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
