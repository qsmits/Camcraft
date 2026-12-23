//! Document delete requests, questions and the inverse of the exact step.
//! Provenance: CamCraft's command history, setup and operation references.

use camcraft_app::{
    commands::{Command, CommandError, DeleteEntity, DeleteFixture, DeleteOperation, DeleteSetup},
    fixture, model, model_group,
    operation::{BoundaryShape, HeightReference, OpParams, SrcRef, keep_law},
    schema::Operation,
    setup, setup_stock, stock::StockShape,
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
    /// Setups cannot orphan operations. Ask explicitly about these too.
    pub cascade: Vec<String>,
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

impl State {
    fn delete_question(&self, names: Vec<String>) -> Question {
        let w = &self.world;
        let mut question = Question { names, revision: self.history.revision().get(), uses: 0, cascade: Vec::new() };
        let setups: Vec<_> = question.names.iter().filter(|n| setup::exists(w, n)).collect();
        for (key, e) in setup::operation_order(w) {
            let Some(op) = model::operation_of(w, &e) else { continue };
            let ctx = op.setup.as_deref();
            if setups.iter().any(|n| setup::belongs(w, ctx, n)) {
                question.cascade.push(key);
                question.uses += 1;
                continue;
            }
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
            question.uses += usize::from(question.names.iter().any(uses));
        }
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
            if let Some(why) = self.only_setup_refusal(name) {
                self.refuse(ErrorScope::Setup, format!("setup not deleted: {why}"));
                return;
            }
        }
        let question = self.delete_question(names);
        if question.uses == 0 {
            self.delete_now(question);
        } else {
            self.deletion.ask = Some(question);
        }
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
