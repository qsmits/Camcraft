//! Keyless drill chucks in the holder list and tool editor.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::tool_holder_picker.
//! Provenance: CamCraft owner workflow and our own AccessKit harness.

use super::super::tool_library_assembly::{holder, pick, reference};
use super::super::tool_library_editor::{click_window_button, open_in_window, show_section};
use super::super::tool_library_holder_form::{open_holders, set_filter};
use super::*;
use crate::egui_app::tool_library_dialog::{frame as footer, holder_form, holder_shelf, holder_view, model as preview};

const ENTRY: &str = "BT40 Keyless drill chuck 1-13 mm";
const DRILL: &str = "DR-0600";

fn dark_shell() -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::fresh());
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named("dark".to_owned()));
    h.run_steps(3);
    h
}

fn drill_editor() -> H {
    let mut h = dark_shell();
    rack(&mut h.state_mut().state, &[DRILL]);
    h.run_steps(2);
    open_in_window(&mut h, DRILL);
    show_section(&mut h, crate::state::ToolSection::Holder);
    h
}

#[test]
fn the_drill_chuck_is_searchable_and_has_a_dimensioned_card() {
    let mut h = dark_shell();
    open_holders(&mut h);
    for term in ["chuck", "drill chuck", "bt40 drill chuck 6"] {
        set_filter(&mut h, term);
        let view = h.state().state.tool_list.holders.view();
        assert!(view.groups.iter().flat_map(|g| &g.rows).any(|r| r.name == ENTRY), "missing {ENTRY} for {term}");
    }
    assert!(!has(&h, "BT40 ER32"));
    click_window_button(&mut h, ENTRY);
    assert!(has(&h, holder_view::SHIPPED));
    assert!(has(&h, "Keyless drill chuck"));
    assert!(has(&h, holder_view::DIMS));
    set_filter(&mut h, "bt40 drill chuck 14");
    assert!(library_window(&h).query_all_by_role_and_label(Role::Button, ENTRY).next().is_none());
}

#[test]
fn the_drill_chuck_is_offered_and_lands_in_one_step() {
    let mut h = drill_editor();
    let done = h.state().state.history.done_len();
    assert!(has(&h, "ER") && has(&h, "Drill chuck"));
    click_window_button(&mut h, "Drill chuck");
    assert_eq!(holder(&mut h).library.as_deref(), Some(ENTRY));
    let m = preview::last().expect("drill preview");
    assert_eq!(m.holder_name.as_deref(), Some(ENTRY));
    assert!(m.mesh.len() > m.bare.len(), "3D shows the holder");
    assert_eq!(reference(&h, DRILL), None);
    click_window_button(&mut h, footer::APPLY);
    assert_eq!(reference(&h, DRILL).map(|r| r.entry), Some(ENTRY.to_owned()), "{}", h.state().state.status);
    assert_eq!(h.state().state.history.done_len(), done + 1);
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, DRILL).expect("document drill");
    let body = camcraft_app::tool_body::body_of(&st.world, &e).expect("applied body");
    let checked = camcraft_app::tool_body::checked_bands(&m.tool, &body).expect("collision bands");
    assert_eq!(m.bands, checked, "the side view draws the checked outline");
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
    assert_eq!(reference(&h, DRILL), None);
}

#[test]
fn the_drill_chuck_offer_tracks_the_shank_and_warns_if_picked_for_a_mill() {
    let mut drill = drill_editor();
    for (d, offered) in [(16.1, false), (16.0, true), (0.25, false), (0.3, true)] {
        super::super::tool_library_editor::draft(&mut drill).shank_d = d;
        drill.run_steps(3);
        assert_eq!(has(&drill, "Drill chuck"), offered, "shank {d}");
    }
    let mut mill = super::super::tool_library_assembly::tall_window("EM-0600-4FL");
    assert!(!has(&mill, "Drill chuck"));
    pick(&mut mill, ENTRY);
    assert!(has(&mill, "a drill chuck does not hold side load"));
    click_window_button(&mut mill, footer::APPLY);
    assert!(reference(&mill, "EM-0600-4FL").is_some(), "{}", mill.state().state.status);
}

#[test]
fn a_new_drill_chuck_is_found_by_kind_under_its_own_name() {
    let mut h = Harness::builder().with_size(Vec2::new(1600.0, 1400.0)).build_ui_state(frame, ShellUi::fresh());
    h.run_steps(3);
    open_holders(&mut h);
    click_window_button(&mut h, holder_shelf::NEW_HOLDER);
    let done = h.state().state.history.done_len();
    h.get_by_role_and_label(Role::ComboBox, holder_form::CLAMP).click();
    h.run_steps(2);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("Keyless drill chuck")).click();
    h.run_steps(3);
    for label in ["Chuck size", holder_form::FROM, holder_form::TO, holder_form::GAUGE] {
        assert!(has(&h, label), "missing {label}");
    }
    h.get_by_role_and_label(Role::ComboBox, "Chuck size").click();
    h.run_steps(2);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("1–16 mm")).click();
    h.run_steps(3);
    super::super::tool_library_holder_form::draft(&mut h, |d| {
        assert_eq!(d.shape.expect("chuck").clamps(), (1.0, 16.0));
        d.name = "Shop spindle 9".into();
    });
    click_window_button(&mut h, footer::APPLY);
    assert_eq!(h.state().state.history.done_len(), done + 1, "{}", h.state().state.status);
    click_window_button(&mut h, footer::BACK);
    set_filter(&mut h, "shop drill chuck 15");
    assert!(has(&h, "Shop spindle 9"));
}
