//! Another tool on the open operation page (owner, 23 Dec): the surface
//! speed and the feed per tooth that the operation states stay, and the page
//! says what stayed. The numbers are those that the document will have:
//! `camcraft_app::tool_change`, the function of the command.
//! Provenance: our own page over our own law.

use camcraft_app::cutting::feed_of;
use camcraft_app::cutting_law::{self, At};
use camcraft_app::cutting_hole::hole_feed;
use camcraft_app::{model, units};
use camcraft_app::operation::{OpParams, hole_proposal};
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

impl MaterialWords {
    pub(crate) fn words(&self) -> &str {
        &self.kept.words
    }
}

fn main_feed(p: &OpParams) -> Option<f64> {
    hole_feed(p).or_else(|| feed_of(p))
}

/// Which numbers of `draft` were typed: what the document `op` remembers and
/// the user's edits since, or since the last tool change on the page.
pub(super) fn origins_of(draft: &OpUi, op: &Operation) -> NumberOrigins {
    let mut out = match (draft.followed.as_deref(), draft.base.as_deref()) {
        (Some((given, origins)), _) => origins.edited(given, &draft.params),
        (None, Some(base)) => op.origins.edited(&base.params, &draft.params),
        (None, None) => op.origins,
    };
    // Another speed than the one that the numbers were made for was typed.
    if draft.spindle_rpm != draft.feeds_at {
        out.set_speed_given(false);
    }
    out
}

/// "the feed goes with the speed: F300 at S1500, 0.050 mm/tooth".
fn feed_with_speed(tool: &Tool, params: &OpParams, rpm: f64, feed: f64, u: units::Unit) -> String {
    let (z, per) = match tool.flutes {
        Some(z) if z > 0 && !matches!(params, OpParams::Drill { .. }) => (f64::from(z), "tooth"),
        _ => (1.0, "rev"),
    };
    format!("the feed goes with the speed: F{} at S{rpm:.0}, {} {}/{per}", units::feed(feed, u), units::len(feed / (rpm * z), u, 3), u.suffix())
}

impl State {
    fn tool_named(&self, name: &str) -> Option<Tool> {
        model::find_by_name(&self.world, name).and_then(|e| model::tool_of(&self.world, &e))
    }

    /// Keep a pending source change consistent with EditOperationLinks.
    pub(crate) fn follow_hole_source(&mut self) {
        self.op_page.hole_message = None;
        let Some(op) = op_of(self, &self.op_ui.name) else { return };
        let mut draft = self.drafted_operation(&self.op_ui.name, op);
        if !hole_proposal::automatic(&draft) { return; }
        hole_proposal::retarget(&mut draft);
        self.op_ui.params = draft.params;
        self.op_ui.followed = Some(Box::new((self.op_ui.params.clone(), draft.origins)));
    }

    /// Put `tool` in the draft, with the numbers that it brings and those that
    /// the operation keeps.
    pub(crate) fn put_tool_in_draft(&mut self, tool: &str) {
        let old = self.tool_named(&self.op_ui.tool);
        let Some(new) = self.tool_named(tool) else {
            self.op_ui.tool = tool.to_owned();
            return;
        };
        let (setup, origins) = match op_of(self, &self.op_ui.name) {
            Some(op) => (op.setup.clone(), origins_of(&self.op_ui, &op)),
            None => (camcraft_app::setup::active(&self.world), NumberOrigins::default()),
        };
        let Fields { tool: was, src, params, area, coolant, spindle_rpm } = Fields::of_draft(&self.op_ui);
        let mut draft = Operation { tool: was, src, params, stamp: None, setup, area, coolant, after: Default::default(), suppressed: false, spindle_rpm, origins };
        if draft.tool != tool {
            self.op_page.hole_message = None;
            if hole_proposal::automatic(&draft) && matches!(draft.src, camcraft_app::operation::SrcRef::Entity(_)) && draft.params.path_picks().is_empty() {
                hole_proposal::follow(&self.world, &self.op_ui.name, &mut draft, &new);
                if let Some(holes) = hole_proposal::list(&draft.params) {
                    let sizes = crate::frame_cache::hole_marks::read(self);
                    let drawn = hole_proposal::drawn_threads_line(&self.world, &self.op_ui.name, draft.setup.as_deref(), &draft.src, &draft.params, &new);
                    let line = if let Some(line) = drawn.filter(|_| !sizes.pending) {
                        line
                    } else if !sizes.pending && sizes.sizes.matching(&new).is_empty() {
                        sizes.sizes.miss(&new)
                    } else if holes.is_empty() {
                        format!("No free holes for {tool}.")
                    } else {
                        format!("{} holes proposed for {tool}", holes.len())
                    };
                    self.note_holes(&self.op_ui.name.clone(), tool, line);
                }
            }
        }
        let changed = camcraft_app::tool_change::on_tool_change(&self.world, &draft, old.as_ref(), tool, &new);
        self.op_ui.tool = tool.to_owned();
        self.op_ui.params = changed.params;
        (self.op_ui.spindle_rpm, self.op_ui.feeds_at) = (changed.spindle_rpm, changed.spindle_rpm);
        self.op_ui.followed = Some(Box::new((self.op_ui.params.clone(), changed.origins)));
        self.op_ui.kept = changed.kept.map(|words| Kept { words, tool: tool.to_owned(), spindle_rpm: changed.spindle_rpm, feed: main_feed(&self.op_ui.params) });
    }

    /// Another speed typed on the page (or taken away): the feeds that nobody
    /// typed go with it, as the document will have them (`cutting_law`).
    pub(crate) fn settle_draft_speed(&mut self) {
        if self.op_ui.spindle_rpm == self.op_ui.feeds_at || self.op_ui.base.is_none() {
            return;
        }
        let Some(op) = op_of(self, &self.op_ui.name) else { return };
        let draft = self.drafted_operation(&self.op_ui.name, op);
        let was = At::of(&self.world, &Operation { spindle_rpm: self.op_ui.feeds_at, ..draft.clone() });
        let Some(at) = At::of(&self.world, &draft) else { return };
        let settled = cutting_law::settle(&draft.params, draft.origins, was.as_ref(), &at);
        (self.op_ui.spindle_rpm, self.op_ui.feeds_at) = (settled.spindle_rpm, settled.spindle_rpm);
        let (was, feed) = (main_feed(&draft.params), main_feed(&settled.params));
        self.op_ui.followed = Some(Box::new((settled.params.clone(), settled.origins)));
        self.op_ui.params = settled.params;
        // The feed moved with the speed: say so under Tool.
        let rpm = settled.spindle_rpm.or_else(|| at.auto_rpm());
        if let (Some(feed), Some(rpm)) = (feed.filter(|_| feed != was), rpm) {
            let words = feed_with_speed(&at.tool, &draft.params, rpm, feed, self.units());
            self.op_ui.kept = Some(Kept { words, tool: draft.tool, spindle_rpm: settled.spindle_rpm, feed: Some(feed) });
        }
    }

    /// The speed of the draft that is the suggestion's, not the user's.
    pub(crate) fn draft_given_rpm(&self) -> Option<f64> {
        let ui = &self.op_ui;
        let op = op_of(self, &ui.name)?;
        ui.spindle_rpm.filter(|_| origins_of(ui, &op).speed_given())
    }

    /// "Use suggestion": the numbers are this operation's own.
    pub(crate) fn take_own_numbers(&mut self, params: OpParams, spindle_rpm: Option<f64>) {
        let mut origins = op_of(self, &self.op_ui.name).map_or_else(NumberOrigins::default, |op| origins_of(&self.op_ui, &op));
        if spindle_rpm.is_some() {
            origins.own_feeds();
            origins.set_speed_given(false);
            (self.op_ui.spindle_rpm, self.op_ui.feeds_at) = (spindle_rpm, spindle_rpm);
        }
        self.op_ui.params = params.clone();
        self.op_ui.followed = Some(Box::new((params, origins)));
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

/// A transient explanation of a creation, proposal or failed search.
/// It leaves with that document revision, tool or source.
pub(crate) struct HoleMessage {
    document: u64,
    revision: u64,
    name: String,
    tool: String,
    words: String,
}

impl State {
    pub(crate) fn note_holes(&mut self, name: &str, tool: &str, words: String) {
        self.op_page.hole_message = Some(HoleMessage {
            document: self.history.identity(),
            revision: self.doc_version,
            name: name.to_owned(),
            tool: tool.to_owned(),
            words,
        });
    }

    pub(crate) fn hole_message(&self) -> Option<&str> {
        let msg = self.op_page.hole_message.as_ref()?;
        (msg.document == self.history.identity() && msg.revision == self.doc_version
            && msg.name == self.op_ui.name && msg.tool == self.op_ui.tool)
            .then_some(msg.words.as_str())
    }

    /// Keep a pending source or tool and its numbers together with the
    /// selection in a single page edit. Do not infer ownership by equality.
    pub(crate) fn queue_hole_selection(&mut self, op: &Operation, params: OpParams, explicit: bool, notes: Vec<String>) {
        use camcraft_app::commands::EditOperationPage;
        use crate::state::CommandKind;
        let mut origins = origins_of(&self.op_ui, op);
        if explicit {
            origins.own_holes();
        }
        let mut draft = self.op_ui.clone();
        draft.params = params.clone();
        draft.followed = Some(Box::new((params, origins)));
        let mut edit = Fields::of_draft(&draft).edit_of(&Fields::of(op));
        if edit.is_empty() && origins == op.origins {
            *self.status = if notes.is_empty() { "The hole list is unchanged.".to_owned() } else { notes.join("; ") };
            return;
        }
        edit.origins = Some(origins);
        let name = draft.name.clone();
        if let Err(why) = EditOperationPage::new(&self.world, &name, &edit) {
            self.refuse_page("holes not changed", draft, &edit, &why);
            return;
        }
        self.op_ui = draft.clone();
        self.pending.push_back(CommandKind::EditOperationPage {
            name, edit: Box::new(edit), draft: Box::new(draft), count: 1, notes,
        });
    }
}
