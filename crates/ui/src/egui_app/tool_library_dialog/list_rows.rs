//! #4335 (U9 of #3663): builds the tool list's rows and the search's hits
//! into State's cache (`state_tool_list`). The rows of the shown source are
//! read once for each document version; the hits are built again only when
//! the rows, the search text or the unit change.
//! Provenance: our own caches over our own tool records; no HSMWorks
//! material involved.

use std::rc::Rc;

use camcraft_app::component::{ComponentKind, CuttingItem};
use camcraft_app::tools::{self, Tool};
use camcraft_app::{model, tool_body, tool_machines, tool_numbers, tool_numbers_on};

use super::super::browser_tree::kind_name;
use super::categories;
use super::components::{kind_text, sides};
use super::search::{Facts, Query, haystack};
use crate::state::{LoadedLibrary, RowHolder, State, ToolHits, ToolRow, ToolSource};

/// A row with its search text.
fn row(name: String, tool: Tool, number: Option<u32>, holder: Option<RowHolder>, in_document: bool) -> ToolRow {
    let c = &tool.catalog;
    let text = haystack([
        name.as_str(),
        kind_name(tool.kind),
        categories::label(categories::category_of(tool.kind)),
        holder.as_ref().map_or("", |h| h.name.as_str()),
        c.part_number.as_deref().unwrap_or_default(),
        c.vendor.as_deref().unwrap_or_default(),
    ]);
    ToolRow { name, tool, number, on: Vec::new(), holder, in_document, mine: false, differs: false, text }
}

impl ToolRow {
    pub(super) fn matches(&self, query: &Query, unit: camcraft_app::units::Unit, number: Option<u32>) -> bool {
        query.is_empty() || query.matches(&Facts { text: &self.text, diameters_mm: &[self.tool.diameter, self.tool.shank_d], number }, unit)
    }
}

impl State {
    /// The rows of `source` as the document is now.
    fn read_tool_rows(&mut self, source: ToolSource) -> Vec<ToolRow> {
        let numbers = tool_numbers::numbers(&self.world).unwrap_or_default();
        // A matching library entry is the same tool on each control.
        // Read each post table once, even when both libraries list the cutter.
        self.tool_list.carriers = tool_machines::of(&self.world);
        let tables: Vec<_> = self.tool_list.carriers.iter().map(|c| (c, tool_numbers_on::numbers(&self.world, &c.path).ok())).collect();
        let on_machine = |name: &String| {
            tables.iter().filter(|(c, _)| c.tools.contains(name)).map(|(c, table)| {
                let posted = table.as_ref().and_then(|t| t.iter().find(|(n, _)| n == name)).map(|(_, t)| *t);
                (c.path.clone(), c.label(), posted)
            }).collect()
        };
        match source {
            ToolSource::Document => {
                let mine = self.tool_list.mine.tools();
                let mut rows: Vec<ToolRow> = self
                    .tool_names()
                    .into_iter()
                    .filter_map(|name| {
                        let e = model::find_by_name(&self.world, &name)?;
                        let tool = model::tool_of(&self.world, &e)?;
                        let number = numbers.iter().find(|(n, _)| *n == name).map(|(_, t)| *t);
                        let holder = super::list::holder::read(tool_body::body_of(&self.world, &e));
                        let differs = super::library_diff::differs(self, &mine, &name, &tool);
                        let on = on_machine(&name);
                        Some(ToolRow { differs, on, ..row(name, tool, number, holder, true) })
                    })
                    .collect();
                // The walk of 22 Dec: the job's tools are listed T1 first,
                // not newest first; a tool with no number goes last.
                rows.sort_by_key(|r| r.number.unwrap_or(u32::MAX));
                rows
            }
            ToolSource::Catalog => {
                let mine = self.tool_list.mine.tools();
                // The document's tool of that name, and its number.
                let held = |n: &str| (model::find_by_name(&self.world, n).is_some(), numbers.iter().find(|(name, _)| name == n).map(|(_, t)| *t));
                // Flow v2 slice 35: the user's own tools stand before the shipped ones.
                let own = mine.iter().map(|t| {
                    let holder = super::list::holder::read(t.body.clone());
                    let (in_doc, number) = held(&t.name);
                    let differs = in_doc && super::pick::differs(self, &t.name, &t.tool, Some(t));
                    ToolRow { mine: true, differs, ..row(t.name.clone(), t.tool.clone(), number, holder, in_doc) }
                });
                let shipped = tools::offered().into_iter().filter(|(_, t)| crate::machine_modes::tool_kind_offered(&self.world, t.kind)).map(|(n, t)| {
                    let (in_doc, number) = held(n);
                    let differs = in_doc && super::pick::differs(self, n, &t, None);
                    ToolRow { differs, ..row(n.to_owned(), t, number, None, in_doc) }
                });
                own.chain(shipped).map(|mut r| {
                    if r.differs {
                        r.number = None;
                    } else if r.in_document {
                        r.on = on_machine(&r.name);
                    }
                    r
                }).collect()
            }
            ToolSource::Library => Vec::new(),
        }
    }

    /// The rows of `source` and the rows that match `query`.
    pub(crate) fn tool_hits(&mut self, source: ToolSource, query: &str) -> Rc<ToolHits> {
        let at = (self.doc_version, source);
        if self.tool_list.read_at != Some(at) {
            let rows = self.read_tool_rows(source);
            let c = &mut self.tool_list;
            c.builds.reads = c.builds.reads.saturating_add(1);
            c.read_at = Some(at);
            if *c.rows != rows {
                c.rows = Rc::new(rows);
                c.rev = c.rev.saturating_add(1);
            }
        }
        let unit = self.units();
        let c = &mut self.tool_list;
        let key = (c.rev, query.to_owned(), unit);
        if let Some((k, h)) = &c.hits
            && *k == key
        {
            return Rc::clone(h);
        }
        c.builds.hits = c.builds.hits.saturating_add(1);
        let q = Query::parse(query);
        let hits: Vec<usize> = c
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.matches(&q, unit, r.number)
                    || (source == ToolSource::Catalog && r.on.iter().any(|(_, _, n)| r.matches(&q, unit, *n)))
            })
            .map(|(i, _)| i)
            .collect();
        let h = Rc::new(ToolHits { rows: Rc::clone(&c.rows), hits });
        c.hits = Some((key, Rc::clone(&h)));
        h
    }

    /// The indexes of the library components that match `query`.
    pub(crate) fn component_hits(&mut self, lib: &LoadedLibrary, query: &str) -> Rc<Vec<usize>> {
        let unit = self.units();
        let c = &mut self.tool_list;
        let key = (lib.generation, query.to_owned(), unit);
        if let Some((k, h)) = &c.library
            && *k == key
        {
            return Rc::clone(h);
        }
        c.builds.library_hits = c.builds.library_hits.saturating_add(1);
        let q = Query::parse(query);
        let hits: Vec<usize> = lib
            .all
            .iter()
            .enumerate()
            .filter(|(_, l)| !(l.is_builtin() && tools::withdrawn(l.component.name())))
            .filter(|(_, l)| {
                if q.is_empty() {
                    return true;
                }
                let comp = &l.component;
                let (machine, tool) = sides(comp);
                let text = haystack([comp.name(), comp.id(), kind_text(comp), machine.as_str(), tool.as_str()]);
                let d = match comp.kind() {
                    ComponentKind::CuttingItem(CuttingItem::Solid { tool, .. }) => vec![tool.diameter, tool.shank_d],
                    _ => Vec::new(),
                };
                q.matches(&Facts { text: &text, diameters_mm: &d, number: None }, unit)
            })
            .map(|(i, _)| i)
            .collect();
        let h = Rc::new(hits);
        c.library = Some((key, Rc::clone(&h)));
        h
    }
}
