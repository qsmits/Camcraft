//! The short rows under each setup in the Browser (owner decision, 22 Dec:
//! D2 to its fallback, and D39): Stock, Work zero, Tools and Fixtures. A
//! click opens the matching group of the setup's page (`setup_home`). Tools
//! lists the setup's tools (the document's while no operation uses one) and
//! Fixtures the setup's fixtures: a fixture stands here, never among the
//! Models. Amends slice 9's tree law.
//! Provenance: our own tree layout (flow v1 2.3, its fallback D2; D39).

use camcraft_app::{model, setup};
use super::browser_tree::children::{Setup, warning};

use crate::state::{SetupPage, State, UiTarget};

use super::browser_tree::{Leaf, count, fixture_row_suffix, model_row_marks, push_row};
use super::icons::Icon;
use super::tree_rows::{self, Row};

/// Which group of the setup's page a property row opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prop {
    Stock,
    WorkZero,
    Tools,
    Fixtures,
}

impl Prop {
    /// The row's words.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Stock => "Stock",
            Self::WorkZero => "Work zero",
            Self::Tools => "Tools",
            Self::Fixtures => "Fixtures",
        }
    }

    /// The row's key part.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Stock => "stock",
            Self::WorkZero => "wcs",
            Self::Tools => "tools",
            Self::Fixtures => "fixtures",
        }
    }

    /// Where a click goes: the group of the setup's page.
    pub(crate) fn target(self, setup: &str) -> UiTarget {
        match self {
            Self::Stock => UiTarget::Stock,
            Self::WorkZero => UiTarget::Wcs,
            Self::Tools => UiTarget::SetupNode(setup.to_owned(), SetupPage::Tools),
            Self::Fixtures => UiTarget::SetupNode(setup.to_owned(), SetupPage::Fixtures),
        }
    }
}

pub(super) const PROPERTY_COUNT: usize = 4;

/// The four rows of setup `name` (`""`: the implicit one) and their children.
pub(super) fn rows(state: &State, t: &UiTarget, branch: &Setup, rows: &mut Vec<Row>, leaves: &mut Vec<Leaf>) {
    let name = branch.name.as_str();
    let w = &state.world;
    let ctx = (!name.is_empty()).then_some(name);
    let active = setup::active(w).unwrap_or_default() == name;
    let on = |p: Prop| match t {
        UiTarget::Stock => p == Prop::Stock && active,
        UiTarget::Wcs => p == Prop::WorkZero && active,
        UiTarget::SetupNode(n, SetupPage::Tools) => p == Prop::Tools && n == name,
        UiTarget::SetupNode(n, SetupPage::Fixtures) => p == Prop::Fixtures && n == name,
        _ => false,
    };
    let facts: [(_, _, _); PROPERTY_COUNT] = [
        (Prop::Stock, Icon::Stock, super::browser_stock_dims::stock_row_text(state, ctx)),
        (Prop::WorkZero, Icon::WorkOffset, setup::wcs_name(w, ctx)),
        (Prop::Tools, Icon::Tools, count(branch.tools.len(), "tool")),
        (Prop::Fixtures, Icon::Fixture, count(branch.fixtures.len(), "fixture")),
    ];
    for (p, icon, suffix) in facts {
        let leaf = Leaf::Prop(name.to_owned(), p);
        let n = branch.count(p);
        let open = n == 0 || state.prop_open(name, p);
        let kind = if n == 0 { tree_rows::Kind::Section } else { tree_rows::Kind::Parent(open) };
        let suffix = if open { suffix } else { String::new() };
        push_row(rows, leaves, p.label().to_owned(), suffix, kind, Some(icon), on(p), false, 1, leaf);
        if !open {
            if let Some(row) = rows.last_mut() {
                row.folded_count = Some(n);
                row.state = match p {
                    Prop::Tools => branch.tool_mark.clone(),
                    Prop::Fixtures => branch.fixture_mark.clone(),
                    _ => None,
                };
            }
            continue;
        }
        match p {
            Prop::Tools => {
                for tool in &branch.tools {
                    let selected = matches!(t, UiTarget::Tool(n) if n == tool);
                    push_row(rows, leaves, tool.clone(), String::new(), tree_rows::Kind::Section, Some(Icon::Tools), selected, false, 2, Leaf::Tool(tool.clone()));
                    if branch.moved.contains(tool) && let Some(row) = rows.last_mut() {
                        row.state = Some(warning("Check number", tool));
                    }
                }
            }
            Prop::Fixtures => {
                for child in &branch.fixtures {
                    let (fix, entity) = (&child.name, &child.entity);
                    let hidden = state.model_hidden_in_view(fix);
                    let (_, kind, icon) = model_row_marks(true, hidden);
                    let suffix = fixture_row_suffix(state.fixture_mesh_state(fix), None, hidden);
                    let selected = matches!(t, UiTarget::Model(n) if n == fix) || state.selection.is_selected(w, entity);
                    push_row(rows, leaves, fix.clone(), suffix, kind, Some(icon), selected, hidden, 2, Leaf::Model(fix.clone()));
                    if let Some(row) = rows.last_mut() {
                        row.state.clone_from(&child.mark);
                    }
                }
            }
            Prop::Stock | Prop::WorkZero => {}
        }
    }
}

/// The tools the setup's operations use, in their order; the document's
/// tools while none is used (a new job lists what it has).
pub(super) fn tools(state: &State, ctx: Option<&str>) -> (Vec<String>, usize) {
    let used: Vec<String> = super::tool_list_page::tools_of(state, ctx).into_iter().map(|(t, _)| t).filter(|t| !t.is_empty()).collect();
    if !used.is_empty() {
        let n = used.len();
        return (used, n);
    }
    let all = model::named_entities(&state.world)
        .into_iter()
        .filter(|(_, e)| model::is_tool(&state.world, e))
        .map(|(n, _)| n)
        .collect();
    (all, 0)
}
