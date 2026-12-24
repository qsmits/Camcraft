//! Document delete requests, questions and the inverse of the exact step.
//! Provenance: CamCraft's command history, setup and operation references.

use camcraft_app::{
    commands::{Command, CommandError, DeleteEntity, DeleteFixture, DeleteOperation, DeleteSetup},
    fixture, model, model_group, program_entry,
    operation::{BoundaryShape, HeightReference, OpParams, SrcRef, keep_law},
    schema::Operation,
    setup, setup_relative, setup_stock::{self, StockSource}, sketch, stock::StockShape, stock_source, world::World,
};

use crate::state::{CommandKind, ErrorScope, State};

#[derive(Clone, Copy)]
pub(crate) enum Target {
    Operation,
    Fixture,
    Setup,
}

#[derive(Default)]
pub(crate) struct Deletion {
    pub ask: Option<Question>,
    // Status serial and history revision are independent: another message
    // or another document edit makes the old action inapplicable.
    notice: Option<(u64, u64)>,
}

pub(crate) struct Question {
    pub revision: u64,
    pub names: Vec<String>,
    pub uses: usize,
    /// The operations that stay and use one of `names`, as the user reads them.
    pub users: Vec<String>,
    /// Setups cannot orphan the rows of their program: operations, Pause and
    /// Home, pattern folders. Ask explicitly about these too.
    pub cascade: Vec<String>,
    /// The setups that take over the stock of a deleted one, with their
    /// number of operations.
    pub takers: Vec<(String, usize)>,
    /// The setups that make their stock from one of `names`; an empty name is
    /// the stock of a document without setups.
    pub stocks: Vec<String>,
    /// The program keeps its operations and loses its last part.
    pub last_part: bool,
}

/// Source references, including secondary picks and part-relative heights.
/// A model used as a stock source is also named by the stock it supplied.
fn uses_geometry(op: &Operation, name: &str, part: bool) -> bool {
    let source = match &op.src {
        SrcRef::Stock => part && keep_law::is_stock_kept_kind(&op.params),
        SrcRef::Entity(n) => n == name,
        SrcRef::Selection(picks) => picks.iter().any(|g| g.entity == name),
    };
    if source || op.area.picks().any(|g| g.entity == name) {
        return true;
    }
    if let OpParams::Deburr { exclude_edges, .. } | OpParams::MultiAxisDeburr { exclude_edges, .. } = &op.params
        && exclude_edges.iter().any(|g| g.entity == name)
    {
        return true;
    }
    let mut model_height = false;
    op.params.for_each_height(|h| {
        model_height |= matches!(h.reference, HeightReference::TopOfModel | HeightReference::BottomOfModel);
    });
    part && (model_height || op.area.extra.iter().any(|b| matches!(b.shape, BoundaryShape::Silhouette)))
}

/// The setups that stay and stand on what one of `gone` leaves, directly or
/// through a setup between them.
fn takers(w: &World, gone: &[&String]) -> Vec<(String, usize)> {
    if gone.is_empty() {
        return Vec::new();
    }
    let names = setup::names(w);
    let mut out = Vec::new();
    for (i, name) in names.iter().enumerate().filter(|(_, n)| !gone.contains(n)) {
        let chain = (1..=i).rev().take_while(|&at| setup_stock::effective(w, &names[at]) == Some(StockSource::FromPrevious));
        if chain.map(|at| &names[at - 1]).any(|before| gone.contains(&before)) {
            let ops = setup::operation_order(w).iter()
                .filter(|(_, e)| setup::belongs(w, program_entry::declared_setup(w, e).as_deref(), name)).count();
            out.push((name.clone(), ops));
        }
    }
    out
}

/// The setups that stay and make their own stock from one of `names`.
fn stocks_from(w: &World, names: &[String], gone: &[&String]) -> Vec<String> {
    let from = |setup: Option<&str>| {
        setup_stock::has_declared_stock(w, setup)
            && matches!(setup::stock_entity(w, setup).and_then(|e| model::stock_def_of(w, &e)), Some(StockShape::FromModel { source }) if names.contains(&source))
    };
    let all = setup::names(w);
    if all.is_empty() {
        return if from(None) { vec![String::new()] } else { Vec::new() };
    }
    all.into_iter().filter(|s| !gone.contains(&s) && from(Some(s))).collect()
}

impl State {
    fn delete_question(&self, names: Vec<String>) -> Question {
        let w = &self.world;
        let mut question = Question { names, revision: self.history.revision().get(), uses: 0, users: Vec::new(), cascade: Vec::new(), takers: Vec::new(), stocks: Vec::new(), last_part: false };
        let setups: Vec<_> = question.names.iter().filter(|n| setup::exists(w, n)).collect();
        question.takers = takers(w, &setups);
        question.stocks = stocks_from(w, &question.names, &setups);
        for (key, e) in program_entry::sequence(w) {
            let ctx = program_entry::declared_setup(w, &e);
            let ctx = ctx.as_deref();
            if setups.iter().any(|n| setup::belongs(w, ctx, n)) {
                question.uses += usize::from(model::is_operation(w, &e));
                question.cascade.push(key);
                continue;
            }
            let Some(op) = model::operation_of(w, &e) else { continue };
            let uses = |name: &String| {
                let Some(entity) = model::find_by_name(w, name) else { return false };
                if model::is_stock(w, &entity) {
                    // Both terms of stamp_stock: the carried origin and
                    // a separately declared block read by non-stock cuts.
                    return setup_stock::effective_stock_entity(w, ctx) == Some(entity)
                        || (!matches!(op.src, SrcRef::Stock) && setup_stock::has_declared_stock(w, ctx)
                            && setup::stock_entity(w, ctx) == Some(entity));
                }
                if model::is_wcs(w, &entity) {
                    return setup::wcs_entity(w, ctx) == Some(entity);
                }
                if model::is_fixture(w, &entity) {
                    return fixture::tagged(w, ctx).iter().any(|(_, id)| *id == entity);
                }
                let part = model::is_model(w, &entity);
                let from_model = part && matches!(
                    setup_stock::effective_stock_entity(w, ctx).and_then(|stock| model::stock_def_of(w, &stock)),
                    Some(StockShape::FromModel { source }) if source == *name
                );
                from_model || uses_geometry(&op, name, part)
                    || (self.op_ui.name == key && uses_geometry(&self.drafted_operation(&key, op.clone()), name, part))
            };
            if question.names.iter().any(uses) {
                question.uses += 1;
                question.users.push(model::operation_label(w, &key, &e));
            }
        }
        let part = question.names.iter().any(|n| model::find_by_name(w, n).is_some_and(|e| model::is_model(w, &e)));
        let stays = program_entry::sequence(w).iter().any(|(key, e)| model::is_operation(w, e) && !question.cascade.contains(key) && !question.names.contains(key));
        question.last_part = part && stays && stock_source::has_part(w, &[]) && !stock_source::has_part(w, &question.names);
        question
    }

    /// A delayed row action must never reinterpret a reused name as a
    /// different kind of entity.
    pub(crate) fn request_typed_delete(&mut self, name: String, kind: Target) {
        let w = &self.world;
        let valid = model::find_by_name(w, &name).is_some_and(|e| match kind {
            Target::Operation => model::is_operation(w, &e),
            Target::Fixture => model::is_fixture(w, &e),
            Target::Setup => model::is_setup(w, &e),
        });
        if valid {
            self.request_delete(vec![name]);
        } else {
            let (scope, label) = match kind {
                Target::Operation => (ErrorScope::Operation, "operation"),
                Target::Fixture => (ErrorScope::Setup, "fixture"),
                Target::Setup => (ErrorScope::Setup, "setup"),
            };
            self.refuse(scope, format!("{label} not deleted: no such {label} '{name}'"));
        }
    }

    pub(crate) fn request_delete(&mut self, names: Vec<String>) {
        if names.is_empty() || self.deletion.ask.is_some() {
            return;
        }
        if let [name] = names.as_slice()
            && let Some(e) = model::find_by_name(&self.world, name)
        {
            if model::is_tool(&self.world, &e) {
                self.run(CommandKind::DeleteTool(name.clone()));
                return;
            }
            if model_group::is_group(&self.world, &e) {
                self.dispatch_delete_model_group(name);
                return;
            }
        }
        if let Some(why) = self.setup_refusal(&names) {
            self.refuse(ErrorScope::Setup, format!("setup not deleted: {why}"));
            return;
        }
        let question = self.delete_question(names);
        if question.uses == 0 && question.cascade.is_empty() && question.takers.is_empty() && question.stocks.is_empty() && !question.last_part {
            self.delete_now(question);
        } else {
            self.deletion.ask = Some(question);
        }
    }

    /// Why a setup among `names` cannot go, and what to do first: known before
    /// a question, so that no answer to one ends in a refusal.
    fn setup_refusal(&self, names: &[String]) -> Option<String> {
        let w = &self.world;
        names.iter().filter(|n| setup::exists(w, n)).find_map(|name| {
            if let Some(why) = self.only_setup_refusal(name) {
                return Some(format!("{why}. Create another setup first."));
            }
            if let Some(profile) = sketch::placed_in(w, Some(name)).into_iter().next() {
                return Some(format!("the DXF profile '{profile}' is placed in '{name}' - delete it first"));
            }
            let child = setup_relative::dependents(w, name).into_iter().next()?;
            Some(format!("'{child}' is placed relative to '{name}' - unlink it first"))
        })
    }

    pub(crate) fn answer_delete(&mut self, revision: u64, delete: bool) {
        let Some(q) = self.deletion.ask.take() else { return };
        if !delete { return; }
        if revision != q.revision || revision != self.history.revision().get() {
            self.refuse(ErrorScope::Setup, "Document changed. Select the item again to delete it.".into());
            return;
        }
        self.delete_now(q);
    }

    fn delete_now(&mut self, q: Question) {
        let draft = self.pending_delete_draft();
        let mut names = q.cascade;
        names.extend(q.names);
        let mut seen = std::collections::HashSet::new();
        names.retain(|name| seen.insert(name.clone()));
        let mut labels = Vec::new();
        // Take each snapshot after the preceding change: two members
        // removed from one pattern must not put one another back.
        self.history.begin_group("Delete");
        for name in &names {
            match self.delete_one(name) {
                Ok(label) => labels.push(label),
                Err(why) => {
                    self.history.rollback_group(&self.world);
                    self.refuse(ErrorScope::Setup, format!("delete failed: {why}"));
                    return;
                }
            }
        }
        self.history.commit_group();
        self.keep_deleted_draft(draft);
        self.doc_version = self.doc_version.wrapping_add(1);
        self.drop_gone_picks();
        self.clear_reason("Delete");
        *self.status = format!("deleted {}", labels.join(", "));
        self.note_deletion();
    }

    fn delete_one(&mut self, name: &str) -> Result<String, CommandError> {
        let w = &self.world;
        let e = model::find_by_name(w, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        if model::is_setup(w, &e) {
            if let Some(why) = self.only_setup_refusal(name) {
                return Err(CommandError::Invalid(why));
            }
            self.history.execute(w, DeleteSetup::new(w, name)?);
            return Ok(format!("setup {name}"));
        }
        if model::is_operation(w, &e) {
            let delete = DeleteOperation::new(w, name)?;
            if let Some(why) = delete.undo_refusal() {
                return Err(CommandError::Invalid(why.into()));
            }
            let label = model::operation_label(w, name, &e);
            self.history.execute(w, delete);
            return Ok(format!("operation {label}"));
        }
        if model::is_tool(w, &e) {
            return Err(CommandError::Invalid("Remove tools individually in the tool library.".into()));
        }
        let is_fixture = model::is_fixture(w, &e);
        if is_fixture {
            // Validate the fixture door, then keep the complete model
            // snapshot, including imported fidelity and the exact pose.
            DeleteFixture::new(w, name)?;
        }
        let delete = DeleteEntity::new(w, name)?;
        if let Some(why) = delete.undo_refusal() {
            return Err(CommandError::Invalid(why.into()));
        }
        self.history.execute(w, delete);
        Ok(if is_fixture { format!("fixture {name}") } else { name.to_owned() })
    }

    pub(crate) fn note_deletion(&mut self) {
        self.deletion.notice = Some((self.status.serial(), self.history.revision().get()));
    }

    pub(crate) fn delete_undo(&self) -> Option<u64> {
        let (serial, revision) = self.deletion.notice?;
        (serial == self.status.serial() && revision == self.history.revision().get()).then_some(revision)
    }
}

#[cfg(test)]
#[path = "state_delete_tests.rs"]
mod tests;
