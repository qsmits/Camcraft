//! #7037: the Post dialog's one verification line. Its verdict is the
//! post hold itself (`posting::post_hold`: the whole post that the dialog
//! runs, with nothing written), so the dialog never says "Ready" for a
//! program the post refuses, and a check that did not run never reads
//! "passed". The line shows the word and a count only. The reasons are
//! Issues card rows (#6006, #6146, #6176): `issue_row` gives the hold's own
//! text to the card. This module only reports: the hold decides alone.
//! One reading serves both tabs and the card. It is kept while the Checks
//! rows' key (`checks_cache::Key`), the document stamp and the dialog's
//! inputs stand, so a still frame runs no post (the frame-cost rule). The
//! hold runs on the post job after a settled edit (`post_job::hold`, #7054):
//! until it answers, the line says "checking", never "passed".
//! Provenance: our own code; no HSMWorks material involved.

use std::collections::BTreeMap;

use camcraft_app::post::options::OptionValue;
use camcraft_app::schema::{PostOptions, PostRef};
use camcraft_app::{model, program_entry};
use egui::{RichText, Ui};

use crate::egui_app::colorvision::text_inks;
use crate::egui_app::issues_card::checks_cache::Key;
use crate::egui_app::issues_card::rows::{Fix, IssueRow, Level, Say};
use crate::egui_app::post_dialog::PostDialogState;
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// What a press of Post would do with the program now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The hold runs on the job (#7054) and has not answered. Never a
    /// pass: no Ready, no reason row.
    Checking,
    /// The hold lets the program through and every check ran.
    Passed,
    /// The hold lets the program through, but `checks` checks did not
    /// run. "Did not run" is never "passed".
    Partial { checks: usize },
    /// Not judged: `ops` operations have no current toolpath.
    NotRun { ops: usize },
    /// Not judged: the dialog has changes that Post applies first.
    Unapplied,
    /// The hold refuses, with `problems` problems.
    Failed { problems: usize },
}

impl Verdict {
    /// The word of the line.
    pub(crate) fn word(&self) -> &'static str {
        match self {
            Verdict::Checking => "checking",
            Verdict::Passed => "passed",
            Verdict::Partial { .. } => "partial",
            Verdict::NotRun { .. } | Verdict::Unapplied => "not run",
            Verdict::Failed { .. } => "failed",
        }
    }

    /// Only a passed verdict lets an operation row say Ready.
    #[cfg(test)]
    pub(crate) fn passed(&self) -> bool {
        matches!(self, Verdict::Passed)
    }

    /// The count after the word, in full words.
    pub(crate) fn count(&self) -> Option<String> {
        let n = |k: usize, one: &str, many: &str| format!("{k} {}", if k == 1 { one } else { many });
        match self {
            Verdict::Passed | Verdict::Checking => None,
            Verdict::Partial { checks } => Some(n(*checks, "check did not run", "checks did not run")),
            Verdict::NotRun { ops } => Some(n(*ops, "operation not generated", "operations not generated")),
            Verdict::Unapplied => Some("apply the changes to check them".to_owned()),
            Verdict::Failed { problems } => Some(n(*problems, "problem", "problems")),
        }
    }
}

/// The verdict of a hold result. A refusal of a program with an
/// operation that has no current toolpath is "not run": the post was
/// refused before it judged that operation.
pub(crate) fn of_hold(state: &State, hold: &Result<Option<String>, String>) -> Verdict {
    match hold {
        Ok(None) => Verdict::Passed,
        Ok(Some(note)) => Verdict::Partial { checks: parts(note) },
        Err(why) => match unjudged(state) {
            0 => Verdict::Failed { problems: parts(why) },
            ops => Verdict::NotRun { ops },
        },
    }
}

/// How many items a hold line lists: the post joins them with "; "
/// after its "post blocked - " head.
fn parts(line: &str) -> usize {
    let body = line.strip_prefix("post blocked - ").unwrap_or(line);
    body.split("; ").filter(|p| !p.trim().is_empty()).count().max(1)
}

/// The program operations that have no current toolpath.
fn unjudged(state: &State) -> usize {
    let w = &state.world;
    program_entry::sequence(w)
        .into_iter()
        .filter(|(_, e)| model::is_operation(w, e) && !program_entry::is_entry(w, e))
        .filter(|(_, e)| !camcraft_app::active_program::is_suppressed(w, e))
        .filter(|(_, e)| matches!(OperationState::of(w, e).word, Word::Never | Word::Stale))
        .count()
}

/// The dialog's own inputs that Post applies before it posts.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Inputs {
    setup: Option<String>,
    post: PostRef,
    scripts: camcraft_app::posting::job::MountedScripts,
    options: PostOptions,
    values: BTreeMap<String, OptionValue>,
    reset_script: bool,
    number: String,
    comment: String,
}

impl Inputs {
    pub(crate) fn of(d: &PostDialogState) -> Self {
        Self {
            setup: d.setup_target.clone(),
            post: d.post.clone(),
            scripts: d.scripts.clone(),
            options: d.options,
            values: d.values.clone(),
            reset_script: d.reset_script,
            number: d.program_number.clone(),
            comment: d.program_comment.clone(),
        }
    }

    /// Compared in place, so a still frame clones nothing.
    pub(crate) fn same(&self, d: &PostDialogState) -> bool {
        self.setup == d.setup_target
            && self.post == d.post
            && self.scripts == d.scripts
            && self.options == d.options
            && self.values == d.values
            && self.reset_script == d.reset_script
            && self.number == d.program_number
            && self.comment == d.program_comment
    }
}

/// One reading: the document and the dialog inputs that it is about, the
/// verdict and the hold's own text. It is a reading of the current
/// document only while `stamp` and `key` equal the document's now
/// (`State::hold_verdict` and [`issue_row`] compare them).
#[derive(Clone, Debug)]
pub(crate) struct Reading {
    pub(crate) key: Key,
    pub(crate) stamp: crate::post_job::Stamp,
    pub(crate) inputs: Inputs,
    pub(crate) verdict: Verdict,
    pub(crate) hold: Result<Option<String>, String>,
}

impl Reading {
    /// The hold of the document as it is now, for `dlg`, as a verdict.
    pub(crate) fn new(state: &State, key: Key, dlg: &PostDialogState, hold: Result<Option<String>, String>) -> Self {
        Self { key, stamp: state.post_stamp(), inputs: Inputs::of(dlg), verdict: of_hold(state, &hold), hold }
    }

    /// The dialog's changes that Post applies first are not judged here:
    /// the line says so, and Apply makes them the document's.
    pub(crate) fn unapplied(state: &State, key: Key, dlg: &PostDialogState) -> Self {
        Self { key, stamp: state.post_stamp(), inputs: Inputs::of(dlg), verdict: Verdict::Unapplied, hold: Ok(None) }
    }
}

/// The Issues card row of the open dialog's verdict: the hold's own
/// text, the one place where its reason is shown. None when a pressed
/// Post's refusal row stands, when another row (`rows`) already says the
/// not-run line, or when the verdict is not a judgement.
pub(crate) fn issue_row(state: &State, rows: &[IssueRow]) -> Option<IssueRow> {
    let dlg = state.post_dialog.as_ref()?;
    let r = state.post_jobs.hold.reading()?;
    // A reading of an older document or of other inputs is not shown (#7054).
    if !matches!(r.verdict, Verdict::Failed { .. } | Verdict::Partial { .. })
        || r.stamp != state.post_stamp() || r.key != Key::of(state) || !r.inputs.same(dlg)
    {
        return None;
    }
    let setup = dlg.setup_target.clone().unwrap_or_default();
    let (level, cause) = match (&r.verdict, &r.hold) {
        (Verdict::Failed { .. }, Err(why)) if state.post_refusal.is_none() => {
            let words = crate::egui_app::issues_card::separation_reason::shop_words(shop_reason(why));
            (Level::Failed, format!("The post refuses this program: {}.", words.trim_end_matches('.')))
        }
        (Verdict::Partial { .. }, Ok(Some(note))) if !rows.iter().any(|r| r.cause.contains(note.as_str())) => {
            (Level::Note, format!("The post lets this program through, but not every check ran: {}.", note.trim_end_matches('.')))
        }
        _ => return None,
    };
    let say = if level == Level::Failed { Say::stops() } else { Say::default() };
    // The walk of 22 Dec: a refusal whose cause is an operation ("Drill1:
    // its last generation failed") opens that operation, not the post.
    let why = match &r.hold {
        Err(why) => why.as_str(),
        Ok(Some(note)) => note.as_str(),
        Ok(None) => "",
    };
    let is_op = |n: &str| model::find_by_name(&state.world, n).and_then(|e| model::operation_of(&state.world, &e)).is_some();
    let fix = fix_for(why, setup, tab_op(why, is_op), cause_op(why, is_op));
    Some(IssueRow { level, cause, fix, op: None, say })
}

/// The button of a post refusal: the operation at its tabs when a wire tab
/// does not hold (#8347), the operation it names, the work zero of the setup
/// when the Agie job wants it on the stock top (flow slice 52f), else the post.
fn fix_for(why: &str, setup: String, tab: Option<&str>, op: Option<&str>) -> Fix {
    match (tab, op) {
        (Some(op), _) => Fix::Field(op.to_owned(), crate::egui_app::issues_card::refusal_field::TABS_FIELD),
        (None, Some(op)) => Fix::Open(op.to_owned()),
        (None, None) if why.contains(camcraft_app::posting::agie::ZERO_AT_TOP) => Fix::SetWorkZero(setup),
        (None, None) => Fix::ChoosePost(setup),
    }
}

#[cfg(test)]
#[test]
fn a_work_zero_off_the_stock_top_asks_for_the_work_zero_and_other_refusals_keep_their_button() {
    let zero = format!("The Agie Wire EDM job requires a through cut from stock top to bottom and {}", camcraft_app::posting::agie::ZERO_AT_TOP);
    assert_eq!(fix_for(&zero, "S1".into(), None, None), Fix::SetWorkZero("S1".into()));
    assert_eq!(fix_for(&zero, "S1".into(), None, None).label(), "Set work zero");
    assert_eq!(fix_for("post blocked - 2 warning(s)", "S1".into(), None, None), Fix::ChoosePost("S1".into()));
    assert_eq!(fix_for(&zero, "S1".into(), None, Some("Die1")), Fix::Open("Die1".into()));
    assert_eq!(fix_for("wire slug", "S1".into(), Some("Die1"), Some("Die1")).label(), "Open Tabs");
}

/// The reason that a post script wrote, without the engine's own words: the
/// prefix "post engine: post script: [script message] Error: ", the script's
/// place and its call stack say nothing to the user of the window (the report
/// keeps them). The engine writes the stack behind the words, on one line since
/// #8341.
fn shop_reason(why: &str) -> &str {
    let Some((_, said)) = why.split_once("post script: ") else { return why };
    let said = said.strip_prefix(camcraft_app::post::engine::SCRIPT_MESSAGE_PREFIX).unwrap_or(said);
    let said = said.strip_prefix("Error: ").unwrap_or(said);
    let place = said.match_indices(" (").find(|(i, _)| {
        let open = &said[i + 2..];
        open.split(')').next().is_some_and(|inside| inside.contains(".cps:"))
    });
    let end = [place.map(|(i, _)| i), said.find('\n'), said.find("    at ")].into_iter().flatten().min();
    said[..end.unwrap_or(said.len())].trim_end()
}

/// The refusal comes from the engine itself, so a new form of its text is red here.
#[cfg(test)]
#[test]
fn a_script_refusal_reads_without_its_call_stack() {
    use camcraft_app::post::engine::extension_of;
    let said = "Klartext: one setup (and one preset) - choose One file per setup";
    let script = format!("function refuse(why) {{\n  throw new Error(why);\n}}\nfunction check() {{\n  refuse(\"{said}\");\n}}\ncheck();\n");
    let why = format!("post engine: {}", extension_of(&script).expect_err("the script refuses").shown());
    assert!(why.contains(said) && why.len() > said.len() + 40, "the engine adds its own words: {why}");
    assert_eq!(shop_reason(&why), said, "{why}");
    assert_eq!(shop_reason("post blocked - 2 warning(s): a (b)"), "post blocked - 2 warning(s): a (b)");
}

/// The operation that a hold's reason starts with ("Drill1: ..."), if the
/// name before the first colon is one.
fn cause_op(why: &str, is_op: impl Fn(&str) -> bool) -> Option<&str> {
    let (name, _) = why.split_once(':')?;
    let name = name.trim();
    (!name.is_empty() && is_op(name)).then_some(name)
}


/// #8347: the operation of a wire tab refusal in the hold ("...: Punch1:
/// wire slug: ... the tabs do not hold it ..." or the plate-edge words);
/// `None` for any other reason.
fn tab_op(why: &str, is_op: impl Fn(&str) -> bool) -> Option<&str> {
    why.split("; ").find_map(|part| {
        let (head, said) = part.split_once(": wire slug: ")?;
        let tabs = said.contains("the tabs do not hold it") || said.contains("the tab holds only a loose strip");
        let name = head.rsplit(": ").next()?.rsplit(" - ").next()?.trim();
        (tabs && !name.is_empty() && is_op(name)).then_some(name)
    })
}

/// The line, on both tabs: the word and a count. The reasons are in the
/// Issues card; "See Issues" opens it.
pub(crate) fn show(ui: &mut Ui, state: &mut State, v: &Verdict) {
    let inks = text_inks(ui, &state.session_prefs);
    let ink = match v {
        Verdict::Passed => None,
        Verdict::Failed { .. } => Some(inks.error),
        _ => Some(inks.warn),
    };
    let line = match v.count() {
        Some(c) => format!("Verification: {} - {c}", v.word()),
        None => format!("Verification: {}", v.word()),
    };
    ui.horizontal(|ui| {
        let text = RichText::new(line).strong();
        ui.label(match ink {
            Some(c) => text.color(c),
            None => text,
        });
        let issues = matches!(v, Verdict::Failed { .. } | Verdict::Partial { .. });
        if issues && crate::egui_app::layout::kit_button(ui, true, true, "See Issues").clicked() {
            state.issues_view.ask("");
        }
    });
    ui.separator();
}

#[cfg(test)]
mod cause_op_tests {
    use super::{cause_op, tab_op};

    /// #8347: the hold of a wire tab that does not hold names its
    /// operation, in both of its words; any other reason, wire or not,
    /// does not.
    #[test]
    fn a_wire_tab_refusal_names_its_operation() {
        let ops = |n: &str| n == "Punch1";
        let enclosed = "post blocked - Punch1: wire slug: the main cut already frees the piece near X0.000 Y0.000 at Z0.001 - the tabs do not hold it; place them on the cut that encloses it";
        let edge = "post blocked - 2 warning(s): Drill1: no post; Punch1: wire slug: the main cut runs off the plate at Y-10.100: the tab holds only a loose strip near X0.000 Y-10.050 at Z0.001. Put the tab on a side with more plate behind it, or use a bigger plate";
        assert_eq!(tab_op(enclosed, ops), Some("Punch1"));
        assert_eq!(tab_op(edge, ops), Some("Punch1"));
        assert_eq!(tab_op("post blocked - Punch1: wire gouge: the kerf of move 3 enters the part", ops), None);
        assert_eq!(tab_op("post blocked - Punch1: wire slug: the piece freed near X0 Y0 at Z0 holds none of the part", ops), None);
        assert_eq!(tab_op("post blocked - Other: wire slug: the tabs do not hold it", ops), None, "not an operation");
    }

    /// The row lands on the wire page's tab positions, with its own words.
    #[test]
    fn the_tab_field_is_on_the_wire_page_passes() {
        use crate::egui_app::issues_card::refusal_field::{find, label_of, TABS_FIELD};
        use crate::egui_app::op_tabs::SEC_PASSES;
        use camcraft_app::operation::OpType;
        assert_eq!(find(OpType::WireContour, TABS_FIELD), Some((TABS_FIELD, SEC_PASSES)));
        assert_eq!(find(OpType::Contour, TABS_FIELD), None);
        assert_eq!(label_of(TABS_FIELD), "Open Tabs");
        assert_eq!(label_of("Other"), "Open field");
    }

    /// The walk of 22 Dec: the post-refused row of a failed operation
    /// offers that operation, and any other reason keeps the post's button.
    #[test]
    fn a_reason_that_starts_with_an_operation_names_it() {
        let ops = |n: &str| n == "Drill1";
        assert_eq!(cause_op("Drill1: its last generation failed (nothing to machine)", ops), Some("Drill1"));
        assert_eq!(cause_op("no post: choose one for Setup1", ops), None);
        assert_eq!(cause_op("Setup1: no machine", ops), None);
        assert_eq!(cause_op("", ops), None);
    }
}
