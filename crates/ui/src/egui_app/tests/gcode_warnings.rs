//! #8720: the G-code window keeps what is true of the file that it shows.
//! Behaviour only: words, no positions or colours.
//! Gate map: covers ui::egui_app::gcode_view, ui::programs.
//! Provenance: our own tests over our own viewer; no HSMWorks material.

use super::*;

/// The file on the disk does not change with the document, so what its script
/// warned of stays with it: an edit takes the row of the Issues card away, not
/// the word on the shown file.
#[test]
fn a_posted_file_keeps_the_warnings_of_its_script_after_an_edit() {
    let mut h = shell_harness();
    super::post_refusal::make_the_seed_postable(&mut h);
    let st = &mut h.state_mut().state;
    let mut posted = camcraft_app::posting::refusal::post_setup_unwritten(&st.world).unwrap_or_else(|why| panic!("{why:?}"));
    posted.warnings = vec!["[script message] careful".to_owned()];
    posted.not_judged = None;
    let setups = st.program_setups();
    st.append_post_warnings(["[script message] careful"].into_iter());
    st.take_programs(vec![crate::programs::Written::new("careful.nc".into(), posted, setups)], true);
    st.post_view.as_mut().expect("the file is shown").open = true;
    h.run_steps(3);
    assert!(h.query_by_label("WARNING - see Issues").is_some(), "the header says the word");
    h.state_mut().state.pending.push_back(CommandKind::RenameOperation { name: "Contour1".into(), label: "Other".into() });
    h.run_steps(4);
    assert!(!h.state().state.post_warning_current(), "the row goes with the edit");
    assert!(h.query_by_label("WARNING - posted file").is_some(), "the shown file keeps its warning");
}
