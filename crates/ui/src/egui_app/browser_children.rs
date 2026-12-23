//! Browser membership and marks. Provenance: CamCraft's setup, model group
//! and Issues readers. Cache display data only, never a post decision.

use std::collections::BTreeSet;
use std::sync::Arc;
use camcraft_app::{fixture, setup, setup_mount, tool_numbers, world::Entity};

use super::super::browser_models::Models;
use super::super::browser_setup_props::tools;
use super::super::issues_card::{checks_cache::Key, number_reasons, rows::Level, seat_rows, sim_rows};
use super::{Leaf, Prop, RowState, State, Tone, setup_ops, setup_state};

pub(crate) struct Fixture {
    pub name: String,
    pub entity: Entity,
    pub mark: Option<RowState>,
    cause: Option<String>,
}

pub(crate) struct Setup {
    pub name: String,
    pub ops: Vec<(String, Entity)>,
    pub tools: Vec<String>,
    pub used: usize,
    pub fixtures: Vec<Fixture>,
    pub moved: BTreeSet<String>,
    pub tool_mark: Option<RowState>,
    pub fixture_mark: Option<RowState>,
    pub folded: Option<RowState>,
}

impl Setup {
    pub(crate) fn count(&self, prop: Prop) -> usize {
        match prop {
            Prop::Tools => self.tools.len(),
            Prop::Fixtures => self.fixtures.len(),
            Prop::Stock | Prop::WorkZero => 0,
        }
    }

    fn read(state: &State, name: String, held: Option<&str>) -> Self {
        let w = &state.world;
        let ctx = (!name.is_empty()).then_some(name.as_str());
        let ops = setup_ops(state, ctx).ops.clone();
        let (tools, used) = tools(state, ctx);
        let moved: BTreeSet<_> = number_reasons::pending(state).iter()
            .filter(|p| setup::effective(w, (!p.setup.is_empty()).then_some(p.setup.as_str())) == setup::effective(w, ctx))
            .map(|p| p.tool.clone()).collect();
        let clash = used > 0 && tool_numbers::clash(w, &setup_mount::machine_of(w, ctx).0, &tools).is_some();
        let tool_mark = if clash {
            Some(warning("Number clash", "Check tool numbers"))
        } else {
            moved.first().map(|tool| warning("Check number", tool))
        };

        let tagged = fixture::tagged(w, ctx);
        let issues = if tagged.is_empty() { Vec::new() } else { seat_rows::rows(state) };
        let fixtures: Vec<_> = tagged.into_iter().map(|(name, entity)| {
            let issue = issues.iter().filter(|r| r.subject() == Some(name.as_str()) && r.level != Level::Note).min_by_key(|r| r.level);
            let cause = issue.filter(|r| r.level == Level::Failed).map(|r| r.cause.clone());
            let mark = if cause.is_some() {
                Some(RowState { word: "Refused", tone: Tone::Refused, glyph: None, hover: name.clone() })
            } else if issue.is_some() {
                Some(warning("Review", &name))
            } else if matches!(state.fixture_mesh_state(&name), Some(camcraft_app::fixture_view::MeshState::BoxOnly(_))) {
                Some(warning("box only", &name))
            } else {
                None
            };
            Fixture { name, entity, mark, cause }
        }).collect();
        let fixture_mark = fixtures.iter().filter_map(|f| f.mark.as_ref()).max_by_key(|s| severity(s)).cloned();
        let operation = setup_state::folded(state, &ops, held);
        let folded = [tool_mark.as_ref(), fixture_mark.as_ref(), operation.as_ref()]
            .into_iter().flatten().max_by_key(|s| severity(s)).cloned();
        Self { name, ops, tools, used, fixtures, moved, tool_mark, fixture_mark, folded }
    }
}

fn severity(mark: &RowState) -> u8 {
    match mark.tone {
        Tone::Refused => 2,
        Tone::Warn => 1,
        Tone::Quiet | Tone::Out => 0,
    }
}

pub(crate) fn warning(word: &'static str, name: &str) -> RowState {
    RowState { word, tone: Tone::Warn, glyph: None, hover: format!("{name} - see Issues") }
}

pub(super) struct Children {
    pub(super) setups: Vec<Setup>,
    pub(super) models: Models,
}

/// The same inputs as the operation, tool number and seat readings, including
/// a fixture check that can clear Check again without editing the document.
#[derive(Default)]
pub(crate) struct Cache {
    slot: camcraft_app::fixture_view::VersionCache<(Key, bool), Children>,
    #[cfg(test)]
    builds: std::sync::atomic::AtomicU64,
}

impl State {
    pub(super) fn browser_children(&self) -> Arc<Children> {
        let cache = &self.frame_cache.browser;
        let key = Key::of(self);
        let confirmed = self.checks_cache.fixture_confirmed(&key);
        cache.slot.get_or((key, confirmed), || {
            let _span = crate::frame_cost::span("ui/browser_children");
            #[cfg(test)]
            cache.builds.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let mut names = setup::names(&self.world);
            if names.is_empty() {
                names.push(String::new());
            }
            let held = sim_rows::held_operation(self);
            let setups = names.into_iter().map(|n| Setup::read(self, n, held.as_deref())).collect();
            Children { setups, models: Models::read(self) }
        })
    }

    #[cfg(test)]
    pub(crate) fn browser_children_builds(&self) -> u64 {
        self.frame_cache.browser.builds.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub(crate) fn has_prop_children(&self, name: &str, prop: Prop) -> bool {
        self.browser_children().setups.iter().any(|s| s.name == name && s.count(prop) > 0)
    }

    pub(crate) fn browser_tool_owner(&self, tool: &str) -> Option<String> {
        let active = setup::active(&self.world).unwrap_or_default();
        let tree = self.browser_children();
        tree.setups.iter().filter(|s| s.tools.iter().any(|n| n == tool))
            .min_by_key(|s| s.name != active).map(|s| s.name.clone())
    }

    /// Does a row of `tool` show under an open Tools branch now?
    pub(crate) fn browser_tool_shows(&self, tool: &str) -> bool {
        self.browser_children().setups.iter()
            .any(|s| s.tools.iter().any(|n| n == tool) && self.setup_open(&s.name) && self.prop_open(&s.name, Prop::Tools))
    }

    pub(crate) fn fixture_issue_for(&self, leaf: &Leaf) -> Option<String> {
        let tree = self.browser_children();
        tree.setups.iter().find_map(|s| {
            let fits = |f: &&Fixture| match leaf {
                Leaf::Setup(name) | Leaf::Prop(name, Prop::Fixtures) => *name == s.name,
                Leaf::Model(name) => *name == f.name,
                _ => false,
            };
            s.fixtures.iter().filter(fits).find_map(|f| f.cause.clone())
        })
    }
}
