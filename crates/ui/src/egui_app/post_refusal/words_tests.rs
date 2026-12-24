//! Each place of the window that shows a refusal, over each form that the gate and
//! the engine give it: none has the words of the gate or the engine.
//! Provenance: our own tests over our own refusal text.

use std::path::PathBuf;

use camcraft_app::post::engine::extension_of;
use camcraft_app::post_refusal_groups::warning_list;
use camcraft_app::posting::Refusal;

use super::shop_text;
use crate::egui_app::issues_card::rows;
use crate::egui_app::post_refusal::PostRefusal;
use crate::state::State;

const SAID: &str = "machine LinuxCNC 3-axis does not state its safe Z retract; set the post option Retract to G28, G30 or None";

/// (the raw text, the words that must stay).
fn forms() -> Vec<(String, Vec<&'static str>)> {
    let mark = |s: &str| format!("[script message] {s}");
    let many: Vec<String> = (0..400).map(|i| mark(&format!("Drill{}: rapid move {i} travels through stock", i % 7))).collect();
    let script = "function refuse(why) {\n  throw new Error(why);\n}\nfunction check() {\n  refuse(\"one preset for each file\");\n}\ncheck();\n";
    let stack = extension_of(script).expect_err("the script refuses").shown();
    assert!(stack.contains("script message") || stack.contains("post script: "), "the engine adds its own words: {stack}");
    let grouped = warning_list(&many);
    assert!(grouped.contains(" group(s)"), "a long list is in groups: {grouped}");
    vec![
        (format!("post blocked - {}", warning_list(&[mark(SAID)])), vec![SAID]),
        (format!("post blocked - Setup2: {}", warning_list(&[mark(SAID), "Face1: a gouge".into()])), vec!["Setup2: ", SAID, "Face1: a gouge"]),
        (format!("post blocked - {}", warning_list(&[mark("a"), "b".into()]) + " - or choose another post"), vec!["a; b - or choose another post"]),
        (format!("post blocked - {grouped}"), vec!["Drill1: "]),
        ("post blocked - Contour1: the path is stale; Drill1: no path".into(), vec!["Contour1: the path is stale; Drill1: no path"]),
        (format!("post engine: {stack}"), vec!["one preset for each file"]),
        ("Agie Wire EDM post blocked - Punch1: wire slug: the tabs do not hold it".into(), vec!["Punch1: wire slug"]),
        ("setup 'Setup1' has no machine".into(), vec!["setup 'Setup1' has no machine"]),
    ]
}

fn clean(place: &str, raw: &str, shown: &str, keep: &[&str]) {
    for word in ["script message", "post blocked", "warning(s): ", "preview_post", ".cps:", "    at "] {
        assert!(!shown.contains(word), "{place} shows {word:?}: {shown}\nraw: {raw}");
    }
    for k in keep {
        assert!(shown.contains(k), "{place} lost {k:?}: {shown}\nraw: {raw}");
    }
}

#[test]
fn no_place_shows_the_words_of_the_gate_or_the_engine() {
    for (raw, keep) in forms() {
        clean("the function", &raw, &shop_text(&raw), &keep);
        let mut state = State::new();
        state.post_refusal = Some(PostRefusal::new(&state, PathBuf::from("part.nc"), Refusal::from(raw.clone())));
        let refusal = state.post_refusal.as_ref().expect("kept");
        assert_eq!(refusal.reason, raw, "the raw text is kept");
        clean("Details", &raw, &refusal.shown(), &keep);
        let toast = refusal.toast_text(state.doc_version);
        clean("the toast", &raw, &toast, &[]);
        let row = rows::collect(&state).into_iter().find(|r| r.fix == rows::Fix::ShowRefusal).expect("the Issues row");
        clean("the Issues card", &raw, &row.cause, &keep);
        clean("the title of the Issues row", &raw, &row.title(), &[]);
        state.post_refusal = None;
        state.warn_post(&raw);
        let rows = rows::collect(&state);
        assert!(!rows.is_empty(), "a post warning is a row");
        for r in rows {
            clean("the row of a warning", &raw, &r.cause, &[]);
        }
        clean("the status line", &raw, &state.status, &[]);
    }
}

#[test]
fn a_number_in_front_of_other_words_stays() {
    for s in ["Setup2 has 3 warning(s)", "12 warnings", "and 3 more group(s) with 12 warning(s)"] {
        assert_eq!(shop_text(s), s);
    }
}
