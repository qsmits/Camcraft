//! Tool-dependent display choices over the cached setup holes.
//! Provenance: CamCraft operation marks, thread fits and tool library.

use std::sync::{Arc, Weak};

use camcraft_app::model;
use camcraft_app::operation::{
    OpParams, OpType,
    hole_proposal::{self, Size},
    tool_gate,
};
use camcraft_app::tools::{Tool, ToolKind};

use super::hole_marks::Marks;
use crate::state::{State, ToolRow, ToolSource};

pub(crate) enum Offer {
    Document(String),
    Catalog(Box<ToolRow>),
    Bore,
}

#[derive(Default)]
pub(crate) struct Choices {
    pub labels: Vec<String>,
    pub taken: Option<usize>,
    pub all: bool,
    pub notes: Vec<String>,
    pub offer: Option<Offer>,
}

#[derive(Default)]
pub(crate) struct Cache {
    marks: Weak<Marks>,
    tool: String,
    radial: bool,
    catalog: Option<u64>,
    choices: Arc<Choices>,
}

/// A draft tool can change while the hole list and document stay the
/// same. The library's revision follows a refresh of personal tools too.
pub(crate) fn read(state: &mut State, marks: &Arc<Marks>, tool: Option<&Tool>) -> Arc<Choices> {
    let c = &state.frame_cache.hole_choices;
    let radial = matches!(&state.op_ui.params, OpParams::Drill { cross, .. } if !cross.is_empty());
    let current = c
        .catalog
        .is_none_or(|rev| state.tool_list.rev == rev && state.tool_list.read_at == Some((state.doc_version, ToolSource::Catalog)));
    if current && c.tool == state.op_ui.tool && c.radial == radial && c.marks.ptr_eq(&Arc::downgrade(marks)) {
        return Arc::clone(&c.choices);
    }
    let mut choices = Choices::default();
    let mut catalog = None;
    let holes = hole_proposal::list(&state.op_ui.params).unwrap_or_default();
    let mut mismatch = Vec::new();
    let mut one = None;
    let mut found = 0;
    for (index, row) in marks.sizes.rows.iter().enumerate() {
        let n = row.holes.len();
        choices.labels.push(format!("{} ({n})", row.label));
        let present = row.holes.iter().filter(|h| holes.iter().any(|k| hole_proposal::same(h, k))).count();
        if present == 0 {
            continue;
        }
        found += present;
        if present == holes.len() && !radial {
            one = Some(row);
            if present == n {
                choices.taken = Some(index);
            }
        }
        if let Some(note) = &row.note {
            choices.notes.push(note.clone());
        }
        if tool.is_none_or(|t| {
            row.holes
                .iter()
                .any(|h| !marks.sizes.fits(t, h) && holes.iter().any(|k| hole_proposal::same(h, k)))
        }) {
            mismatch.push(row.label.as_str());
        }
    }
    choices.all = !radial
        && marks.sizes.rows.len() > 1
        && found == holes.len()
        && found == marks.sizes.rows.iter().map(|r| r.holes.len()).sum::<usize>();
    if !mismatch.is_empty() {
        choices
            .notes
            .push(format!("{} does not make {}.", state.op_ui.tool, mismatch.join(", ")));
        if let Some(row) = one
            && matches!(state.op_ui.params, OpParams::Drill { .. })
        {
            choices.offer = offer(state, row, &mut catalog);
        }
    }
    let choices = Arc::new(choices);
    state.frame_cache.hole_choices = Cache {
        marks: Arc::downgrade(marks),
        tool: state.op_ui.tool.clone(),
        radial,
        catalog,
        choices: Arc::clone(&choices),
    };
    choices
}

fn offer(state: &mut State, row: &Size, revision: &mut Option<u64>) -> Option<Offer> {
    if let Some(name) = tool_gate::fitting_tools(&state.world, OpType::Drill.info())
        .into_iter()
        .find(|name| {
            model::find_by_name(&state.world, name)
                .and_then(|e| model::tool_of(&state.world, &e))
                .is_some_and(|t| row.accepts_drill(&t))
        })
    {
        return Some(Offer::Document(name));
    }
    let catalog = state.tool_hits(ToolSource::Catalog, "");
    *revision = Some(state.tool_list.rev);
    if let Some(found) = catalog.rows.iter().find(|r| row.accepts_drill(&r.tool)) {
        return Some(Offer::Catalog(Box::new(found.clone())));
    }
    catalog
        .rows
        .iter()
        .filter(|r| r.tool.kind == ToolKind::Drill)
        .all(|r| r.tool.diameter < row.drill)
        .then_some(Offer::Bore)
}
