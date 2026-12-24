//! The edits of an operation page (flow slice 19; design v1 2.6 and v2 10.1).
//! A page shows a draft of its operation. An edit stays in the draft until it
//! is applied, and no way out of the page drops it without a word:
//!
//! - Apply, Generate, Simulate, Post, Save, a click on another row, Close and
//!   the close of the document apply the edits, as one undo step.
//! - An edit that the document refuses keeps the user on the page, with the
//!   field marked. What the user asked for does not run.
//! - When the document changes under an open draft, the edits stay and each
//!   other field takes the new value.
//! - Esc drops the edits; Undo brings them back.
//!
//! Provenance: our own page law; the three-way merge is the textbook one.

use camcraft_app::commands::{CommandError, EditOperationPage, PageEdit};
use camcraft_app::operation::{AreaControls, CoolantMode, OpParams, SrcRef};
use camcraft_app::schema::Operation;
use camcraft_app::model;

use crate::state::{CommandKind, ErrorScope, OpUi, State, UiTarget};

#[path = "op_draft_merge.rs"]
mod merge;
#[path = "op_draft_pose.rs"]
mod pose;
#[path = "op_draft_esc.rs"]
mod esc;
#[path = "op_draft_delete.rs"]
mod delete;
#[path = "op_draft_ways.rs"]
mod ways;
#[path = "op_draft_runs.rs"]
mod runs;
pub(crate) use runs::Mode;
pub(crate) use esc::NextEsc;
use esc::Discarded;
#[path = "op_draft_names.rs"]
mod names;
#[path = "op_draft_tool.rs"]
mod tool;
pub use tool::Kept;
pub(crate) use names::Mark;

/// Fields edited on the operation page.
#[derive(Clone, Debug, PartialEq)]
pub struct Fields {
    pub tool: String,
    pub src: SrcRef,
    pub params: OpParams,
    pub area: AreaControls,
    pub coolant: CoolantMode,
    pub spindle_rpm: Option<f64>,
}

impl Fields {
    #[must_use]
    pub fn of(op: &Operation) -> Self {
        Fields {
            tool: op.tool.clone(),
            src: op.src.clone(),
            params: op.params.clone(),
            area: op.area.clone(),
            coolant: op.coolant,
            spindle_rpm: op.spindle_rpm,
        }
    }

    #[must_use]
    pub fn of_draft(ui: &OpUi) -> Self {
        Fields {
            tool: ui.tool.clone(),
            src: ui.src(),
            params: ui.params.clone(),
            area: ui.area.clone(),
            coolant: ui.coolant,
            spindle_rpm: ui.spindle_rpm,
        }
    }

    /// What turns `from` into this one.
    fn edit_of(&self, from: &Fields) -> PageEdit {
        let tool = (self.tool != from.tool).then(|| self.tool.clone());
        PageEdit {
            src: (self.src != from.src).then(|| self.src.clone()),
            // A new tool seeds its own feeds: the numbers of the page go with it.
            params: (tool.is_some() || self.params != from.params).then(|| self.params.clone()),
            area: (self.area != from.area).then(|| self.area.clone()),
            coolant: (self.coolant != from.coolant).then_some(self.coolant),
            // As the params: the link part calculates a speed for the new tool,
            // and the page's number (also the old one, typed again) goes over it.
            spindle_rpm: (tool.is_some() || self.spindle_rpm != from.spindle_rpm).then_some(self.spindle_rpm),
            origins: None,
            tool,
        }
    }
}

/// What the operation page keeps from one frame to the next. View state: never
/// saved, never a command.
#[derive(Default)]
pub(crate) struct PageState {
    /// Pages that the user left with edits: the command queue applies them
    /// first.
    pub left: Vec<OpUi>,
    /// Edits that Esc dropped, for the next Undo.
    pub discarded: Option<Discarded>,
    /// Unapplied fields held by the exact delete history entry.
    pub deleted: std::collections::HashMap<u64, OpUi>,
    /// Simulate or Deviate, waiting for the new paths of these operations.
    pub then: Option<(Vec<String>, Mode)>,
    /// "Pocket big: 2 edits applied", until the frame's commands have run.
    pub note: Option<String>,
    pub dropped_places: Option<String>,
    /// The operation and the field that the document refused, until its page
    /// marks it.
    pub mark: Option<(String, Mark)>,
    /// A text field of the page has the keys, as the last frame drew it: a
    /// typed number is not in the draft yet.
    pub typing: bool,
    /// The next frame takes the keys from that field, so that its number gets
    /// to the draft before the command that waits for it.
    pub end_typing: bool,
    /// Calls of an agent that wait for that number too.
    pub held_calls: Vec<(camcraft_app::mcp::Request, bool)>,
    /// The page drew this frame, so Esc is its key.
    pub drawn: bool,
    /// What takes the next Esc in place of the page, as the last frame saw it:
    /// "closes the open window first".
    pub esc_above: Option<&'static str>,
    /// What each operation kept at the last change of a material.
    pub material_words: Vec<tool::MaterialWords>,
    pub hole_message: Option<tool::HoleMessage>,
}

fn op_of(state: &State, name: &str) -> Option<Operation> {
    if name.is_empty() {
        return None;
    }
    model::find_by_name(&state.world, name).and_then(|e| model::operation_of(&state.world, &e))
}

/// "2 edits", "1 edit".
fn count(n: usize) -> String {
    if n == 1 { "1 edit".to_owned() } else { format!("{n} edits") }
}

impl State {
    fn history_stamp(&self) -> (u64, Option<u64>, usize) {
        (self.history.identity(), self.history.top_id(), self.history.done_len())
    }

    /// The label of the operation `name`, as the Browser shows it.
    pub(crate) fn op_label(&self, name: &str) -> String {
        model::find_by_name(&self.world, name).map_or_else(|| name.to_owned(), |e| model::operation_label(&self.world, name, &e))
    }

    /// The open page's draft as an operation, for the rows that read one;
    /// `op` itself on another page.
    pub(crate) fn drafted_operation(&self, name: &str, op: Operation) -> Operation {
        if self.op_ui.name != name || (self.op_synced.1 != self.doc_version && self.op_ui.moved(self, &op)) {
            return op;
        }
        let origins = tool::origins_of(&self.op_ui, &op);
        let Fields { tool, src, params, area, coolant, spindle_rpm } = Fields::of_draft(&self.op_ui);
        Operation { tool, src, params, area, coolant, spindle_rpm, origins, ..op }
    }

    /// The document changed under the draft: the edits stay, and each field
    /// that the user did not touch takes the new value. A draft without edits
    /// is the operation as it stands.
    pub(crate) fn mirror_operation(&mut self, name: &str, op: &Operation) {
        let now = Fields::of(op);
        let same = self.op_ui.name == name;
        if same {
            self.follow_open_page(op);
        }
        let armed = if same { self.op_ui.picks } else { Default::default() };
        let role = self.op_ui.start_exit_pick.filter(|_| same);
        let kept = self.op_ui.base.as_deref().filter(|_| same).and_then(|base| merge::onto(base, &Fields::of_draft(&self.op_ui), &now));
        let edited = kept.is_some();
        if same && !edited && self.op_ui.base.is_some() && self.has_page_edits_over(&now) {
            *self.status = format!("the edits of {} are dropped: its kind changed", self.op_label(name));
        }
        let followed = self.op_ui.followed.take();
        let mut page = OpUi::from_op(name, op);
        page.record_pose(&self.world, op);
        self.op_ui = page;
        self.op_ui.picks = armed;
        if let Some(kept) = kept {
            self.op_ui.take_fields(kept);
            self.op_ui.followed = followed;
        }
        // A start or exit pick writes into the draft only, so it goes on while
        // the draft does.
        self.op_ui.start_exit_pick = role.filter(|_| edited);
    }

    /// What the page of the open draft changes: the paths of the changed
    /// fields, one for each control. Empty without edits.
    pub(crate) fn page_edits(&self) -> Vec<Mark> {
        let (Some(base), true) = (self.op_ui.base.as_deref(), self.has_page_edits()) else { return Vec::new() };
        names::changed(base, &Fields::of_draft(&self.op_ui))
    }

    /// Does the open page hold edits that are not in the document?
    pub(crate) fn has_page_edits(&self) -> bool {
        let ui = &self.op_ui;
        // A draft that was never read from its operation holds no edit.
        let Some(base) = ui.base.as_deref() else { return false };
        // The page cannot edit an absent operation, another one of its name, or another kind.
        let kind = self.entity_of_draft(ui).and_then(|e| model::with_operation(&self.world, &e, |op| op.params.kind()));
        !ui.name.is_empty() && kind == Some(ui.params.kind())
            && (ui.tool != base.tool || ui.src() != base.src || ui.coolant != base.coolant
                || ui.spindle_rpm != base.spindle_rpm || ui.area != base.area || ui.params != base.params)
    }

    /// The draft has edits, and they are for another kind of operation.
    fn has_page_edits_over(&self, now: &Fields) -> bool {
        let mine = Fields::of_draft(&self.op_ui);
        mine.params.kind() != now.params.kind() && self.op_ui.base.as_deref().is_some_and(|base| *base != mine)
    }

    /// The edits of `draft` over the document as it is now, and how many
    /// controls they are. `None` when there is nothing to apply.
    fn edit_of_draft(&mut self, draft: &mut OpUi) -> Option<(PageEdit, usize)> {
        let op = self.entity_of_draft(draft).and_then(|e| model::operation_of(&self.world, &e))?;
        self.follow_page(draft, &op);
        let (now, mine) = (Fields::of(&op), Fields::of_draft(draft));
        let base = draft.base.as_deref()?;
        let target = if *base == now { mine } else { merge::onto(base, &mine, &now)? };
        let mut edit = target.edit_of(&now);
        edit.origins = draft.followed.is_some().then(|| tool::origins_of(draft, &op)).filter(|_| !edit.is_empty());
        (!edit.is_empty()).then(|| (edit, names::changed(&now, &target).len().max(1)))
    }

    /// Queue the edits of the open page before a run that was asked for from a
    /// page or a menu. False when the document refuses them: the run does not
    /// start, and the page says why.
    pub(crate) fn apply_open_page(&mut self, what: &str) -> bool {
        let mut draft = self.op_ui.clone();
        let Some((edit, n)) = self.edit_of_draft(&mut draft) else { return true };
        match EditOperationPage::new(&self.world, &draft.name, &edit) {
            Ok(_) => {
                self.pending.push_back(CommandKind::EditOperationPage { name: draft.name.clone(), edit: Box::new(edit), count: n, draft: Box::new(draft), notes: Vec::new() });
                true
            }
            Err(why) => {
                self.refuse_page(what, draft, &edit, &why);
                false
            }
        }
    }

    /// The same inside the command queue: the edits land now, before the
    /// command that reads the document.
    pub(crate) fn flush_open_page(&mut self, what: &str) -> bool {
        self.settle_left_pages() && self.land_draft(what, self.op_ui.clone())
    }

    fn land_draft(&mut self, what: &str, mut draft: OpUi) -> bool {
        let Some((edit, n)) = self.edit_of_draft(&mut draft) else { return true };
        match EditOperationPage::new(&self.world, &draft.name, &edit) {
            Ok(command) => {
                self.land_page_edit(&draft.name, command, &edit, n);
                true
            }
            Err(why) => {
                self.refuse_page(what, draft, &edit, &why);
                false
            }
        }
    }

    /// Land a checked page edit as one undo step.
    fn land_page_edit(&mut self, name: &str, command: EditOperationPage, edit: &PageEdit, n: usize) {
        let before = op_of(self, name).map(|op| {
            if self.op_ui.name == name {
                self.follow_open_page(&op);
            }
            Fields::of(&op)
        });
        self.history.execute(&self.world, command);
        self.operation_edit_recorded();
        // Take the committed values, including corrections (#2599, #3843),
        // so an undo does not apply the draft twice.
        if self.op_ui.name == name
            && let Some(op) = op_of(self, name)
        {
            let now = Fields::of(&op);
            if let Some(before) = before {
                let mine = Fields::of_draft(&self.op_ui);
                self.op_ui.take_fields(merge::landed(self.op_ui.base.as_deref(), &before, edit, &mine, &now));
            }
            (self.op_ui.base, self.op_ui.followed) = (Some(Box::new(now)), None);
            self.op_ui.record_pose(&self.world, &op);
        }
        let line = format!("{}: {} applied", self.op_label(name), count(n));
        self.op_page.note = Some(line.clone());
        *self.status = line;
    }

    /// The document refuses the edits: the user is on their page, the field is
    /// marked, and one line says why.
    fn refuse_page(&mut self, what: &str, draft: OpUi, edit: &PageEdit, why: &CommandError) {
        let name = draft.name.clone();
        self.op_page.mark = self.culprit(&draft, edit, why).map(|mark| (name.clone(), mark));
        if self.op_ui.name != name || self.pane_target() != UiTarget::Operation(name.clone()) {
            self.op_ui = draft;
            crate::actions::target(self, UiTarget::Operation(name.clone()));
            // Not in step with the document: the next look takes in what
            // changed beside the edits.
            self.op_synced = (String::new(), self.doc_version);
        }
        let label = self.op_label(&name);
        let reason = crate::feedback::apply_refusal(op_of(self, &name).as_ref().map(|op| &op.params), &self.op_ui.params).unwrap_or_else(|| why.to_string());
        let reason = reason.trim_end_matches('.');
        let what = if what.is_empty() { String::new() } else { format!("{what}: ") };
        self.refuse(ErrorScope::Operation, format!("{what}the edits of {label} are not applied - {reason}"));
    }

    /// The control that the document refuses: the one that the refusal names,
    /// the only one that changed, or the one without which the rest passes.
    fn culprit(&self, draft: &OpUi, edit: &PageEdit, why: &CommandError) -> Option<Mark> {
        let op = op_of(self, &draft.name)?;
        let (now, mine) = (Fields::of(&op), Fields::of_draft(draft));
        let changed = names::changed(&now, &mine);
        if let Some(mark) = why.field().and_then(|label| changed.iter().find(|m| m.label == Some(label))) {
            return Some(mark.clone());
        }
        if changed.len() > 1 {
            for mark in &changed {
                let Some(without) = merge::without(&now, &mine, &mark.paths) else { continue };
                let rest = without.edit_of(&now);
                if rest != *edit && EditOperationPage::new(&self.world, &draft.name, &rest).is_ok() {
                    return Some(mark.clone());
                }
            }
        }
        changed.into_iter().next()
    }

    /// The page that the draft belongs to is not the open one any more: its
    /// edits go to the command queue, which applies them. The draft stays as
    /// the last mirror of its operation (the view reads it), with nothing
    /// left in it to apply.
    pub(crate) fn park_left_page(&mut self) {
        let name = &self.op_ui.name;
        if name.is_empty() || self.pane_target() == UiTarget::Operation(name.clone()) || !self.has_page_edits() {
            return;
        }
        // The edits are queued already (Apply, then a click away): they land
        // once, as the queued command.
        if self.pending.iter().any(|c| matches!(c, CommandKind::EditOperationPage { name: n, .. } if n == name)) {
            return;
        }
        self.op_page.left.push(self.op_ui.clone());
        self.op_ui.base = Some(Box::new(Fields::of_draft(&self.op_ui)));
    }

    /// Apply the edits of the pages that the user left. A refusal takes the
    /// user back to the page, and what is queued does not run: it came from
    /// the click that left.
    pub(crate) fn settle_left_pages(&mut self) -> bool {
        self.park_left_page();
        for draft in std::mem::take(&mut self.op_page.left) {
            if !self.land_draft("you are still on the page", draft) {
                self.pending.clear();
                return false;
            }
        }
        true
    }
}

/// Flush drafts before a change of frame, so old picks cannot be merged back.
pub(crate) fn needs_the_page(action: &CommandKind, page: &str) -> Option<&'static str> {
    use CommandKind as C;
    Some(match action {
        C::SaveProjectDialog | C::SaveProjectAsDialog | C::SaveProjectFile(_) | C::ResolveUnsaved(crate::unsaved::UnsavedChoice::Save) => "not saved",
        C::PostProgramDialog | C::PostProgramFile(_) | C::PostOneProgram(..) | C::PostProgramFolder(_) => "not posted",
        C::ApplyPostDialog { post_path, per_op_dir, .. } if post_path.is_some() || per_op_dir.is_some() => "not posted",
        C::ExportAgieInspection(_) | C::SetupSheetDialog | C::SetupSheetFile(_) | C::ToolListExportDialog(_) | C::ToolListExportFile { .. } | C::SheetReportExport { .. } => "not exported",
        C::ExportStockDialog | C::ExportStockFile(_) => "not exported",
        C::GenerateOperation(name) | C::GenerateOperationDraft(name) if name == page => "not generated",
        C::AlignPart { .. } | C::TurnPart { .. } | C::LayPartOnPlane { .. } | C::LayPartOnPoints { .. }
        | C::AlignPartFromAxes { .. } | C::AlignPartCylinder { .. } | C::SetSetupRelative { .. } | C::TurnPartPlaceVise { .. }
        | C::Locate { .. } | C::MoveModel { .. } | C::MoveModelBy { .. } | C::AlignModelToZ { .. } | C::TurnModelBy { .. } => "part not moved",
        C::SetOperationSetup { name, .. } if name == page => "operation not moved",
        C::RegenerateAll | C::RegenerateSetup(_) | C::RegenerateProgram => "not regenerated",
        C::NewDocument | C::OpenProjectDialog | C::OpenProjectFile(_) | C::OpenProjectReadOnly(_) | C::OpenPicked(_) | C::OpenRecent(..) => "the document stays open",
        C::ActivateDocument(_) | C::CloseDocument(_) | C::Quit => "the document stays open",
        C::ChangeOperationKind { name, .. } if name == page => "the kind is not changed",
        C::SetOperationGeometry { name, .. } | C::ReplaceOperationGeometry { name, .. } if name == page => "the pick is not made", // the Source on the page first
        _ => return None,
    })
}

#[cfg(test)]
#[path = "op_draft_tests.rs"]
mod tests;
