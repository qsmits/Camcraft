//! The document-derived Issues rows. Action failures, dialog drafts and
//! page-specific notes remain live in rows::collect. Provenance: CamCraft #2238.

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use camcraft_app::{model, program_entry, setup, setup_mount};
use super::checks_cache::Key;
use super::op_rows::operation_row;
use super::rows::{Fix, IssueRow, Level, Say, row};
use crate::state::State;

type Reading = (Key, Option<super::checks::Verdict>, Arc<Vec<IssueRow>>);

#[derive(Default)]
pub(crate) struct DocumentRows(RefCell<Option<Reading>>, Cell<bool>);

impl DocumentRows {
    /// A secondary reader filled a cache outside a document rows build.
    pub(super) fn filled(&self) {
        self.1.set(true);
    }
}

pub(super) fn get(state: &State) -> Arc<Vec<IssueRow>> {
    let key = Key::of(state);
    let cache = &state.checks_cache.document_rows.0;
    let checked = state.checks_cache.current_fixture(&key);
    if let Some((was, was_checked, rows)) = cache.borrow().as_ref()
        && *was == key && *was_checked == checked
    {
        if state.checks_cache.document_rows.1.get() {
            prune(state, rows);
        }
        return Arc::clone(rows);
    }
    let _span = crate::frame_cost::span("issues_rows/build");
    let rows = Arc::new(build(state));
    prune(state, &rows);
    *cache.borrow_mut() = Some((key, checked, Arc::clone(&rows)));
    rows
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

/// Every operation is suppressed: the program is empty, and the post refuses
/// it.
fn no_program_row(w: &flecs_ecs::prelude::World) -> Option<IssueRow> {
    let ops: Vec<_> = setup::operation_order(w).into_iter().filter_map(|(n, e)| model::operation_of(w, &e).map(|op| (n, op.suppressed))).collect();
    let (first, _) = ops.first().filter(|_| ops.iter().all(|(_, out)| *out))?;
    let title = "Every operation is suppressed: there is no program to post.".to_owned();
    let say = Say { title: Some(title.clone()), facts: "bring an operation back".to_owned(), ..Say::stops() };
    Some(IssueRow { say, ..row(Level::Failed, title, Fix::Open(first.clone())) })
}

fn build(state: &State) -> Vec<IssueRow> {
    let w = &state.world;
    let mut out = Vec::new();
    for (name, e) in program_entry::sequence(w) {
        if model::is_operation(w, &e) && !program_entry::is_entry(w, &e) {
            out.extend(operation_row(state, &name, &e));
            out.extend(super::speed_rows::row(state, &name, &e));
        }
    }
    out.extend(no_program_row(w));
    out.extend(super::suppressed_rows::rows(state));
    setup_rows(state, &mut out);
    super::fixture_box_rows::collect(state, &mut out);
    out.extend(super::seat_rows::rows(state)); // #8305
    out.extend(super::wire_start_rows::rows(state)); // a wire start on no hole
    super::setup_refusals::collect(state, &mut out);
    super::thread_fit_rows::collect(state, &mut out);
    super::sim_rows::collect(state, &mut out);
    out
}

fn prune(state: &State, rows: &[IssueRow]) {
    let _span = crate::frame_cost::span("issues/prune");
    state.checks_cache.document_rows.1.set(false);
    // #6185: the cached lines of an operation that is no longer Stale go.
    let live: Vec<String> = rows.iter().filter(|r| r.level == Level::Stale).filter_map(|r| r.subject().map(str::to_owned)).collect();
    state.checks_cache.stale_lines.retain(&live);
    state.checks_cache.causes.retain(|name| rows.iter().any(|r| r.op.as_deref() == Some(name) && !r.say.groups.is_empty()));
}
