//! The one speed field of the operation page through each way in and out of it: typed with
//! Enter, with Tab and with the caret still in it, Apply, Close, another operation, undo and
//! redo, another tool, another material, rpm and surface speed, millimetres and inches, and
//! back to automatic. After each step four things hold: no tool has other numbers, the other
//! operation on the same tool is as it was, the field shows the number that the program
//! commands, and a typed number is still the user's.
//! Gate map: covers ui::egui_app::spindle_row and ui::op_draft_tool.
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, SetStockMaterial, SetUnits};
use camcraft_app::operation::origins::typed_rpm;
use camcraft_app::operation::{KindInfo, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::units::Unit;

use super::super::super::{op_tabs::SEC_FEEDS, spindle_row};
use super::*;

type H = Harness<'static, ShellUi>;

/// Two operations of `kind` on one tool, and a second tool of the same kind and another size.
fn pair(kind: &str, tools: [&str; 2]) -> H {
    let mut h = shell_harness();
    h.run();
    let st = &mut h.state_mut().state;
    let src = model::find_by_name(&st.world, "Contour1").and_then(|e| model::operation_of(&st.world, &e)).expect("op").src;
    let k = KindInfo::ALL.iter().position(|i| i.label == kind).expect("kind");
    st.history.execute(&st.world, SetStockMaterial::new(&st.world, Some(WorkMaterial::MildSteel)).expect("steel"));
    let mut its = None;
    for name in tools {
        let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        let row = CuttingRow::plain(Some(WorkMaterial::MildSteel), 1500.0, 120.0);
        let t = Tool { cutting: vec![row], ..t };
        its.get_or_insert_with(|| t.clone());
        st.history.execute(&st.world, AddTool::new(&st.world, format!("{name} own").as_str(), t).expect("tool"));
    }
    let its = its.expect("a tool");
    for name in ["A", "B"] {
        let mut p = seed_params(k);
        seed_for_tool(&st.world, &mut p, &its);
        let op = CreateOperation::new(&st.world, name, format!("{} own", tools[0]).as_str(), src.clone(), p).expect("operation");
        st.history.execute(&st.world, op);
    }
    st.doc_version += 1;
    show(&mut h, "A");
    h
}

fn show(h: &mut H, name: &str) {
    let st = &mut h.state_mut().state;
    crate::actions::target(st, UiTarget::Operation(name.into()));
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    st.op_tab = SEC_FEEDS;
    st.op_groups.show_only(st.op_ui.params.kind(), SEC_FEEDS);
    h.run_steps(3);
}

fn op(h: &H, name: &str) -> Operation {
    live_op(h, name)
}

/// The numbers of an operation that a program is made from.
fn numbers(op: &Operation) -> (String, Option<f64>, String) {
    (op.tool.clone(), op.spindle_rpm, format!("{:?}", op.params))
}

fn tools(h: &H) -> Vec<(String, Tool)> {
    let w = &h.state().state.world;
    model::named_entities(w).into_iter().filter_map(|(n, e)| model::tool_of(w, &e).map(|t| (n, t))).collect()
}

/// The page of A as an operation, and what its field shows.
fn drafted(h: &H) -> Operation {
    let st = &h.state().state;
    st.drafted_operation("A", op(h, "A"))
}

fn the_field_shows_what_posts(h: &H, at: &str) {
    let st = &h.state().state;
    let page = drafted(h);
    let tool = live_tool(h, &page.tool);
    let rpm = camcraft_app::posting::posted_rpm_in(&st.world, &page, &tool);
    let field = h.get_by_role_and_label(Role::SpinButton, SPINDLE).value().unwrap_or_default();
    let shown: f64 = field.split_whitespace().next().and_then(|t| t.parse().ok()).unwrap_or(f64::NAN);
    let vc = spindle_row::surface_speed(rpm, tool.diameter, st.units());
    let want = if st.spindle_as_vc { vc } else { rpm };
    let least = if st.spindle_as_vc { 0.051 } else { 0.51 };
    assert!((shown - want).abs() <= least, "{at}: the field shows {field}, the program has {want}");
    let beside = if st.spindle_as_vc { format!("S {rpm:.0}") } else { format!("Vc {vc:.0}") };
    assert!(h.query_by_label(&beside).is_some(), "{at}: no '{beside}' beside {field}");
    if !st.has_page_edits() {
        assert_eq!(numbers(&page), numbers(&op(h, "A")), "{at}: the page without an edit is the document");
    }
}

#[derive(Clone, Copy, Debug)]
enum Door {
    Enter(&'static str),
    Tab(&'static str),
    /// The caret stays in the field: the next door finds a number that is not in the draft.
    Caret(&'static str),
    Apply,
    Close,
    Other,
    Undo,
    Redo,
    Tool(usize),
    Material(WorkMaterial),
    Vc(bool),
    Units(Unit),
    Back,
}

/// The number that the user typed, as rpm on the diameter that he typed it at.
#[derive(Clone, Copy, Debug)]
struct His {
    rpm: f64,
    diameter: f64,
}

fn typed_text(h: &mut H, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, SPINDLE).scroll_to_me();
    h.run_steps(2);
    let f = h.get_by_role_and_label(Role::SpinButton, SPINDLE);
    f.focus();
    f.type_text(text);
    h.run_steps(2);
}

/// Do `door`; gives the text that is typed, where it is.
fn go(h: &mut H, door: Door, names: &[String; 2]) {
    let run = |h: &mut H, c: CommandKind| {
        h.state_mut().state.pending.push_back(c);
        h.run_steps(4);
    };
    let button = |h: &mut H, label: &str| {
        let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect();
        let found = h.query_all_by_role_and_label(Role::Button, label).find(|n| pane.contains_rect(n.rect())).map(|n| n.click_accesskit());
        assert!(found.is_some(), "no {label}");
        h.run_steps(8);
    };
    match door {
        Door::Enter(t) | Door::Tab(t) | Door::Caret(t) => {
            typed_text(h, t);
            match door {
                Door::Enter(_) => h.key_press(egui::Key::Enter),
                Door::Tab(_) => h.key_press(egui::Key::Tab),
                _ => {}
            }
            h.run_steps(3);
        }
        Door::Apply => button(h, "Apply"),
        Door::Close => {
            button(h, "Close");
            show(h, "A");
        }
        Door::Other => {
            show(h, "B");
            show(h, "A");
        }
        Door::Undo => run(h, CommandKind::Undo),
        Door::Redo => run(h, CommandKind::Redo),
        Door::Tool(i) => {
            h.state_mut().state.put_tool_in_draft(&names[i]);
            h.run_steps(3);
        }
        Door::Material(m) => run(h, CommandKind::SetStockMaterial(Some(m))),
        Door::Vc(on) => {
            h.state_mut().state.spindle_as_vc = on;
            h.run_steps(3);
        }
        Door::Units(u) => {
            let st = &mut h.state_mut().state;
            if let Ok(c) = SetUnits::new(&st.world, u) {
                st.history.execute(&st.world, c);
                st.doc_version += 1;
            }
            h.run_steps(3);
        }
        Door::Back => field_menu(h, spindle_row::BACK),
    }
}

/// The speed that `text` means in the field as it is now.
fn meant(h: &H, text: &str) -> His {
    let v: f64 = text.parse().expect("a number");
    let st = &h.state().state;
    let diameter = live_tool(h, &st.op_ui.tool).diameter;
    let rpm = if st.spindle_as_vc { spindle_row::rpm_for(v, diameter, st.units()).expect("a speed").floor() } else { v };
    His { rpm, diameter }
}

fn walk(h: &mut H, names: &[String; 2], doors: &[Door]) {
    let shipped = tools(h);
    let mut his: Option<His> = None;
    let mut other = numbers(&op(h, "B"));
    // What the document had after each number of undo steps, with what the user had typed.
    let mut stood: std::collections::BTreeMap<usize, (Operation, Operation, Option<His>)> = Default::default();
    for (i, door) in doors.iter().enumerate() {
        let at = format!("step {i}, {door:?} of {doors:?}");
        let page = drafted(h);
        let before = h.state().state.history.done_len();
        let edits = h.state().state.has_page_edits();
        stood.entry(before).or_insert_with(|| (op(h, "A"), op(h, "B"), if edits { None } else { his }));
        let next = match door {
            Door::Enter(t) | Door::Tab(t) | Door::Caret(t) => Some(meant(h, t)),
            Door::Back => None,
            _ => his,
        };
        go(h, *door, names);
        his = next;
        let now = h.state().state.history.done_len();
        if matches!(door, Door::Undo | Door::Redo) {
            if let Some((a, b, typed)) = stood.get(&now).filter(|_| !edits && now != before) {
                assert_eq!(numbers(&op(h, "A")), numbers(a), "{at}: undo and redo give the operation back");
                assert_eq!(numbers(&op(h, "B")), numbers(b), "{at}");
                his = *typed;
                other = numbers(b);
            }
        } else if matches!(door, Door::Material(_)) {
            other = numbers(&op(h, "B"));
        }
        assert_eq!(tools(h), shipped, "{at}: a tool has other numbers");
        assert_eq!(numbers(&op(h, "B")), other, "{at}: the other operation moved");
        assert_eq!(typed_rpm(&op(h, "B")), None, "{at}");
        if matches!(door, Door::Caret(_)) {
            continue;
        }
        the_field_shows_what_posts(h, &at);
        let (page, was) = (drafted(h), typed_rpm(&page));
        match his {
            None => assert_eq!(typed_rpm(&page), None, "{at}: a speed that nobody typed"),
            Some(his) => {
                let d = live_tool(h, &page.tool).diameter;
                // On another diameter the surface speed stays, in whole rpm and never faster
                // than it was typed.
                let want = if d == his.diameter { his.rpm } else { (his.rpm * his.diameter / d).floor().min(his.rpm) };
                let runs = typed_rpm(&page);
                // After an apply on another tool the number of that tool is the typed one.
                assert!(runs == Some(want) || (runs.is_some() && runs == was && d != his.diameter), "{at}: typed {his:?} on {d}: {runs:?}, want {want}");
            }
        }
    }
}

const MILLS: [&str; 2] = ["EM-1000-4FL", "EM-0600-4FL"];
const DRILLS: [&str; 2] = ["DR-1000", "DR-0600"];
const KINDS: [(&str, [&str; 2]); 4] = [("Face", MILLS), ("2D Contour", MILLS), ("2D Pocket", MILLS), ("Drill", DRILLS)];

fn own(tools: [&str; 2]) -> [String; 2] {
    tools.map(|t| format!("{t} own"))
}

/// Each way in, then each way out, and undone and redone: for the four kinds.
#[test]
fn a_typed_speed_through_each_door_changes_this_operation_alone() {
    let ins: [&[Door]; 5] = [
        &[Door::Enter("2345")],
        &[Door::Tab("2345")],
        &[Door::Caret("2345")],
        &[Door::Vc(true), Door::Enter("77")],
        &[Door::Units(Unit::Inches), Door::Vc(true), Door::Caret("210")],
    ];
    let outs = [Door::Apply, Door::Close, Door::Other];
    for (kind, tools) in KINDS {
        for way in ins {
            for out in outs {
                let mut doors = way.to_vec();
                doors.extend([out, Door::Undo, Door::Redo, Door::Material(WorkMaterial::Aluminium6061), Door::Back, Door::Apply, Door::Undo]);
                walk(&mut pair(kind, tools), &own(tools), &doors);
            }
        }
    }
}

/// Tools tried on the page, and a material that changes under it.
#[test]
fn a_typed_speed_stays_typed_with_other_tools_and_materials() {
    for (kind, tools) in KINDS {
        for doors in [
            [Door::Enter("2345"), Door::Tool(1), Door::Tool(0), Door::Material(WorkMaterial::Aluminium6061), Door::Apply, Door::Material(WorkMaterial::MildSteel)],
            [Door::Vc(true), Door::Enter("77"), Door::Tool(1), Door::Vc(false), Door::Tool(0), Door::Apply],
            [Door::Tool(1), Door::Enter("2345"), Door::Tool(0), Door::Tool(1), Door::Apply, Door::Other],
            [Door::Units(Unit::Inches), Door::Vc(true), Door::Enter("210"), Door::Units(Unit::Millimeters), Door::Tool(1), Door::Tool(0)],
        ] {
            walk(&mut pair(kind, tools), &own(tools), &doors);
        }
    }
}

/// Nobody typed a speed: the field follows the tool and the material, and stays automatic.
#[test]
fn an_automatic_speed_follows_and_the_field_shows_it() {
    for (kind, tools) in KINDS {
        let doors = [Door::Tool(1), Door::Tool(0), Door::Material(WorkMaterial::Aluminium6061), Door::Tool(1), Door::Apply, Door::Material(WorkMaterial::MildSteel), Door::Undo, Door::Undo, Door::Redo];
        walk(&mut pair(kind, tools), &own(tools), &doors);
    }
}

/// The number that stands there typed over itself is the user's: a slower row of the tool
/// for another material does not take it away.
#[test]
fn the_automatic_number_typed_over_itself_is_the_users() {
    for (kind, tools) in KINDS {
        walk(&mut pair(kind, tools), &own(tools), &[Door::Enter("1500"), Door::Apply, Door::Material(WorkMaterial::Aluminium6061), Door::Close]);
    }
}

/// What each kind lets the user do in its row: a tap has no field, and its speed stays that
/// of the tool; a speed from before is taken away with one click.
#[test]
fn a_tap_has_no_field_and_shows_the_way_to_its_tool() {
    let mut h = pair("Drill", ["TAP-M6", "TAP-M8"]);
    assert!(h.query_by_role_and_label(Role::SpinButton, SPINDLE).is_none());
    assert!(h.query_by_label("1500 rpm").is_some() && h.query_by_label_contains(", set on the tool").is_some());
    let mut drill = pair("Drill", DRILLS);
    go(&mut drill, Door::Enter("2345"), &own(DRILLS));
    let tap = catalog().into_iter().find(|(n, _)| *n == "TAP-M6").map(|(_, t)| t).expect("tap");
    let st = &mut drill.state_mut().state;
    st.history.execute(&st.world, AddTool::new(&st.world, "TAP", tap).expect("tap"));
    st.put_tool_in_draft("TAP");
    drill.run_steps(3);
    assert!(drill.state().state.op_ui.spindle_rpm.is_some());
    drill.get_by_label_contains(spindle_row::BACK).click_accesskit();
    drill.run_steps(3);
    assert_eq!(drill.state().state.op_ui.spindle_rpm, None, "Apply is free again");
    let link = format!("{} \u{203a}", spindle_row::TOOL);
    h.get_by_label(&link).click_accesskit();
    h.run_steps(4);
    assert!(matches!(&h.state().state.ui_target, UiTarget::Tool(t) if t == "TAP-M6 own"), "{:?}", h.state().state.ui_target);
}
