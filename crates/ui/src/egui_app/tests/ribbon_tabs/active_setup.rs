//! #8256: the ribbon tabs, the Operations menu, the command search and the
//! button gates speak of the machine of the ACTIVE setup, not of the first.
//! Gate map: covers ui::egui_app::panes::mode_tabs, ui::egui_app::panes::gates, ui::egui_app::panes::menu_bar, ui::egui_app::panes::app_bar_row, ui::egui_app::panes::ribbon_search, app::part_in_spindle.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use camcraft_app::machine::{Kind, kind_of_setup};
use camcraft_app::operation::{OpType, Section};
use egui::accesskit::Role;

use super::*;

type H = Harness<'static, ShellUi>;

/// A document whose Setup1 and Setup2 each mount their own machine, with
/// Setup1 active (#8256).
fn two_machines(first: &str, second: &str, tools: &[&str]) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    for k in [
        CommandKind::CreateSetup { name: None, datum_from: None },
        CommandKind::CreateSetup { name: None, datum_from: Some("Setup1".into()) },
        CommandKind::LoadBuiltinMachine(second.into()),
        CommandKind::ActivateSetup(Some("Setup1".into())),
        CommandKind::LoadBuiltinMachine(first.into()),
    ] {
        h.state_mut().state.pending.push_back(k);
        h.state_mut().state.drain_actions();
    }
    rack(&mut h.state_mut().state, tools);
    h.run_steps(3);
    let kind = |name: &str| kind_of_setup(&h.state().state.world, Some(name));
    let want = |m: &str| match m {
        "Lathe" => Kind::Lathe,
        "Sodick ALC400G" => Kind::WireEdm,
        _ => Kind::Mill,
    };
    assert_eq!((kind("Setup1"), kind("Setup2")), (want(first), want(second)), "the input state");
    h
}

/// Use the Browser to make the named setup active.
fn activate(h: &mut H, name: &str) {
    h.get_by_label(&format!("Browser: {name}")).click();
    h.run_steps(4);
    assert_eq!(camcraft_app::setup::active(&h.state().state.world).as_deref(), Some(name));
}

/// The row and Operations menu offer the kinds of `yes` here. Search
/// lists the other kinds with the machine they need (D30).
fn offers(h: &mut H, yes: Section, no: Section) {
    menus_on(h);
    let buttons = |h: &H, s: Section| h.query_all_by_role_and_label(Role::Button, s.label()).count();
    let shown = |h: &H, s| {
        let title = match s { Section::Mill2D => "2D", Section::Turning => "Turning", Section::WireEdm => "Wire EDM", _ => unreachable!() };
        titles(h).contains(&title)
    };
    assert!(shown(h, yes) && !shown(h, no), "the row offers {yes:?}, not {no:?}");
    for i in yes.kinds() {
        assert!(!panes::tip_of(Cmd::Create(i), &h.state().state).contains("do not drive"), "the tip of kind {i}");
    }
    let to_machine = |s: Section| s.kinds().into_iter().filter(|i| panes::gate_route(Cmd::Create(*i), &h.state().state) == Some(panes::GateRoute::Machine)).count();
    assert!(to_machine(yes) == 0 && to_machine(no) > 0, "a dark {no:?} button leads to the machine list, a {yes:?} one does not");
    for (s, elsewhere) in [(yes, false), (no, true)] {
        let all = s.kinds();
        let hits = panes::search_hits(&h.state().state, s.label());
        let mut found = false;
        for hit in hits.iter().filter(|x| x.field.is_none() && matches!(x.cmd, Cmd::Create(i) if all.contains(&i))) {
            found = true;
            assert_eq!(hit.path.starts_with("needs a "), elsewhere, "search {s:?}: {hit:?}");
            if elsewhere {
                let st = &mut h.state_mut().state;
                let before = (st.pending.len(), st.history.done_len());
                assert!(panes::search_run(st, hit));
                let prompt = st.machines_pane.elsewhere.take().expect("the search asks where to add it");
                assert_eq!(Cmd::Create(prompt.cargo.kind()), hit.cmd);
                assert_eq!((st.pending.len(), st.history.done_len()), before, "the search adds nothing");
            }
        }
        assert!(found, "search {s:?}");
    }
    for width in [1366.0, 420.0] {
        h.set_size(Vec2::new(width, 768.0));
        h.run_steps(4);
        let before = (buttons(h, yes), buttons(h, no));
        if width > 500.0 {
            h.get_by_role_and_label(Role::Button, "Operations menu").click();
            h.run_steps(3);
        } else {
            h.get_by_role_and_label(Role::Button, panes::MORE).click();
            h.run_steps(3);
            let row = h.query_all_by_role_and_label(Role::Button, "Operations").find(|n| n.rect().top() > 40.0);
            row.expect("Operations is behind More").click();
            h.run_steps(4);
        }
        assert_eq!((buttons(h, yes), buttons(h, no)), (before.0 + 1, before.1), "{width}: the menu lists {yes:?}, not {no:?}");
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
    }
    h.set_size(Vec2::new(1366.0, 768.0));
    h.run_steps(4);
}

/// Click a visible kind and return the setups of all operations of that kind.
fn create(h: &mut H, button: &str, ty: OpType) -> Vec<Option<String>> {
    h.get_by_role_and_label(Role::Button, button).click();
    h.run_steps(4);
    let world = &h.state().state.world;
    let ops = camcraft_app::setup::operation_order(world).into_iter().filter_map(|(_, e)| model::operation_of(world, &e));
    ops.filter(|op| op.params.kind() == ty).map(|op| op.setup).collect()
}

/// #8256: the window offers the kinds of the ACTIVE setup's machine, not of
/// the first setup's, and a click adds the operation to the active setup.
#[test]
fn a_wire_setup_after_a_mill_setup_offers_the_wire_kinds() {
    use Section::{Mill2D, WireEdm};
    let mut h = two_machines("VMC 3-axis", "Sodick ALC400G", &["EDM-W025"]);
    offers(&mut h, Mill2D, WireEdm);
    activate(&mut h, "Setup2");
    offers(&mut h, WireEdm, Mill2D);
    assert_eq!(create(&mut h, "Wire Contour", OpType::WireContour), [Some("Setup2".to_owned())], "{}", *h.state().state.status);
    activate(&mut h, "Setup1");
    offers(&mut h, Mill2D, WireEdm);
}

/// #8256, the reverse direction: a lathe in Setup1 and a mill in Setup2.
#[test]
fn a_mill_setup_after_a_lathe_setup_offers_the_mill_kinds() {
    use Section::{Mill2D, Turning};
    let mut h = two_machines("Lathe", "VMC 3-axis", &["TN-1600-0R8"]);
    offers(&mut h, Turning, Mill2D);
    activate(&mut h, "Setup2");
    offers(&mut h, Mill2D, Turning);
    assert_eq!(create(&mut h, "Pocket", OpType::Pocket), [Some("Setup2".to_owned())], "{}", *h.state().state.status);
    activate(&mut h, "Setup1");
    offers(&mut h, Turning, Mill2D);
}
