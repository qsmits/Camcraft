//! Flow slice 27 (flow v1 2.8, flow v2 V12 and D28): the Post window's
//! "Ready to post" list. Four lines, each with a mark, its subject, one line
//! of facts and at most one button: Operations, Checks, Machine and post,
//! Work zero and tools. A red line lists the Issues rows that hold it, with
//! the same fix buttons as the Issues card (`issues_card::draw_row`).
//! This module only reads: the post hold decides alone (`post_verdict`), and
//! the window's Post button follows the hold, never a line of this list.
//! Provenance: our own design (flow v1/v2 design notes); no vendor material.

use camcraft_app::schema::BetweenSetups;
use camcraft_app::{model, program_entry};
use egui::{Align, Layout, RichText, Ui};
use solidcraft_ui_kit::{CheckStatus, check_status_line};

use super::post_verdict::{self, Verdict};
use crate::egui_app::issues_card::checks::{CheckRow, Verdict as CheckVerdict};
use crate::egui_app::issues_card::rows::{self, Fix, IssueRow, Level};
use crate::egui_app::issues_card::turning_unreleased;
use crate::egui_app::op_page::groups::Check;
use crate::egui_app::post_dialog::PostDialogState;
use crate::egui_app::setup_home::checklist;
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// The four subjects, in the order of the list.
pub(crate) const OPERATIONS: &str = "Operations";
pub(crate) const CHECKS: &str = "Checks";
pub(crate) const MACHINE: &str = "Machine and post";
pub(crate) const WORK_ZERO: &str = "Work zero and tools";

/// The room kept at the right of the window's body for its scroll bar
/// (the kit window's bar stands over the content).
pub(crate) const SCROLL_ROOM: f32 = 14.0;

/// The width of the subject column ("Work zero and tools" and its mark).
const SUBJECT_W: f32 = 170.0;

/// One line of the list.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub(crate) subject: &'static str,
    pub(crate) status: CheckStatus,
    pub(crate) facts: String,
    /// The one button of the line: its words and the fix it runs.
    pub(crate) button: Option<(&'static str, Fix)>,
    /// The Issues rows that hold this line (shown while it is red).
    pub(crate) rows: Vec<IssueRow>,
}

/// Whether the hold refuses the program: then the window's Post is off.
pub(crate) fn holds(v: &Verdict) -> bool {
    matches!(v, Verdict::Failed { .. } | Verdict::NotRun { .. })
}

/// The line of the list that an Issues row belongs to.
fn subject_of(fix: &Fix) -> &'static str {
    match fix {
        Fix::ShowChecks | Fix::ShowFixture(_) | Fix::ImportFiner(_) => CHECKS,
        Fix::ChooseMachine(_) | Fix::ChoosePost(_) | Fix::SetRetract(_) | Fix::SetSeparation(_) => MACHINE,
        Fix::ChooseOffset(_) | Fix::SetWorkZero(_) | Fix::KeepModelOrigin(_) | Fix::ToolLibrary(_) | Fix::CheckStock(_) | Fix::SetupField(..) | Fix::ShowStockSource(_) => WORK_ZERO,
        _ => OPERATIONS,
    }
}

/// A row that holds the post, or that the hold waits for (a stale path).
fn holding(r: &IssueRow) -> bool {
    r.say.stops || matches!(r.level, Level::Failed | Level::Stale | Level::Waiting)
}

/// The counts of the program's operations, in state words.
fn op_facts(state: &State) -> (String, CheckStatus) {
    let w = &state.world;
    let (mut ready, mut refused, mut stale, mut suppressed, mut recheck) = (0, 0, 0, 0, 0);
    for (_, e) in program_entry::sequence(w) {
        if !model::is_operation(w, &e) || program_entry::is_entry(w, &e) {
            continue;
        }
        match OperationState::read(state, &e).word {
            Word::UpToDate | Word::Review | Word::Incomplete => ready += 1,
            Word::Suppressed => suppressed += 1,
            Word::CheckAgain => recheck += 1,
            Word::Never | Word::Stale => stale += 1,
            Word::Blocked | Word::Failed | Word::Waiting | Word::PostRefused => refused += 1,
        }
    }
    let mut parts = vec![format!("{ready} ready")];
    for (n, word) in [(refused, "refused"), (stale, "not generated"), (suppressed, "suppressed"), (recheck, "to check again")] {
        if n > 0 {
            parts.push(format!("{n} {word}"));
        }
    }
    let status = if recheck > 0 { CheckStatus::Warning } else { CheckStatus::Ok };
    (parts.join(" \u{b7} "), status)
}

/// The checks in one line: "Collision passed · Machine travel passed · ...". A
/// fixture check that had nothing to meet says that, never "passed".
fn check_facts(checks: &[CheckRow], confirmed: bool) -> (CheckStatus, String) {
    let words = |c: &CheckRow| {
        let bare = c.cause.starts_with("No chuck") || c.cause.starts_with("No workholding");
        if bare {
            c.cause.split('.').next().unwrap_or_default().to_owned()
        } else if c.verdict == CheckVerdict::DidNotRun {
            format!("{} did not run. {}", c.check.title(), c.cause)
        } else {
            let word = if !confirmed && c.verdict == CheckVerdict::Passed { "not confirmed" } else { c.verdict.word() };
            format!("{} {word}", c.check.title())
        }
    };
    let facts = checks.iter().map(words).collect::<Vec<_>>().join(" \u{b7} ");
    let status = if checks.iter().any(|c| c.verdict == CheckVerdict::Failed) {
        CheckStatus::Error
    } else if !confirmed || checks.iter().any(|c| matches!(c.verdict, CheckVerdict::DidNotRun | CheckVerdict::Partial)) {
        CheckStatus::Warning
    } else {
        CheckStatus::Ok
    };
    (status, facts)
}

/// The mark of a checklist fact: an open fact asks, an issue is red only
/// through its rows.
fn of_check(c: Check) -> CheckStatus {
    match c {
        Check::Set | Check::None => CheckStatus::Ok,
        Check::Open | Check::Issue => CheckStatus::Warning,
    }
}

/// Keep the readiness list with the current document and the live rows that
/// can change independently of it (a refused action, a draft or the hold).
#[derive(Default)]
pub(crate) struct ReadinessCache(std::cell::RefCell<Option<Reading>>);

struct Reading {
    key: crate::egui_app::issues_card::checks_cache::Key,
    setup: Option<String>,
    default_machine: Option<String>,
    verdict: Verdict,
    checks: Vec<CheckRow>,
    issues: Vec<IssueRow>,
    lines: Vec<Line>,
}

/// The four lines for the setup `ctx` under the hold's verdict `v`.
pub(crate) fn lines(state: &State, ctx: Option<&str>, v: &Verdict, checks: &[CheckRow]) -> Vec<Line> {
    let all = rows::collect(state);
    let key = crate::egui_app::issues_card::checks_cache::Key::of(state);
    let default_machine = &state.session_prefs.library.default_machine;
    let cache = &state.checks_cache.readiness.0;
    if let Some(reading) = cache.borrow().as_ref()
        && reading.key == key && reading.setup.as_deref() == ctx
        && &reading.default_machine == default_machine && &reading.verdict == v
        && reading.checks == checks && reading.issues == all
    {
        return reading.lines.clone();
    }
    let _span = crate::frame_cost::span("post_readiness/build");
    let lines = build_lines(state, ctx, v, checks, &all);
    *cache.borrow_mut() = Some(Reading {
        key, setup: ctx.map(str::to_owned), default_machine: default_machine.clone(), verdict: v.clone(),
        checks: checks.to_vec(), issues: all, lines: lines.clone(),
    });
    lines
}

fn build_lines(state: &State, ctx: Option<&str>, v: &Verdict, checks: &[CheckRow], all: &[IssueRow]) -> Vec<Line> {
    // The hold's own text (the Issues rows have it too), only when no other
    // row says what holds the post.
    let own = post_verdict::issue_row(state, &[]).filter(|r| r.level == Level::Failed);
    let mut held: Vec<IssueRow> = all.iter().filter(|r| holding(r) && own.as_ref().is_none_or(|o| o.cause != r.cause)).cloned().collect();
    if held.is_empty()
        && let Some(r) = own
    {
        held.push(r);
    }
    let setup = ctx.unwrap_or_default().to_owned();
    let (machine_check, machine) = checklist::machine(state, ctx);
    let (zero_check, zero) = checklist::work_zero(state, ctx);
    let (tools_check, tools) = checklist::tools(state, ctx);
    let post = crate::egui_app::panes::status_chips::setup_post_words(&state.world, ctx).replace(" (built-in)", "");
    // The post chip's own word: a mill post on a lathe is not a set post.
    let (machine_status, post) = match crate::machine_modes::post_mismatch(&state.world) {
        Some((_, kind)) => (CheckStatus::Warning, format!("{post} - not for {}", kind.label())),
        None => (of_check(machine_check), post),
    };
    // #7037: nothing reads "passed" while the hold has not judged the program.
    let (check_status, checks_line) = match v {
        Verdict::Checking => (CheckStatus::Warning, "checking\u{2026}".to_owned()),
        Verdict::Unapplied => (CheckStatus::Warning, "apply the changes to check them".to_owned()),
        _ => check_facts(checks, matches!(v, Verdict::Passed)),
    };
    // D17: a T number that a change of the machine changed is an open point of
    // the program, also when it is in another setup than the one that shows.
    let numbers: Vec<&IssueRow> = all.iter().filter(|r| matches!(r.fix, Fix::CheckNumber(..))).collect();
    let elsewhere: String = numbers
        .iter()
        .filter(|r| !matches!(&r.fix, Fix::CheckNumber(_, s) if camcraft_app::setup::effective(&state.world, Some(s.as_str()).filter(|s| !s.is_empty())) == camcraft_app::setup::effective(&state.world, ctx)))
        .map(|r| format!(" \u{b7} {}", r.title().trim_end_matches('.')))
        .collect();
    let tools_check = if numbers.is_empty() { tools_check } else { Check::Issue };
    let zero_status = match (of_check(zero_check), of_check(tools_check)) {
        (CheckStatus::Ok, CheckStatus::Ok) => CheckStatus::Ok,
        _ => CheckStatus::Warning,
    };
    let zero_button = matches!(zero_check, Check::Open | Check::Issue).then(|| ("Set work zero", Fix::SetWorkZero(setup.clone())))
        .or_else(|| numbers.first().map(|r| (r.fix.label(), r.fix.clone())));
    let (facts, status) = op_facts(state);
    let mut out = vec![
        Line { subject: OPERATIONS, status, facts, button: None, rows: Vec::new() },
        Line {
            subject: CHECKS,
            status: check_status,
            facts: checks_line,
            button: (check_status != CheckStatus::Ok && !matches!(v, Verdict::Checking | Verdict::Unapplied)).then_some(("Show checks", Fix::ShowChecks)),
            rows: Vec::new(),
        },
        Line {
            subject: MACHINE,
            status: machine_status,
            facts: format!("{machine} \u{b7} {post}"),
            button: Some(("Change\u{2026}", Fix::ChooseMachine(setup.clone()))),
            rows: Vec::new(),
        },
        Line { subject: WORK_ZERO, status: zero_status, facts: format!("{zero} \u{b7} {tools}{elsewhere}"), button: zero_button, rows: Vec::new() },
    ];
    for r in held {
        let subject = subject_of(&r.fix);
        if let Some(line) = out.iter_mut().find(|l| l.subject == subject) {
            line.status = CheckStatus::Error;
            line.rows.push(r);
        }
    }
    // The hold refuses with no row to show: the Operations line says so,
    // so the list is never green while Post is off.
    if holds(v) && !out.iter().any(|l| l.status == CheckStatus::Error) {
        out[0].status = CheckStatus::Error;
        if let Some(c) = v.count() {
            out[0].facts = format!("{} \u{b7} {c}", out[0].facts);
        }
    }
    // Owner's version only (`turning_unreleased`): the first line of the list.
    if turning_unreleased::applies(state) {
        out.insert(0, Line { subject: turning_unreleased::SUBJECT, status: CheckStatus::Warning, facts: turning_unreleased::WORDS.to_owned(), button: None, rows: Vec::new() });
    }
    out
}

/// The footer's status line: what Post does now, or what holds it.
pub(crate) fn footer_line(lines: &[Line], v: &Verdict) -> (CheckStatus, String) {
    let ops: std::collections::BTreeSet<&str> = lines.iter().flat_map(|l| l.rows.iter()).filter_map(IssueRow::operation).collect();
    let red = lines.iter().filter(|l| l.status == CheckStatus::Error).count();
    let look: Vec<&str> = lines.iter().filter(|l| l.status == CheckStatus::Warning).map(|l| l.subject).collect();
    match v {
        _ if holds(v) && !ops.is_empty() => {
            let n = ops.len();
            let it = if n == 1 { "operation holds it" } else { "operations hold it" };
            (CheckStatus::Error, format!("Post is off: {n} {it}. Fix it, or suppress it to post the rest."))
        }
        _ if holds(v) => (CheckStatus::Error, format!("Post is off: {} {} it.", red.max(1), if red > 1 { "lines hold" } else { "line holds" })),
        Verdict::Checking => (CheckStatus::Warning, "Checking the program\u{2026}".to_owned()),
        Verdict::Unapplied => (CheckStatus::Warning, "Post applies your changes, then checks the program.".to_owned()),
        // The footer counts what the list shows: each line with a "!" is named
        // while the names fit its two lines. A partial check is always said.
        _ if !look.is_empty() || matches!(v, Verdict::Partial { .. }) => {
            let missed = match v {
                Verdict::Partial { checks } => format!(": {checks} {} not run", if *checks == 1 { "check did" } else { "checks did" }),
                _ => String::new(),
            };
            let look = match look.len() {
                0 => String::new(),
                n if n > 2 => format!(" {n} lines above to look at."),
                _ => format!(" To look at: {}.", look.join(", ")),
            };
            (CheckStatus::Warning, format!("Ready to post{missed}.{look}"))
        }
        _ => (CheckStatus::Ok, "Ready to post.".to_owned()),
    }
}

/// The words of the button of [`split_offer`].
pub(crate) const SPLIT: &str = "Write one file per setup";

/// A control that holds one setup in a program refuses a job of two setups
/// and names the choice that posts it: that choice is one click here. It
/// changes the window's draft, as the row "Between setups" does; Post and
/// Apply write it on every setup of the job.
pub(crate) fn split_offer(ui: &mut Ui, dlg: &mut PostDialogState, line: &Line) {
    let split = BetweenSetups::FilePerSetup;
    // The control asks for it, or the setups of an older job disagree on it.
    let named = line.rows.iter().any(|r| r.cause.contains(split.label()) || r.cause.contains("between setups)"));
    if !named || dlg.options.between_setups == split {
        return;
    }
    ui.indent("post-ready-split", |ui| {
        if crate::egui_app::layout::kit_button(ui, true, false, SPLIT).on_hover_text("Sets Between setups to One file per setup").clicked() {
            dlg.options.between_setups = split;
            dlg.options.per_op = false;
        }
    });
}

/// The list: one line each, the rows of a red line under it. A click on a
/// button runs its fix as the Issues card does (`issues_card::run_fix`).
pub(crate) fn show(ui: &mut Ui, state: &mut State, dlg: &mut PostDialogState, lines: &[Line]) {
    super::retract_row::on_page(ui.ctx(), state.doc_version);
    let mut asked: Option<Fix> = None;
    let dim = ui.visuals().weak_text_color();
    for line in lines {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some((label, fix)) = &line.button
                    && crate::egui_app::layout::kit_button(ui, true, false, *label).clicked()
                {
                    asked = Some(fix.clone());
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    // The facts of every line start at one x (the subject column).
                    let left = ui.cursor().min.x;
                    check_status_line(ui, &format!("camcraft:post:ready:{}", line.subject), line.subject, line.status);
                    ui.add_space((left + SUBJECT_W - ui.cursor().min.x).max(0.0));
                    // Nothing is cut at 1366 x 768: a long fact line wraps.
                    ui.add(egui::Label::new(RichText::new(line.facts.as_str()).color(dim)).wrap());
                });
            });
        });
        if line.status == CheckStatus::Error {
            for row in &line.rows {
                ui.indent(("post-ready-row", line.subject), |ui| {
                    let (clicked, _) = crate::egui_app::issues_card::draw_row(ui, state, row, &mut asked);
                    if clicked {
                        asked = Some(row.fix.clone());
                    }
                });
            }
            split_offer(ui, dlg, line);
        }
    }
    if let Some(fix) = asked {
        // The Checks tab is in the Issues card: unfold the card too.
        if fix == Fix::ShowChecks {
            state.issues_view.ask("");
        }
        // The row is in this window, further down.
        if matches!(fix, Fix::SetRetract(_)) {
            return super::retract_row::ask(ui.ctx(), state.doc_version);
        }
        crate::egui_app::issues_card::run_fix(ui.ctx(), state, fix);
    }
}
