//! Flow v2 slice 39 (design 2.5): a tool of the document is a copy of the
//! library's. Its source is the tool of the same name in My tools, else the
//! shipped one. The row says "differs from library" when the two are not the
//! same; "Update from library…" shows each value that differs, the document's
//! and the library's, with the operations that will need a new toolpath, and
//! only its confirm writes, as one undo step. The tool number is no part of
//! it: it belongs to the document.
//! Provenance: our own comparison of our own tool records; no HSMWorks
//! material involved.

use egui::{Id, Ui};
use solidcraft_ui_kit::{Action, Tone};

use camcraft_app::commands::AddTool;
use camcraft_app::tool_cutting_rows::material_label;
use camcraft_app::tool_library::LibraryTool;
use camcraft_app::tools::{self, Tool};
use camcraft_app::units::Unit;
use camcraft_app::{model, tool_body};

use super::shelf_rows::size;
use crate::egui_app::browser_tree::kind_name;
use crate::egui_app::kit_prompt::{self, Labels, Prompt};
use crate::state::{CommandKind, State};

/// The state word of such a row.
pub(crate) const DIFFERS: &str = "differs from library";
pub(crate) const UPDATE: &str = "Update from library…";
const NONE: &str = "No library tool has this name";
const SAME: &str = "It is the same as in the library";

/// The holder of a tool: the entry, its gauge length and the stick-out.
type Holder = Option<(String, f64, f64)>;

/// The library's tool that a copy came from.
pub(crate) enum Source {
    Mine(Box<LibraryTool>),
    Shipped(Box<Tool>),
}

impl Source {
    fn tool(&self) -> &Tool {
        match self {
            Self::Mine(t) => &t.tool,
            Self::Shipped(t) => t,
        }
    }

    fn words(&self) -> &'static str {
        match self {
            Self::Mine(_) => "My tools",
            Self::Shipped(_) => "Shipped",
        }
    }
}

/// The source of the document's tool `name`, if a library has one.
pub(crate) fn source(state: &State, mine: &[LibraryTool], name: &str) -> Option<Source> {
    if let Some(t) = mine.iter().find(|t| t.name == name) {
        return Some(Source::Mine(Box::new(t.clone())));
    }
    let (_, tool) = tools::catalog().into_iter().find(|(n, _)| *n == name)?;
    // A copy that was added on this machine has its speed held to the spindle.
    Some(Source::Shipped(Box::new(AddTool::catalog_tool_here(&state.world, name, &tool))))
}

fn holder_of(body: Option<camcraft_app::schema::ToolBody>) -> Holder {
    body.and_then(|b| b.library).map(|r| (r.entry, r.gauge_len, r.projection))
}

/// Whether the copy `tool` of the document is not what its library has.
pub(crate) fn differs(state: &State, mine: &[LibraryTool], name: &str, tool: &Tool) -> bool {
    match source(state, mine, name) {
        None => false,
        Some(Source::Mine(t)) => t.tool != *tool || holder_of(t.body.clone()) != stored_holder(state, name),
        // The machine of the document can have changed since the copy was made.
        Some(Source::Shipped(t)) => *t != *tool && tools::catalog().into_iter().all(|(n, raw)| n != name || raw != *tool),
    }
}

fn stored_holder(state: &State, name: &str) -> Holder {
    holder_of(model::find_by_name(&state.world, name).and_then(|e| tool_body::body_of(&state.world, &e)))
}

/// One value that differs: its name, the document's and the library's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    pub what: String,
    pub here: String,
    pub library: String,
}

/// Each value of `lib` that `here` does not have. A difference that has no row
/// of its own is still said, so the list is never empty for two tools that
/// are not the same.
pub(crate) fn changes(here: &Tool, lib: &Tool, u: Unit) -> Vec<Change> {
    let mut out = Vec::new();
    let mut add = |what: &str, a: String, b: String| {
        if a != b {
            out.push(Change { what: what.to_owned(), here: a, library: b });
        }
    };
    let mm = |v: f64| format!("{} {}", size(v, u), u.suffix());
    let stated = |v: Option<String>| v.unwrap_or_else(|| "not stated".to_owned());
    let speeds = |rpm: f64, feed: f64| format!("S {rpm:.0} · F {}", camcraft_app::units::len(feed, u, if u == Unit::Inches { 1 } else { 0 }));
    add("Type", kind_name(here.kind).to_owned(), kind_name(lib.kind).to_owned());
    add("Diameter", mm(here.diameter), mm(lib.diameter));
    add("Corner radius", mm(here.corner_r), mm(lib.corner_r));
    add("Point angle", format!("{}°", here.tip_angle), format!("{}°", lib.tip_angle));
    add("Pitch", mm(here.pitch), mm(lib.pitch));
    add("Width", mm(here.width), mm(lib.width));
    add("Nose radius", mm(here.nose_radius), mm(lib.nose_radius));
    add("Flute length", mm(here.flute_len), mm(lib.flute_len));
    add("Flutes", stated(here.flutes.map(|z| z.to_string())), stated(lib.flutes.map(|z| z.to_string())));
    add("Shank diameter", mm(here.shank_d), mm(lib.shank_d));
    add("Shank outside the holder", mm(here.shank_len), mm(lib.shank_len));
    add("Tool material", stated(here.tool_material.map(|m| m.label().to_owned())), stated(lib.tool_material.map(|m| m.label().to_owned())));
    add("Speed and feed", speeds(here.rpm, here.feed), speeds(lib.rpm, lib.feed));
    let row = |t: &Tool, m| t.cutting.iter().find(|r| r.material == m).map(|r| speeds(r.rpm, r.feed));
    let mut seen = Vec::new();
    for r in here.cutting.iter().chain(&lib.cutting) {
        if !seen.contains(&r.material) {
            seen.push(r.material);
            add(material_label(r.material), stated(row(here, r.material)), stated(row(lib, r.material)));
        }
    }
    let listed = |t: &Tool| Tool {
        kind: lib.kind,
        diameter: lib.diameter,
        corner_r: lib.corner_r,
        tip_angle: lib.tip_angle,
        pitch: lib.pitch,
        width: lib.width,
        nose_radius: lib.nose_radius,
        flute_len: lib.flute_len,
        flutes: lib.flutes,
        shank_d: lib.shank_d,
        shank_len: lib.shank_len,
        tool_material: lib.tool_material,
        rpm: lib.rpm,
        feed: lib.feed,
        cutting: lib.cutting.clone(),
        ..t.clone()
    };
    // What no row above can show: two rows that round to the same text, a
    // stepdown, the drawn form, the catalog facts.
    if listed(here) != *lib || (out.is_empty() && here != lib) {
        out.push(Change { what: "Other values".to_owned(), here: "of this document".to_owned(), library: "of the library".to_owned() });
    }
    out
}

fn holder_words(h: &Holder, u: Unit) -> String {
    h.as_ref().map_or_else(|| "none".to_owned(), |(n, g, p)| format!("{n} · gauge {} · stick-out {}", size(*g, u), size(*p, u)))
}

/// Why "Update from library…" waits for the document's tool `name`.
pub(super) fn shut(state: &mut State, name: &str) -> Option<&'static str> {
    let mine = state.tool_list.mine.tools();
    let tool = model::find_by_name(&state.world, name).and_then(|e| model::tool_of(&state.world, &e))?;
    if source(state, &mine, name).is_none() {
        return Some(NONE);
    }
    (!differs(state, &mine, name, &tool)).then_some(SAME)
}

/// The question of "Update from library…": the differences, then the confirm.
pub(super) fn confirm(ctx: &egui::Context, state: &mut State) {
    let Some(name) = state.tool_library.as_ref().and_then(|v| v.shelf.update.clone()) else { return };
    let mine = state.tool_list.mine.tools();
    let here = model::find_by_name(&state.world, &name).and_then(|e| model::tool_of(&state.world, &e));
    let (Some(here), Some(lib)) = (here, source(state, &mine, &name)) else {
        drop_question(state);
        return;
    };
    let u = state.units();
    let mut rows = changes(&here, lib.tool(), u);
    if let Source::Mine(t) = &lib {
        let (a, b) = (holder_words(&stored_holder(state, &name), u), holder_words(&holder_of(t.body.clone()), u));
        if a != b {
            rows.push(Change { what: "Holder".to_owned(), here: a, library: b });
        }
    }
    let users = super::tool_card::users(state, &name);
    let ok = kit_prompt::named("Update", std::slice::from_ref(&name));
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::CutRecipe);
    let answer = kit_prompt::ask(ctx, Id::unique("tool-update-prompt"), ("refresh", "Update from library", Tone::Info), &labels, keys, |ui| {
        table(ui, &rows, lib.words());
        ui.add_space(8.0);
        kit_prompt::message(ui, toolpaths(&users));
    });
    let Some(answer) = answer else { return };
    drop_question(state);
    if answer == Action::Ok {
        state.pending.push_back(match lib {
            Source::Mine(_) => CommandKind::UpdateFromMyTools(name),
            Source::Shipped(tool) => CommandKind::ChangeTool { name, tool: *tool },
        });
    }
}

/// What an update does to the operations.
#[must_use]
pub(crate) fn toolpaths(users: &[String]) -> String {
    if users.is_empty() { "No operation uses this tool.".to_owned() } else { format!("These operations will need a new toolpath: {}.", users.join(", ")) }
}

fn table(ui: &mut Ui, rows: &[Change], from: &str) {
    egui::ScrollArea::both().id_salt("tool-update-rows").max_height(280.0).show(ui, |ui| {
        egui::Grid::new("tool-update-values").num_columns(3).striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
            for head in ["Value", "This document", from] {
                ui.add(egui::Label::new(egui::RichText::new(head).weak()).extend());
            }
            ui.end_row();
            for r in rows {
                // The prompt cuts a plain label; a value is never cut.
                for cell in [&r.what, &r.here, &r.library] {
                    ui.add(egui::Label::new(cell).extend());
                }
                ui.end_row();
            }
        });
    });
}

fn drop_question(state: &mut State) {
    if let Some(v) = state.tool_library.as_mut() {
        v.shelf.update = None;
    }
}
