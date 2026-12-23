//! The rows of the Issues card (#5503, revD slice 10): one row for each
//! open issue of the document, each with its level, its cause in one
//! sentence and one fix. The operation rows read the one derived operation
//! state (#5488, `OperationState`), the same source as the Browser rows,
//! the Browser pill and the Properties band, so no two surfaces disagree.
//! A row only reports: the post gate decides alone, and a row that says
//! "failed" stays until the gate passes.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::machining2d::GenError;
use camcraft_app::{model, program_entry, setup, setup_mount};

use super::causes::TOOL_FIELD;
pub(crate) use super::counts::Counts;
use super::op_rows::operation_row;
pub(crate) use super::say::Say;

use crate::operation_state::Word;
use crate::state::State;

/// How much a row asks of the user, in the order the card lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// The post refuses, or the tool law blocks the operation.
    Failed,
    /// The toolpath is older than its inputs.
    Stale,
    /// The operation waits for its picks (flow slice 43w): it holds the post,
    /// and the pick button is its fix.
    Waiting,
    /// Current, with warnings to read before the post.
    Review,
    /// Information: a check that cannot run, an entry note.
    Note,
}

impl Level {
    /// The word of a row that is not about the state of an operation: the
    /// level never shows as a colour alone.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Level::Failed => Word::Failed.text(),
            Level::Stale => Word::Stale.text(),
            Level::Waiting => Word::Waiting.text(),
            Level::Review => Word::Review.text(),
            Level::Note => "Note",
        }
    }
}

/// The one fix of a row: an existing command or the page that fixes the
/// cause. The card adds no command of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fix {
    /// Generate the operation again (`CommandKind::GenerateOperation`).
    Regenerate(String),
    /// Open the operation's page, where its Tool row is.
    ChooseTool(String),
    /// Open the operation's page: no field of it is known as the cause.
    Open(String),
    /// #6442: open the operation at the field that fixes the cause (no value
    /// written): the operation and the field's key (`refusal_field`).
    Field(String, &'static str),
    /// Show the move of the operation that has the finding.
    ShowMove(String, usize),
    /// Open the setup's Machine page (`""`: the implicit setup).
    ChooseMachine(String),
    /// D31: the machine of the setup cannot run the operation: ask which other
    /// setup gets it. The operation, and its setup (`""`: the implicit one).
    MoveToSetup(String, String),
    /// Open the setup's Post page (`""`: the implicit setup, #6132).
    ChoosePost(String),
    /// #6385: open the setup's WCS page, where its work offset is picked.
    ChooseOffset(String),
    /// Open the "Post refused" details notice.
    ShowRefusal,
    /// The tool library window, where the cause is (#6300): the site's key.
    ToolLibrary(String),
    /// Select the fixture, whose page says how its steel is judged.
    ShowFixture(String),
    /// #5955: open the "Import failed" notice again.
    ShowImportFailure,
    /// Open the setup's Post page, where the separation cut length is (#6384).
    SetSeparation(String),
    /// #6238: open the Checks tab, where the stock-sim verdict is.
    ShowChecks,
    /// #6300: open the model page, where its alignment pick is.
    ShowModel(String),
    /// #6303: open the Settings window: a pick or Apply there writes again.
    OpenSettings,
    /// Remove one reason's row from Issues.
    Dismiss(crate::status_reasons::ReasonId),
    /// #6387: the geometry that the operation machines is gone. Open the
    /// operation, where the geometry is chosen again.
    Reselect(String),
    /// #6300: open the setup's Settings page, where its stock source is set.
    ShowStockSource(String),
    /// Open the setup's Work zero group, whose zero nobody placed (`""`: the
    /// unnamed setup).
    SetWorkZero(String),
    /// Keep the model origin as the setup's work zero: place it there.
    KeepModelOrigin(String),
    /// Generate the stale operations of the setup: a later one takes its stock.
    RegenerateSetup(String),
    /// Open the setup's stock, which is only proposed (`""`: the unnamed setup).
    CheckStock(String),
    /// D17: the number of the tool changed with the machine of the setup: open
    /// the tool. `NumberIsRight`: the new number is the one in the table.
    CheckNumber(String, String),
    NumberIsRight(String, String),
    /// #8305: seat the fixture at the stock again (`SeatFixture`); `true`: the
    /// row has the other answer too, that the part hangs in it at this height.
    SeatFixture(String, bool),
    /// #8305: the part hangs in the jaws at this height (`ConfirmHang`).
    ConfirmHang(String), ConfirmSeat(String), // the seat: checked by eye
    /// Open the setup's Stock group at the row `key` and mark it (a refused
    /// plate thickness, flow slice 51a fix): the setup and the row's label.
    SetupField(String, &'static str),
}

/// The button that confirms the model origin, in the row and on the page.
pub(crate) const MODEL_ORIGIN_RIGHT: &str = "Model origin is right";

impl Fix {
    /// The button's words.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Fix::Regenerate(_) => "Regenerate",
            Fix::ChooseTool(_) => "Choose tool",
            Fix::Open(_) => "Open operation",
            Fix::Field(_, key) => field_label(key),
            Fix::ShowMove(..) => "Show move",
            Fix::ChooseMachine(_) => "Choose machine",
            Fix::MoveToSetup(..) => "Move to another setup\u{2026}",
            Fix::ChoosePost(_) => "Choose post",
            Fix::ChooseOffset(_) => "Choose offset",
            Fix::ShowRefusal => "Show refusal",
            Fix::ToolLibrary(_) => "Open tool library",
            Fix::ShowFixture(_) => "Show fixture",
            Fix::ShowImportFailure => "Show details",
            Fix::SetSeparation(_) => "Set separation",
            Fix::ShowChecks => "Show checks",
            Fix::ShowModel(_) => "Show model",
            Fix::OpenSettings => "Open settings",
            Fix::Dismiss(_) => "Dismiss",
            Fix::Reselect(_) => "Choose geometry",
            Fix::ShowStockSource(_) => "Show stock source",
            Fix::CheckStock(_) => "Check stock",
            Fix::SetupField(_, key) => field_label(key),
            Fix::RegenerateSetup(_) => "Regenerate setup",
            Fix::SetWorkZero(_) => "Set work zero",
            Fix::KeepModelOrigin(_) => MODEL_ORIGIN_RIGHT,
            Fix::CheckNumber(..) => "Open tool",
            Fix::NumberIsRight(..) => "Number is right",
            Fix::SeatFixture(..) => "Seat on the stock",
            Fix::ConfirmHang(_) => "Part hangs here", Fix::ConfirmSeat(_) => "I checked the seat",
        }
    }

    /// The second answer of a row that asks a question, beside its fix.
    pub(crate) fn or_else(&self) -> Option<Fix> {
        match self {
            Fix::SetWorkZero(setup) => Some(Fix::KeepModelOrigin(setup.clone())),
            Fix::SeatFixture(name, true) => Some(Fix::ConfirmHang(name.clone())),
            Fix::MoveToSetup(_, setup) => Some(Fix::ChooseMachine(setup.clone())),
            Fix::CheckNumber(tool, setup) => Some(Fix::NumberIsRight(tool.clone(), setup.clone())),
            _ => None,
        }
    }
}

/// The words of the button that opens the field `key`.
fn field_label(key: &str) -> &'static str {
    match key {
        TOOL_FIELD => "Choose tool",
        GenError::STEPDOWN_FIELD => "Open Stepdown",
        "Side" => "Open Side",
        crate::egui_app::stock_page::THICKNESS => "Open Thickness",
        "Source" => "Pick geometry",
        super::refusal_field::HOLES_FIELD => crate::hole_pick::PICK_HOLES,
        GenError::CLEARANCE_FIELD | GenError::RETRACT_FIELD | GenError::BOTTOM_FIELD => "Open Heights",
        _ => super::refusal_field::label_of(key),
    }
}

/// One open issue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IssueRow {
    pub(crate) level: Level,
    /// The whole reason: the opened row and Copy give it.
    pub(crate) cause: String,
    pub(crate) fix: Fix,
    /// The operation this row is about, when `fix` alone does not name it
    /// (for example a machine misfit routing to `Fix::ChooseMachine`).
    pub(crate) op: Option<String>,
    pub(crate) say: Say,
}

impl IssueRow {
    /// The row's title: the cause sentence first.
    pub(crate) fn title(&self) -> &str {
        self.say.title.as_deref().unwrap_or(&self.cause)
    }

    /// The second line: the setup, the state word, the count and the remedy.
    pub(crate) fn subtitle(&self) -> String {
        let word = self.say.state.map_or(self.level.word(), Word::text);
        let facts = Some(self.say.facts.as_str()).filter(|f| !f.is_empty());
        self.say.setup.as_deref().into_iter().chain([word]).chain(facts).collect::<Vec<_>>().join(" \u{b7} ")
    }

    /// The row's place in the list: what stops the post first, then the
    /// failed actions, the reviews and the notes.
    pub(super) fn rank(&self) -> u8 {
        match self.level {
            _ if self.say.stops => 0,
            Level::Failed | Level::Stale | Level::Waiting => 1,
            Level::Review => 2,
            Level::Note => 3 + u8::from(self.say.quiet),
        }
    }

    /// The operation this row is about, when it is one's.
    pub(crate) fn operation(&self) -> Option<&str> {
        self.op.as_deref().or(match &self.fix {
            Fix::Regenerate(n) | Fix::ChooseTool(n) | Fix::Open(n) | Fix::Field(n, _) | Fix::ShowMove(n, _) | Fix::MoveToSetup(n, _) => Some(n.as_str()),
            Fix::ChooseMachine(_) | Fix::ChoosePost(_) | Fix::ChooseOffset(_)
            | Fix::ShowModel(_)
            | Fix::ShowRefusal
            | Fix::ShowFixture(_) | Fix::SeatFixture(..) | Fix::ConfirmHang(_) | Fix::ConfirmSeat(_)
            | Fix::ShowImportFailure
            | Fix::ShowChecks
            | Fix::SetSeparation(_)
            | Fix::OpenSettings
            | Fix::Dismiss(_)
            | Fix::ToolLibrary(_)
            | Fix::ShowStockSource(_)
            | Fix::CheckStock(_) | Fix::RegenerateSetup(_) | Fix::SetupField(..)
            | Fix::SetWorkZero(_)
            | Fix::KeepModelOrigin(_) | Fix::CheckNumber(..) | Fix::NumberIsRight(..)
            // #6387: the row of a lost selection names its operation in `op`.
            | Fix::Reselect(_) => None,
        })
    }

    /// What the row is about, for its fields: the operation, the setup or
    /// the post. `None` for the implicit setup.
    pub(crate) fn subject(&self) -> Option<&str> {
        self.operation().or(match &self.fix {
            Fix::ChooseMachine(s) | Fix::ChoosePost(s) | Fix::ChooseOffset(s) | Fix::ShowStockSource(s) | Fix::CheckStock(s) | Fix::SetupField(s, _) | Fix::RegenerateSetup(s) | Fix::SetWorkZero(s) | Fix::KeepModelOrigin(s) | Fix::CheckNumber(_, s) | Fix::NumberIsRight(_, s) => Some(s.as_str()).filter(|s| !s.is_empty()),
            Fix::ShowRefusal => Some("Post"),
            Fix::ToolLibrary(site) => Some(site.as_str()),
            Fix::ShowFixture(n) | Fix::ShowModel(n) | Fix::SeatFixture(n, _) | Fix::ConfirmHang(n) | Fix::ConfirmSeat(n) => Some(n),
            Fix::ShowImportFailure => Some("Import"),
            Fix::SetSeparation(s) => Some(s.as_str()).filter(|s| !s.is_empty()),
            Fix::ShowChecks => Some("Post"),
            Fix::OpenSettings => Some("Preferences"),
            Fix::Dismiss(id) => id.area(),
            Fix::Reselect(n) => Some(n.as_str()),
            Fix::Regenerate(_) | Fix::ChooseTool(_) | Fix::Open(_) | Fix::Field(..) | Fix::ShowMove(..) | Fix::MoveToSetup(..) => None,
        })
    }

    /// A key that stays with the row between frames (its open state).
    pub(crate) fn key(&self) -> String {
        // Dismissible events can share the same cause, so hash the event ID as well.
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.cause.hash(&mut h);
        if let Fix::Dismiss(id) = &self.fix {
            id.hash(&mut h);
        }
        format!("{}:{}:{}:{:016x}", self.fix.label(), self.subject().unwrap_or_default(), self.level.word(), h.finish())
    }
}

fn row(level: Level, cause: String, fix: Fix) -> IssueRow {
    IssueRow { level, cause, fix, op: None, say: Say::default() }
}

/// The rows of the setups: a setup without a machine, or a setup whose
/// built-in post differs from its mounted machine's named post (#6132).
fn setup_rows(state: &State, out: &mut Vec<IssueRow>) {
    let w = &state.world;
    let names = setup::names(w);
    let contexts: Vec<Option<&str>> =
        if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    let many = contexts.len() > 1;
    for ctx in contexts {
        let (path, machine) = setup_mount::machine_of(w, ctx);
        if machine.is_none() && path.is_empty() {
            let which = match ctx {
                Some(n) if many => format!(" for {n}"),
                _ => String::new(),
            };
            let cause = format!("No machine{which}: travel and fixture checks did not run. They are not passed.");
            out.push(row(Level::Note, cause, Fix::ChooseMachine(ctx.unwrap_or_default().to_owned())));
            continue;
        }
        let post = setup_mount::post_of(w, ctx);
        if let Some(msg) = camcraft_app::posting::post_mismatch_warning(&machine, Some(&post), "") {
            let cause = match ctx {
                Some(n) if many => format!("{n}: {msg}"),
                _ => msg,
            };
            out.push(row(Level::Note, cause, Fix::ChoosePost(ctx.unwrap_or_default().to_owned())));
        }
    }
}

/// The row of a refused post, while its window stands.
fn refusal_row(state: &State) -> Option<IssueRow> {
    let r = state.post_refusal.as_ref()?;
    // The whole reason, its lines joined: a refusal is never cut to its
    // first line. A closing full stop goes, as the sentence adds its own.
    let whole = r.reason.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    let whole = whole.trim_end_matches('.');
    let since = if r.doc_version == state.doc_version { "" } else { " The document has changed since." };
    let cause = format!("Post refused: {whole}. Nothing was written.{since}");
    Some(IssueRow { say: Say::stops(), ..row(Level::Failed, cause, Fix::ShowRefusal) })
}

/// #5955: the row of a failed import, until an import lands or the
/// document is switched.
fn import_row(state: &State) -> Option<IssueRow> {
    let f = state.import_failure().as_ref()?;
    Some(row(Level::Failed, f.cause(), Fix::ShowImportFailure))
}

/// Every operation is suppressed: the program is empty, and the post refuses
/// it.
fn no_program_row(w: &flecs_ecs::prelude::World) -> Option<IssueRow> {
    let ops: Vec<_> = setup::operation_order(w).into_iter().filter_map(|(n, e)| model::operation_of(w, &e).map(|op| (n, op.suppressed))).collect();
    let (first, _) = ops.first().filter(|_| ops.iter().all(|(_, out)| *out))?;
    let title = "Every operation is suppressed: there is no program to post.".to_owned();
    let say = Say { title: Some(title.clone()), facts: "bring an operation back".to_owned(), ..Say::stops() };
    Some(IssueRow { say, ..row(Level::Failed, title, Fix::Open(first.clone())) })
}

/// Every open issue of the document: what stops the post first, then the
/// failed actions, the reviews and the notes; program order inside each.
pub(crate) fn collect(state: &State) -> Vec<IssueRow> {
    let w = &state.world;
    let mut out = Vec::new();
    out.extend(refusal_row(state));
    out.extend(import_row(state));
    for (name, e) in program_entry::sequence(w) {
        if model::is_operation(w, &e) && !program_entry::is_entry(w, &e) {
            out.extend(operation_row(state, &name, &e));
            out.extend(super::speed_rows::row(state, &name, &e));
        }
    }
    out.extend(no_program_row(w));
    out.extend(super::suppressed_rows::rows(state));
    // #6185: the cached lines of an operation that is no longer Stale go.
    let live: Vec<String> = out.iter().filter(|r| r.level == Level::Stale).filter_map(|r| r.subject().map(str::to_owned)).collect();
    state.checks_cache.stale_lines.retain(&live);
    state.checks_cache.causes.retain(|name| out.iter().any(|r| r.op.as_deref() == Some(name) && !r.say.groups.is_empty()));
    setup_rows(state, &mut out);
    super::fixture_box_rows::collect(state, &mut out);
    out.extend(super::seat_rows::rows(state)); out.extend(super::wire_start_rows::rows(state)); // #8305, a wire start on no hole
    super::setup_refusals::collect(state, &mut out);
    super::thread_fit_rows::collect(state, &mut out);
    super::sim_rows::collect(state, &mut out);
    out.extend(super::machine_reasons::rows(state));
    out.extend(super::page_reasons::rows(state));
    out.extend(super::tool_library_reasons::rows(state));
    super::separation_reason::collect(state, &mut out);
    out.extend(super::stock_reasons::rows(state));
    out.extend(super::number_reasons::rows(state)); // D17
    out.extend(super::prefs_reasons::rows(state)); // #6303: a failed preferences write
    out.extend(super::status_reasons::rows(state)); // #6300 A: failed actions
    rest_pocket_draft_rows(state, &mut out);
    super::apply_reasons::collect(state, &mut out);
    out.extend(crate::egui_app::post_dialog_tabs::post_verdict::issue_row(state, &out)); // #7037: the Post dialog's hold, last
    super::of_setup::name_and_order(state, &mut out);
    out
}

/// #6846: refusal reasons for the open rest-pocket draft live in the Issues
/// card while the rest-pocket page shows only the `Refused` state word.
fn rest_pocket_draft_rows(state: &State, out: &mut Vec<IssueRow>) {
    if state.op_ui.name.is_empty() {
        return;
    }
    let camcraft_app::operation::OpParams::Pocket { strategy, rest: Some(_), links, .. } = &state.op_ui.params else {
        return;
    };
    let op = &state.op_ui.name;
    if *strategy == camcraft_app::machining2d::PocketStrategy::Adaptive {
        out.push(row(Level::Failed, camcraft_app::operation::POCKET_ADAPTIVE_RETIRED.to_owned(), Fix::Open(op.clone())));
    }
    if let Err(err) = camcraft_app::machining2d::rest_strategy(*strategy) {
        let text = match &err {
            camcraft_app::machining2d::GenError::Invalid(s)
            | camcraft_app::machining2d::GenError::Empty(s) => s.clone(),
            camcraft_app::machining2d::GenError::At { msg, .. }
            | camcraft_app::machining2d::GenError::Ghosted { msg, .. } => msg.clone(),
            other => other.to_string(),
        };
        out.push(row(Level::Failed, text, Fix::Open(op.clone())));
    }
    if links.approach.predrilled {
        out.push(row(Level::Failed, camcraft_app::operation::REST_PREDRILLED.to_owned(), Fix::Open(op.clone())));
    }
}
