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
use camcraft_app::setup_start_holes::StartHole;

use super::*;

/// The shell with a wire machine, a part, a wire and a new Wire Contour
/// that cuts the part, on `side`; the setup's start holes are `holes` (given
/// as shares of the part's box: 0.5, 0.5 is its middle).
fn wire_on(side: WireSide, holes: &[(f64, f64)]) -> (Harness<'static, ShellUi>, Vec<[f64; 2]>) {
    use super::super::setup_home_wire::wire_home;
    use super::super::setup_home_wire_acts::{around, import};
    // A new document on the built-in wire machine, with a declared setup,
    // a part and a plate around it (the wire Setup home's own harness).
    let mut h = wire_home(Vec2::new(1366.0, 1400.0));
    import(&mut h, "testdata/models/filleted_block.step");
    around(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: "EDM-W025".into(), tool: camcraft_app::wire_tools::wire_tool(0.25) });
    h.state_mut().state.drain_actions();
    h.run_steps(2);
    let st = &mut h.state_mut().state;
    let setup = camcraft_app::setup::active(&st.world).expect("the wire setup");
    let b = camcraft_app::setup_align::part_aabb_in(&st.world, Some(&setup)).expect("the part");
    let at: Vec<[f64; 2]> = holes.iter().map(|(sx, sy)| [b.min.x + sx * (b.max.x - b.min.x), b.min.y + sy * (b.max.y - b.min.y)]).collect();
    // Holes set by hand: a tie must name a real drilling (slice 50).
    let stated: Vec<StartHole> = at.iter().map(|a| StartHole { at: *a, made_by: None, legacy: false }).collect();
    if !stated.is_empty() {
        let cmd = SetStartHoles::new(&st.world, &setup, stated).expect("the holes");
        st.execute_edit(cmd);
    }
    let w = &st.world;
    let part = camcraft_app::model::named_entities(w).into_iter().find(|(_, e)| camcraft_app::model::is_model(w, e)).map(|(n, _)| n).expect("the part's name");
    let kind = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Wire Contour").expect("the kind exists");
    crate::actions::add_operation(st, kind);
    st.drain_actions();
    h.run_steps(3);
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

/// The words of the Start fields: "Start X", "Start hole X", in from outside
/// the stock, threaded at a hole.
fn start_words(h: &Harness<'static, ShellUi>) -> (bool, bool, bool, bool) {
    let field = |x: &str, y: &str| [x, y].iter().all(|l| h.query_by_role_and_label(Role::SpinButton, l).is_some());
    let line = |l: &str| h.query_by_label(l).is_some();
    (
        field("Start X", "Start Y"),
        field("Start hole X", "Start hole Y"),
        line("the wire comes in from outside the stock"),
        line("the wire is threaded at this start hole"),
    )
}

#[test]
fn a_die_takes_the_one_start_hole_inside_and_names_it() {
    let (h, at) = wire_on(WireSide::Die, &[(0.5, 0.5), (1.5, 0.5)]);
    assert_eq!(start(&h), at.first().copied(), "the die threads at the hole in its slug: {}", h.state().state.status);
    assert!(h.query_by_label_contains("start hole 1").is_some(), "the Start row names the hole");
}

#[test]
fn a_punch_takes_the_one_start_hole_outside() {
    let (h, at) = wire_on(WireSide::Punch, &[(0.5, 0.5), (1.5, 0.5)]);
    assert_eq!(start(&h), at.get(1).copied(), "the punch threads outside its profile");
    assert!(h.query_by_label_contains("start hole 2").is_some(), "an untied hole is named by its number");
    assert_eq!(start_words(&h), (false, true, false, true), "a real hole keeps its words");
}

#[test]
fn several_holes_ask_with_a_list_and_a_choice_takes_one() {
    let (mut h, at) = wire_on(WireSide::Die, &[(0.4, 0.5), (0.6, 0.5)]);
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
    let (h, _) = wire_on(WireSide::Die, &[(1.5, 0.5)]);
    assert_eq!(start(&h), None);
    assert!(h.query_by_label_contains("no start hole of").is_some(), "the page says what is missing");
}

#[test]
fn hold_with_tabs_states_one_tab_its_width_its_condition_and_a_place() {
    let (mut h, _) = wire_on(WireSide::Die, &[(0.5, 0.5)]);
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

/// Flow slice 52g: a punch with no start hole outside it starts from the
/// stock's edge (threaded in the air, kerf and margin out), and says so.
#[test]
fn a_punch_without_a_hole_starts_from_the_stock_edge() {
    let (h, _) = wire_on(WireSide::Punch, &[(0.5, 0.5)]);
    let at = start(&h).expect("a start from the stock's edge");
    let w = &h.state().state.world;
    let setup = camcraft_app::setup::active(w);
    assert!(camcraft_app::operation::wire_defaults::outside_stock(w, setup.as_deref(), at), "outside the stock: {at:?}");
    // Flow slice 52h: the source stands whole on its own line under the row,
    // and no word of the row speaks of a hole.
    let source = h.query_by_label("= from the stock's edge").expect("where it comes from").rect();
    let button = h.query_all_by_role_and_label(Role::Button, "Automatic").next().expect("the button").rect();
    assert!(source.top() >= button.bottom() - 1.0, "under the button, not beside it: {source:?} {button:?}");
    assert_eq!(start_words(&h), (true, false, true, false));
}

fn tabs_of(h: &Harness<'static, ShellUi>) -> (Option<u32>, usize) {
    draft(h).tabs.as_ref().map_or((None, 0), |t| (t.count, t.at.len()))
}

/// Walk f12: with stated places the count IS their number - Add raises it,
/// Remove lowers it, a typed count up adds automatic places along the
/// profile, a typed count down drops the last places; Apply is one undo
/// step.
#[test]
fn the_tab_count_follows_the_places() {
    let (mut h, _) = wire_on(WireSide::Die, &[(0.5, 0.5)]);
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_TABS;
    h.run_steps(3);
    let press = |h: &mut Harness<'static, ShellUi>, label: &str| {
        h.get_by_label(label).scroll_to_me();
        h.run_steps(2);
        h.get_by_label(label).click();
        h.run_steps(3);
    };
    press(&mut h, "Hold with tabs");
    assert_eq!(tabs_of(&h), (Some(1), 1), "one tab, one place");
    press(&mut h, "Add tab position");
    assert_eq!(tabs_of(&h), (Some(2), 2), "Add raises the count");
    press(&mut h, "Remove tab position 2");
    assert_eq!(tabs_of(&h), (Some(1), 1), "Remove lowers it");
    crate::egui_app::grammar_test_util::type_into(&mut h, "Tab count", "3");
    assert_eq!(tabs_of(&h), (Some(3), 3), "a typed count up adds places along the profile");
    crate::egui_app::grammar_test_util::type_into(&mut h, "Tab count", "2");
    assert_eq!(tabs_of(&h), (Some(2), 2), "a typed count down drops the last place");
    let done = h.state().state.history.done_len();
    press(&mut h, "Apply");
    h.state_mut().state.drain_actions();
    h.run_steps(2);
    assert_eq!(h.state().state.history.done_len(), done + 1, "one undo step: {}", *h.state().state.status);
}

/// S2 of the final review: drawing the page never writes a start. A die
/// saved with no start keeps none when a hole is added to the setup later
/// and Geometry is drawn again.
#[test]
fn a_later_hole_is_not_written_by_drawing() {
    let (mut h, _) = wire_on(WireSide::Die, &[]);
    assert_eq!(start(&h), None);
    h.get_by_label("Apply").click();
    h.run_steps(2);
    h.state_mut().state.drain_actions();
    h.run_steps(2);
    let st = &mut h.state_mut().state;
    let setup = camcraft_app::setup::active(&st.world).expect("the wire setup");
    let b = camcraft_app::setup_align::part_aabb_in(&st.world, Some(&setup)).expect("the part");
    let mid = [(b.min.x + b.max.x) * 0.5, (b.min.y + b.max.y) * 0.5];
    let cmd = SetStartHoles::new(&st.world, &setup, vec![StartHole { at: mid, made_by: None, legacy: false }]).expect("the hole");
    st.execute_edit(cmd);
    h.run_steps(4);
    assert_eq!(start(&h), None, "a hole added later is chosen, never taken by a redraw");
}

/// S2: a cleared start stays clear while the page is drawn.
#[test]
fn a_cleared_start_stays_clear() {
    let (mut h, _) = wire_on(WireSide::Die, &[(0.5, 0.5)]);
    assert!(start(&h).is_some(), "the profile pick takes the one hole");
    h.query_all_by_role_and_label(Role::Button, "Automatic").next().expect("the button").click();
    h.run_steps(4);
    assert_eq!(start(&h), None, "the user's clear stands");
}

/// The Review row of a start in solid steel stands in the kept rows of the
/// Issues card: a start hole set there takes it away, undo brings it back.
#[test]
fn the_row_of_a_start_in_solid_steel_goes_with_its_cause() {
    use crate::egui_app::issues_card::rows::collect;
    let (mut h, at) = wire_on(WireSide::Punch, &[(1.02, 0.5)]);
    let st = &mut h.state_mut().state;
    assert!(st.apply_open_page("the test"), "{}", *st.status);
    st.drain_actions();
    let setup = camcraft_app::setup::active(&st.world).expect("the wire setup");
    let name = st.op_ui.name.clone();
    st.execute_edit(camcraft_app::commands::GenerateOperation::new(&st.world, &name).expect("generates"));
    let asks = |st: &crate::state::State| collect(st).iter().filter(|r| r.cause.contains("no start hole is known")).count();
    assert_eq!(asks(st), 0, "the hole is known: {:?}", collect(st).iter().map(|r| r.cause.clone()).collect::<Vec<_>>());
    st.history.execute(&st.world, SetStartHoles::new(&st.world, &setup, Vec::new()).expect("no holes"));
    assert_eq!(asks(st), 1, "{:?}", collect(st).iter().map(|r| r.cause.clone()).collect::<Vec<_>>());
    let known = vec![StartHole { at: at[0], made_by: None, legacy: false }];
    st.history.execute(&st.world, SetStartHoles::new(&st.world, &setup, known).expect("set by hand"));
    assert_eq!(asks(st), 0, "the hole is set: the row goes");
}
