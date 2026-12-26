//! Another tool on the open operation page (owner, 23 Dec): the surface
//! speed and the feed per tooth that the operation states stay, and the page
//! says what stayed. The numbers are those that the document will have:
//! `camcraft_app::tool_change`, the function of the command.
//! Provenance: our own page over our own law.

use camcraft_app::cutting::feed_of;
use camcraft_app::cutting_hole::hole_feed;
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::operation::origins::NumberOrigins;
use camcraft_app::schema::Operation;
use camcraft_app::tools::{Tool, WorkMaterial};

use super::{Fields, op_of};
use crate::state::{OpUi, State};

/// The words of a tool change, and the numbers they speak of: they stand on
/// the page until one of those numbers is another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    words: String,
    tool: String,
    spindle_rpm: Option<f64>,
    feed: Option<f64>,
}

/// The words of a change of material on one operation: they stand while the
/// document has that material and those numbers.
pub(crate) struct MaterialWords {
    document: u64,
    material: Option<WorkMaterial>,
    name: String,
    kept: Kept,
}

/// The words on the feeds that the machine held, and on a feed per tooth over
/// the tool's, and what they were read from.
pub(crate) struct HeldFeed {
    document: (u64, u64),
    name: String,
    tool: String,
    spindle_rpm: Option<f64>,
    params: OpParams,
    words: Vec<String>,
}

fn main_feed(p: &OpParams) -> Option<f64> {
    hole_feed(p).or_else(|| feed_of(p))
}

/// Which numbers of `draft` were typed: what the document `op` remembers and
/// the user's edits since, or since the last tool change on the page.
pub(super) fn origins_of(draft: &OpUi, op: &Operation) -> NumberOrigins {
    match (draft.followed.as_deref(), draft.base.as_deref()) {
        (Some((given, origins)), _) => origins.clone().edited(given, &draft.params),
        (None, Some(base)) => op.origins.clone().edited(&base.params, &draft.params),
        (None, None) => op.origins.clone(),
    }
}

impl State {
    /// What the machine held of the feeds that the tool gives to `op`, the
    /// operation `name` as the page shows it, and a feed per tooth over the one
    /// that the tool states. Read once for each edit.
    pub(crate) fn feed_notes(&mut self, name: &str, op: &Operation) -> Vec<String> {
        let document = (self.history.identity(), self.doc_version);
        let kept = self.op_page.held_feed.as_ref().filter(|h| h.document == document && h.name == name && h.tool == op.tool && h.spindle_rpm == op.spindle_rpm && h.params == op.params);
        if let Some(h) = kept {
            return h.words.clone();
        }
        let words = self.tool_named(&op.tool).map_or_else(Vec::new, |t| {
            use camcraft_app::operation::feed_hold::{above_tool, words};
            words(&self.world, op, &t).into_iter().chain(above_tool(&self.world, op, &t)).collect()
        });
        self.op_page.held_feed = Some(HeldFeed { document, name: name.to_owned(), tool: op.tool.clone(), spindle_rpm: op.spindle_rpm, params: op.params.clone(), words: words.clone() });
        words
    }

    fn tool_named(&self, name: &str) -> Option<Tool> {
        model::find_by_name(&self.world, name).and_then(|e| model::tool_of(&self.world, &e))
    }

    /// Put `tool` in the draft, with the numbers that it brings and those that
    /// the operation keeps.
    pub(crate) fn put_tool_in_draft(&mut self, tool: &str) {
        // Back on the tool of before the first try nothing is another tool.
        let first = self.op_ui.base.as_deref().is_some_and(|base| base.tool == tool);
        let old = self.tool_named(&self.op_ui.tool).filter(|_| !first);
        let Some(new) = self.tool_named(tool) else {
            self.op_ui.tool = tool.to_owned();
            return;
        };
        let (setup, origins) = match op_of(self, &self.op_ui.name) {
            Some(op) => (op.setup.clone(), origins_of(&self.op_ui, &camcraft_app::commands::remember(&self.world, &op))),
            None => (camcraft_app::setup::active(&self.world), NumberOrigins::default()),
        };
        let Fields { tool: was, src, params, area, coolant, spindle_rpm } = Fields::of_draft(&self.op_ui);
        let draft = Operation { tool: was, src, params, stamp: None, setup, area, coolant, after: Default::default(), suppressed: false, spindle_rpm, origins };
        let draft = camcraft_app::tool_change::as_typed(&self.world, draft);
        let changed = camcraft_app::tool_change::on_tool_change(&self.world, &draft, old.as_ref(), tool, &new);
        self.op_ui.tool = tool.to_owned();
        self.op_ui.params = changed.params;
        self.op_ui.spindle_rpm = changed.spindle_rpm;
        self.op_ui.followed = Some(Box::new((self.op_ui.params.clone(), changed.origins)));
        self.op_ui.kept = changed.kept.map(|words| Kept { words, tool: tool.to_owned(), spindle_rpm: changed.spindle_rpm, feed: main_feed(&self.op_ui.params) });
    }

    /// The speed typed on the page, or cleared: the feeds of the draft that
    /// nobody typed follow it, as they will in the document.
    pub(crate) fn put_speed_in_draft(&mut self, rpm: Option<f64>) {
        let Some(op) = op_of(self, &self.op_ui.name) else {
            self.op_ui.spindle_rpm = rpm;
            return;
        };
        let draft = self.drafted_operation(&self.op_ui.name, op);
        let draft = camcraft_app::tool_change::as_typed(&self.world, draft);
        self.take_followed(camcraft_app::tool_change::on_typed_speed(&self.world, &draft, rpm));
    }

    /// The document changed under a draft whose numbers follow: they follow the
    /// document as it is now.
    pub(super) fn follow_in_draft(&mut self) {
        if self.op_ui.followed.is_some()
            && let Some(op) = op_of(self, &self.op_ui.name)
        {
            let draft = camcraft_app::tool_change::as_typed(&self.world, self.drafted_operation(&self.op_ui.name, op));
            self.take_followed(camcraft_app::tool_change::as_it_is_now(&self.world, &draft));
        }
    }

    fn take_followed(&mut self, next: Operation) {
        self.op_ui.spindle_rpm = next.spindle_rpm;
        self.op_ui.params = next.params;
        self.op_ui.followed = Some(Box::new((self.op_ui.params.clone(), next.origins)));
    }

    /// The words of a change of material, for the pages of its operations.
    pub(crate) fn keep_words(&mut self, kept: Vec<(String, String)>) {
        self.op_page.material_words = kept
            .into_iter()
            .filter_map(|(name, words)| {
                let op = op_of(self, &name)?;
                let kept = Kept { words, tool: op.tool.clone(), spindle_rpm: op.spindle_rpm, feed: main_feed(&op.params) };
                Some(MaterialWords { document: self.history.identity(), material: self.material_of(&op), name, kept })
            })
            .collect();
    }

    fn material_of(&self, op: &Operation) -> Option<WorkMaterial> {
        camcraft_app::stock_material::in_force(&self.world, op.setup.as_deref())
    }

    /// What the last change of tool on the open draft, or of its material,
    /// kept, while it holds.
    pub(crate) fn kept_words(&self) -> Option<&str> {
        let ui = &self.op_ui;
        let holds = |k: &Kept| k.tool == ui.tool && k.spindle_rpm == ui.spindle_rpm && k.feed == main_feed(&ui.params);
        let of_tool = ui.kept.as_ref().filter(|k| holds(k));
        let of_material = || {
            let m = self.op_page.material_words.iter().find(|m| m.name == ui.name && m.document == self.history.identity() && holds(&m.kept))?;
            (op_of(self, &ui.name).and_then(|op| self.material_of(&op)) == m.material).then_some(&m.kept)
        };
        of_tool.or_else(of_material).map(|k| k.words.as_str())
    }
}
