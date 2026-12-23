//! Flow slice 52f: the owner's first Agie road, from a die-plate document
//! whose post was picked by hand (Fanuc) and whose machine states no
//! condition, as the owner had it: by click on the Setup home, take the post
//! that the machine names and choose CCB030; then Generate and Post. The
//! written job must equal the recorded die job.
//!
//! The document is made by the original die-plate example script (the Wire
//! Contour and its rim picks, which a click picks in the view); the clicks in
//! the view are not in this harness. Generate and the post folder are the
//! commands that the page's Generate and the Post window send; "Post..." is
//! clicked.
//! Gate map: covers ui::egui_app::agie_ask, ui::egui_app::pages_post, the post
//! dialog and state::State.
//! Provenance: our own synthetic die plate (examples/agie); no vendor material.

use egui::accesskit::Role;

use super::super::{CommandKind, Harness, Queryable, ShellUi, Vec2, frame};
use super::Fixture;
use crate::egui_app::agie_ask::{ASK, NOT_CHOSEN};
use crate::state::{SetupPage, UiTarget};
use camcraft_app::{post::options::OptionValue, posting::agie, schema::PostRef};
use std::path::Path;
use std::{fs, time::{SystemTime, UNIX_EPOCH}};

type H = Harness<'static, ShellUi>;

/// The die-plate document: made with the example's condition (the op door
/// admits only a stated one), then a hand pick of Fanuc and the condition
/// taken out again. Opened on the Setup home, every group open.
fn die_document() -> (Fixture, H) {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("camcraft-agie-road-{}-{stamp}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let fixture = Fixture(dir);
    fs::create_dir(fixture.0.join("jobs")).unwrap();
    let project = fixture.0.join("die.camproj");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/agie");
    let script = fs::read_to_string(example.join("die-plate.camscript")).unwrap();
    let (operations, _) = script.split_once("cam.generate();").unwrap();
    let obj = serde_json::to_string(&example.join("die-plate.obj")).unwrap();
    let operations = operations.replace("\"examples/agie/die-plate.obj\"", &obj);
    let save_as = serde_json::to_string(&project).unwrap();
    let owner = "cam.call(\"select_post\", {post: \"Fanuc\"});\ncam.call(\"edit_machine\", {patch: {edm: {conditions: null}}});";
    let result = camcraft_app::script::run(&format!("{operations}\n{owner}\ncam.save({save_as});"));
    assert!(result.ok && result.errors.is_empty(), "{:?}", result.errors);

    let mut shell = ShellUi::blank();
    let st = &mut shell.state;
    st.pending.push_back(CommandKind::OpenProjectFile(project.clone()));
    st.settle();
    assert_eq!(st.project_path.as_ref(), Some(&project), "{}", st.status);
    st.setup_groups.all = true;
    crate::actions::target(st, UiTarget::SetupNode(String::new(), SetupPage::Settings));
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 1600.0)).with_pixels_per_point(1.0).build_ui_state(frame, shell);
    h.run_steps(4);
    (fixture, h)
}

#[test]
fn the_die_plate_posts_on_the_agie_by_click_and_matches_the_recorded_job() {
    let (fixture, mut h) = die_document();
    let post = camcraft_app::posting::post_of(&h.state().state.world);
    assert_eq!(post, PostRef::Named("Fanuc".into()), "the hand pick of the owner's document");
    assert!(!h.query_all_by_label(ASK).any(|_| true), "no quality is asked for on a milling post");
    let line = format!("the machine names {} as its post; switch to it?", agie::POST);
    h.get_by_label(&line);

    // Take the offered post, then choose the quality: both by click.
    // The button's own click action (accesskit), as in `ask`.
    h.get_by_label("Switch post").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Switch post").click_accesskit();
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    assert_eq!(camcraft_app::posting::post_of(&h.state().state.world), PostRef::Named(agie::POST.into()), "{}", *h.state().state.status);
    h.get_by_label(ASK);
    // The dropdown, then its entry, by their click actions (accesskit), as
    // "Switch post" above.
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(NOT_CHOSEN)).scroll_to_me();
    h.run_steps(2);
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(NOT_CHOSEN)).click_accesskit();
    h.run_steps(2);
    let words = agie::quality_words(agie::Quality::Ccb030);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(words.as_str())).click_accesskit();
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    let m = camcraft_app::machine::of(&h.state().state.world).1.and_then(|m| m.edm).map(|e| e.conditions).unwrap_or_default();
    assert_eq!(m, [agie::condition_for(agie::Quality::Ccb030)], "{}", *h.state().state.status);

    // Generate, the separation and the job folder: the commands of Generate
    // and the Post window; then the dialog's "Post..." by click.
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::GenerateOperation("Die1".into()));
    st.settle();
    st.pending.push_back(CommandKind::SetPostScriptOptions {
        setup: st.post_options_target(),
        post: PostRef::Named(agie::POST.into()),
        overrides: [("separationLengthMm".into(), OptionValue::Float(1.0))].into(),
    });
    st.post_last_dir = Some(fixture.0.join("jobs"));
    st.post_last_name = Some("DIE20".into());
    st.pending.push_back(CommandKind::PostProgramDialog);
    h.run();
    h.get_by_role_and_label(Role::Button, "Post\u{2026}").click();
    h.run_steps(3);
    let job = fixture.0.join("jobs/DIE20");
    let status = h.state().state.status.to_string();
    assert_eq!(fs::read_dir(&job).map(|d| d.count()).unwrap_or(0), 3, "{status}");
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../post/tests/golden/agie-setup/DIE20.SBL");
    assert_eq!(fs::read_to_string(job.join("DIE20.SBL")).unwrap(), fs::read_to_string(golden).unwrap(), "the recorded die setup");
    // The ISO pins of the app's die test (`agie_native/die.rs`).
    let iso = fs::read_to_string(job.join("DIE20.ISO")).unwrap();
    assert!(iso.contains("N0001 G00 X-12.50000 Y0.00000 ;\r\nN0002 G01 X-12.50000 Y-6.00000 ;"), "{iso}");
    assert!(iso.contains("G01 X12.50000 Y6.00000"));
    assert!(iso.ends_with("N0040 G01 X-12.50000 Y0.00000 ;\r\nN0041 M02 ;\r\n"));
    let sbr = fs::read_to_string(job.join("DIE20.SBR")).unwrap();
    assert!(sbr.contains("DIE20.ISO"), "the import reference names the contour: {sbr}");
    // The whole job against the recorded die job: the example script run to
    // its end (as `agie_native/die.rs` runs it), byte for byte, each file.
    let recorded = recorded_die_job(&fixture);
    for file in ["DIE20.ISO", "DIE20.SBR", "DIE20.SBL"] {
        let (clicked, scripted) = (fs::read_to_string(job.join(file)).unwrap(), fs::read_to_string(recorded.join(file)).unwrap());
        assert_eq!(clicked, scripted, "{file}: the click road and the example script differ");
    }
}

/// The job that the original die-plate example writes, run to its post, in
/// its own folder of the fixture.
fn recorded_die_job(fixture: &Fixture) -> std::path::PathBuf {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/agie");
    let script = fs::read_to_string(example.join("die-plate.camscript")).unwrap();
    let obj = serde_json::to_string(&example.join("die-plate.obj")).unwrap();
    let parent = fixture.0.join("script");
    fs::create_dir(&parent).unwrap();
    let to = serde_json::to_string(&parent.join("DIE20")).unwrap();
    let script = script.replace("\"examples/agie/die-plate.obj\"", &obj).replace("to: \"DIE20\"", &format!("to: {to}"));
    let result = camcraft_app::script::run(&script);
    assert!(result.ok && result.errors.is_empty(), "{:?}", result.errors);
    parent.join("DIE20")
}
