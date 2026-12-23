//! Flow slice 52d: a Wire Contour takes its start hole and its first tabs
//! from the setup, through the real shell. A die takes the one start hole
//! inside its profile and names it; a punch the one outside; none or
//! several, and the Geometry group asks. "Hold with tabs" states one tab,
//! its width from the plate, the main cut's condition and a place.
//! Gate map: covers ui::egui_app::wire_page (start, tabs),
//! app::operation::wire_defaults.
//! Provenance: our own tests over the synthetic wire fixture; no vendor
//! material.

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::operation::{OpParams, WireContourOp, WireSide};
use camcraft_app::setup_start_holes::{HoleTie, StartHole};

use super::*;

const KIND: camcraft_app::operation::OpType = camcraft_app::operation::OpType::WireContour;

/// The shell with a wire machine, a wire and a new Wire Contour that cuts
/// the seeded part, on `side`; the setup's start holes are `holes` (given
/// as shares of the part's box: 0.5, 0.5 is its middle).
fn wire_on(side: WireSide, holes: &[(f64, f64, bool)]) -> (Harness<'static, ShellUi>, Vec<[f64; 2]>) {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 900.0)).with_pixels_per_point(1.0).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    mount(&mut h, wire_machine());
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: "EDM-W025".into(), tool: camcraft_app::wire_tools::wire_tool(0.25) });
    h.run_steps(2);
    let st = &mut h.state_mut().state;
    let setup = camcraft_app::setup::effective(&st.world, None).expect("the seeded setup");
    let b = camcraft_app::setup_align::part_aabb_in(&st.world, None).expect("the seeded part");
    let at: Vec<[f64; 2]> = holes.iter().map(|(sx, sy, _)| [b.min.x + sx * (b.max.x - b.min.x), b.min.y + sy * (b.max.y - b.min.y)]).collect();
    let stated: Vec<StartHole> = at
        .iter()
        .zip(holes)
        .map(|(a, (_, _, tied))| StartHole { at: *a, made_by: tied.then(|| HoleTie { op: "Drill1".into(), at: *a }) })
        .collect();
    if !stated.is_empty() {
        let cmd = SetStartHoles::new(&st.world, &setup, stated).expect("the holes");
        st.history.execute(&st.world, cmd);
    }
    let kind = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Wire Contour").expect("the kind exists");
    crate::actions::add_operation(&mut h.state_mut().state, kind);
    h.run_steps(3);
    let part = camcraft_app::model::find_by_name(&h.state().state.world, "Block").map(|_| "Block").unwrap_or_default().to_owned();
    let st = &mut h.state_mut().state;
    st.op_ui.src_kind = 1;
    st.op_ui.src_name = part;
    if let OpParams::WireContour(w) = &mut st.op_ui.params {
        w.side = side;
    }
    st.op_tab = crate::egui_app::op_tabs::SEC_GEO;
    h.run_steps(4);
    (h, at)
}

fn draft<'a>(h: &'a Harness<'static, ShellUi>) -> &'a WireContourOp {
    let OpParams::WireContour(w) = &h.state().state.op_ui.params else { panic!("a wire draft") };
    w
}

fn start(h: &Harness<'static, ShellUi>) -> Option<[f64; 2]> {
    draft(h).picks.start.first().map(|p| [p.xy.x, p.xy.y])
}

#[test]
fn a_die_takes_the_one_start_hole_inside_and_names_it() {
    let (h, at) = wire_on(WireSide::Die, &[(0.5, 0.5, true), (1.5, 0.5, false)]);
    assert_eq!(start(&h), at.first().copied(), "the die threads at the hole in its slug: {}", h.state().state.status);
    assert!(h.query_by_label_contains("start hole 1, Drill1 of").is_some(), "the page names the hole and what drills it");
}

#[test]
fn a_punch_takes_the_one_start_hole_outside() {
    let (h, at) = wire_on(WireSide::Punch, &[(0.5, 0.5, false), (1.5, 0.5, false)]);
    assert_eq!(start(&h), at.get(1).copied(), "the punch threads outside its profile");
    assert!(h.query_by_label_contains("= start hole 2").is_some(), "an untied hole is named by its number");
}

#[test]
fn several_holes_ask_with_a_list_and_a_choice_takes_one() {
    let (mut h, at) = wire_on(WireSide::Die, &[(0.4, 0.5, false), (0.6, 0.5, false)]);
    assert_eq!(start(&h), None, "two holes in the slug: nothing is guessed");
    assert!(h.query_by_label_contains("choose the one to thread").is_some());
    h.get_by_role_and_label(Role::ComboBox, "Start hole").click();
    h.run_steps(3);
    h.query_all_by_label_contains("start hole 2 \u{b7}").last().expect("the second hole").click();
    h.run_steps(3);
    assert_eq!(start(&h), at.get(1).copied());
}

#[test]
fn no_hole_on_the_threading_side_asks() {
    let (h, _) = wire_on(WireSide::Die, &[(1.5, 0.5, false)]);
    assert_eq!(start(&h), None);
    assert!(h.query_by_label_contains("no start hole of").is_some(), "the page says what is missing");
}

#[test]
fn hold_with_tabs_states_one_tab_its_width_its_condition_and_a_place() {
    let (mut h, _) = wire_on(WireSide::Die, &[(0.5, 0.5, false)]);
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_TABS;
    h.run_steps(3);
    h.get_by_label("Hold with tabs").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Hold with tabs").click();
    h.run_steps(3);
    let w = draft(&h).clone();
    let tabs = w.tabs.clone().expect("tabs");
    assert_eq!(tabs.count, Some(1));
    assert_eq!(tabs.cutoff_condition, w.condition, "the cut-off rides the main cut's offset");
    assert_eq!(tabs.at.len(), 1, "a place on a long side: {tabs:?}");
    let width = tabs.width.expect("a width");
    assert!(width >= camcraft_app::operation::wire_defaults::TAB_WIDTH_MIN, "{width}");
    assert!(h.query_by_label_contains("thickness").is_some(), "the result line names the source of the width");
}
