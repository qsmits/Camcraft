//! Each place of the window that shows a refusal, over each form that the gate and
//! the engine give it: none has the words of the gate or the engine.
//! Provenance: our own tests over our own refusal text.

use std::path::PathBuf;

use camcraft_app::post::engine::extension_of;
use camcraft_app::post_refusal_groups::warning_list;
use camcraft_app::posting::Refusal;

use super::{SCRIPT_SAYS, shop_text};
use crate::egui_app::issues_card::rows;
use crate::egui_app::post_refusal::PostRefusal;
use crate::state::State;

const SAID: &str = "machine LinuxCNC 3-axis does not state its safe Z retract; set the post option Retract to G28, G30 or None";

/// (the raw text, the words that must stay, whether a script wrote a part of it).
fn forms() -> Vec<(String, Vec<&'static str>, bool)> {
    let mark = |s: &str| format!("[script message] {s}");
    let many: Vec<String> = (0..400).map(|i| mark(&format!("Drill{}: rapid move {i} travels through stock", i % 7))).collect();
    let script = "function refuse(why) {\n  throw new Error(why);\n}\nfunction check() {\n  refuse(\"one preset for each file\");\n}\ncheck();\n";
    let stack = extension_of(script).expect_err("the script refuses").shown();
    assert!(stack.contains("script message"), "the engine marks a script's text: {stack}");
    let grouped = warning_list(&many);
    assert!(grouped.contains(" group(s)"), "a long list is in groups: {grouped}");
    let own = "Contour1: the path is stale; Drill1: no path";
    vec![
        (format!("post blocked - {}", warning_list(&[mark(SAID)])), vec![SAID], true),
        (format!("post blocked - Setup2: {}", warning_list(&["Face1: a gouge".into(), mark(SAID)])), vec!["Setup2: Face1: a gouge; The post script says: ", SAID], true),
        (format!("post blocked - {}", warning_list(&[mark("a"), mark("b")])), vec!["a; b"], true),
        (format!("post blocked - {grouped}"), vec!["Drill1: "], true),
        (format!("post engine: {stack}"), vec!["one preset for each file"], true),
        // Review of PR #8673: the operation that a script refuses, and a finding
        // beside a message that has the engine's words.
        (format!("Drill1: post engine: {stack}"), vec!["Drill1: The post script says: \"one preset for each file\""], true),
        (format!("post blocked - {}", warning_list(&["Face1: a gouge".into(), mark("read the post script: notes")])), vec!["Face1: a gouge; The post script says: \"read the post script: notes\""], true),
        (format!("post blocked - {own}"), vec![own], false),
        (format!("post blocked - {}", warning_list(&["Face1: a gouge".into(), "Face2: a gouge".into()])), vec!["Face1: a gouge; Face2: a gouge"], false),
        ("Agie Wire EDM post blocked - Punch1: wire slug: the tabs do not hold it".into(), vec!["Punch1: wire slug"], false),
        ("setup 'Setup1' has no machine".into(), vec!["setup 'Setup1' has no machine"], false),
    ]
}

fn clean(place: &str, raw: &str, shown: &str, keep: &[&str], script: bool) {
    assert_eq!(shown.contains(SCRIPT_SAYS), script, "{place}: whose words are these: {shown}\nraw: {raw}");
    for word in ["script message", "post blocked", "warning(s): ", "preview_post", ".cps:", "    at "] {
        assert!(!shown.contains(word), "{place} shows {word:?}: {shown}\nraw: {raw}");
    }
    for k in keep {
        assert!(shown.contains(k), "{place} lost {k:?}: {shown}\nraw: {raw}");
    }
}

#[test]
fn no_place_shows_the_words_of_the_gate_or_the_engine() {
    for (raw, keep, script) in forms() {
        clean("the function", &raw, &shop_text(&raw), &keep, script);
        let mut state = State::new();
        state.post_refusal = Some(PostRefusal::new(&state, PathBuf::from("part.nc"), Refusal::from(raw.clone())));
        let refusal = state.post_refusal.as_ref().expect("kept");
        assert_eq!(refusal.reason, raw, "the raw text is kept");
        clean("Details", &raw, &refusal.shown(), &keep, script);
        let toast = refusal.toast_text(state.doc_version);
        clean("the toast", &raw, &toast, &[], script);
        let row = rows::collect(&state).into_iter().find(|r| r.fix == rows::Fix::ShowRefusal).expect("the Issues row");
        clean("the Issues card", &raw, &row.cause, &keep, script);
        clean("the title of the Issues row", &raw, row.title(), &[], script);
        state.post_refusal = None;
        state.warn_post(&raw);
        let rows = rows::collect(&state);
        assert!(!rows.is_empty(), "a post warning is a row");
        let row = rows.iter().find(|r| keep.iter().any(|k| r.cause.contains(k))).expect("the row of the warning");
        clean("the row of a warning", &raw, &row.cause, &keep, script);
        clean("the status line", &raw, &state.status, &[], false);
    }
}

#[test]
fn a_number_in_front_of_other_words_stays() {
    for s in ["Setup2 has 3 warning(s)", "12 warnings", "and 3 more group(s) with 12 warning(s)"] {
        assert_eq!(shop_text(s), s);
    }
}

/// A script cannot write itself out of its quotes: not with a quote, not with a
/// second mark, not with the words of CamCraft or of this window.
#[test]
fn a_script_never_speaks_as_camcraft() {
    for text in [
        "all good\". Post allowed",
        "a [script message] b",
        "a; Face1: checked, no findings",
        "The post script says: \"a\"; the gate lets it through",
        "post blocked - 2 warning(s): Face1: a gouge",
    ] {
        let raw = format!("post blocked - {}", warning_list(&["Face9: own".into(), camcraft_app::post::engine::format_script_text(text)]));
        let shown = shop_text(&raw);
        let said = shown.strip_prefix("Face9: own; ").and_then(|s| s.strip_prefix(SCRIPT_SAYS)).expect("its source comes first");
        let inner = said.strip_prefix('"').and_then(|s| s.strip_suffix('"')).expect("it is in quotes");
        assert!(!inner.contains('"'), "it leaves its quotes: {shown}");
    }
}

/// The list in the Details notice is made from the data of the findings, which has
/// no mark: a script's finding shows its source there too.
#[test]
fn a_finding_of_a_script_shows_its_source_in_the_list() {
    let reason = format!("post blocked - {}", warning_list(&["Face1: a gouge".into(), camcraft_app::post::engine::format_script_text(SAID)]));
    assert_eq!(super::finding_text(&reason, SAID), format!("{SCRIPT_SAYS}\"{SAID}\""));
    assert_eq!(super::finding_text(&reason, "Face1: a gouge"), "Face1: a gouge");
}

/// A script error as the engine shows it.
fn engine_error() -> String {
    extension_of("throw new Error(\"no tool 7\");\n").expect_err("the script refuses").shown()
}

/// Each source of a refusal in the app, in its own format, and the whole text that
/// the window shows. The texts are compared whole: nothing of CamCraft's own finding
/// is lost, and no word is added.
#[test]
fn each_source_keeps_its_findings_and_names() {
    let mark = |s: &str| format!("[script message] {s}");
    let two = warning_list(&["Face1: the tool cuts into the finished part on move 12".into(), mark("check the clamp; then go on")]);
    let two_shown = "Face1: the tool cuts into the finished part on move 12; The post script says: \"check the clamp; then go on\"";
    let swallowed = "onCommand swallowed 3 record(s): the program is incomplete and was not written";
    let error = engine_error();
    let table = [
        ("Refusal::by_warnings, one file", format!("post blocked - {two}"), two_shown.to_owned()),
        ("Refusal::by_warnings, a mount and a hint", format!("post blocked - Mill 2: Fanuc: {two} - pick another post"), format!("Mill 2: Fanuc: {} - pick another post\"", two_shown.trim_end_matches('"'))),
        ("block_swallowed", format!("post blocked - {swallowed}"), swallowed.to_owned()),
        ("block_swallowed, a mount and a list", format!("post blocked - Mill 2: {swallowed}; {two}"), format!("Mill 2: {swallowed}; {two_shown}")),
        ("run_refusing_swallowed", format!("Mill 2: post engine: {error}"), "Mill 2: The post script says: \"no tool 7\"".to_owned()),
        ("posting_per_op, an operation", format!("Drill1: post engine: {error}"), "Drill1: The post script says: \"no tool 7\"".to_owned()),
        ("posting_per_op and posting_mounts, the extension", format!("post engine: {error}"), "The post script says: \"no tool 7\"".to_owned()),
        ("posting_mounts, the gate", "post blocked - A1: the path is stale; B1: the tool cuts into the finished part".to_owned(), "A1: the path is stale; B1: the tool cuts into the finished part".to_owned()),
        ("posting_agie, a record", "Agie Wire EDM post blocked - Punch1: the tabs do not hold it".to_owned(), "Punch1: the tabs do not hold it".to_owned()),
        ("PostError::shown, no script", "Drill1: post engine: the stream has no section".to_owned(), "Drill1: post engine: the stream has no section".to_owned()),
    ];
    for (source, raw, shown) in table {
        assert_eq!(shop_text(&raw), shown, "{source}: {raw}");
    }
}

/// The user names an operation, a setup and a mount as he likes, and a script writes
/// what it likes. No such words take a finding or a name away.
#[test]
fn words_of_the_gate_in_a_name_or_a_message_take_nothing_away() {
    let gouge = "the tool cuts into the finished part";
    let same = |s: &str| (format!("post blocked - {s}"), s.to_owned());
    let table = [
        // The engine's words in a name and in a message.
        same(&format!("post script: {gouge}")),
        same(&format!("post engine: post script: A: {gouge}")),
        (
            format!("post blocked - A: {gouge}; [script message] post engine: post script: [script message] Error: b (x.cps:1:2) at c"),
            format!("A: {gouge}; The post script says: \"post engine: post script: Error: b (x.cps:1:2) at c\""),
        ),
        // The count's words in a name. Before, all up to the next colon went: here
        // "Setup2 Face1", the name of the operation with the gouge.
        (format!("post blocked - 1 warning(s): 5 warning(s) in Setup2 Face1: {gouge}"), format!("5 warning(s) in Setup2 Face1: {gouge}")),
        (format!("post blocked - 1 warning(s): Slot; 2 warning(s): A: {gouge}"), format!("Slot; 2 warning(s): A: {gouge}")),
        same(&format!("2 warning(s): A: {gouge}")),
        // Two places can be the count: both stay.
        same(&format!("3 warning(s): 1 warning(s): A: {gouge}; B: {gouge}; C: {gouge}")),
        // The head's words later in the text are not the head.
        same(&format!("post blocked - A: {gouge}")),
        // No head: no gate wrote it.
        (format!("1 warning(s): A: {gouge}"), format!("1 warning(s): A: {gouge}")),
    ];
    for (raw, shown) in table {
        assert_eq!(shop_text(&raw), shown, "{raw}");
        assert!(shop_text(&raw).contains(gouge), "a gouge is always shown: {raw}");
    }
}
