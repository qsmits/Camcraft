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
use camcraft_app::schema::{ToolAssembly, ToolBody};
use camcraft_app::{model, tool_assembly, tool_body, tool_cutter};

use super::shelf_rows::size;
use crate::egui_app::browser_tree::kind_name;
use crate::egui_app::kit_prompt::{self, Labels, Prompt};
use crate::state::{CommandKind, State};

/// The state word of such a row.
pub(crate) const DIFFERS: &str = "differs from library";
pub(crate) const UPDATE: &str = "Update from library…";
const NONE: &str = "No library tool has this name";
const SAME: &str = "It is the same as in the library";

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

/// Whether the copy `tool` of the document is not what its library has.
pub(crate) fn differs(state: &State, mine: &[LibraryTool], name: &str, tool: &Tool) -> bool {
    match source(state, mine, name) {
        None => false,
        Some(Source::Mine(t)) => t.tool != *tool || model::find_by_name(&state.world, name).is_some_and(|e| {
            t.body != tool_body::body_of(&state.world, &e)
                || t.cutter != tool_cutter::cutter_of(&state.world, &e)
                || t.assembly.as_ref().map(|a| &a.stack) != tool_assembly::assembly_of(&state.world, &e).as_ref()
        }),
        // The machine of the document can have changed since the copy was made.
        Some(Source::Shipped(t)) => *t != *tool && tools::catalog().into_iter().all(|(n, raw)| n != name || raw != *tool),
    }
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
    let stated = |v: Option<String>| v.unwrap_or_else(|| "not stated".to_owned());
    let length = |n: Option<f64>| stated(n.map(|v| format!("{v} mm")));
    let hand = |right: bool| if right { "Right".to_owned() } else { "Left".to_owned() };
    let yes = |flag: bool| if flag { "Yes".to_owned() } else { "No".to_owned() };
    // Two values that fall on the same display step must still be distinguishable.
    for (field, a, b) in [
        ("Diameter", here.diameter, lib.diameter),
        ("Corner radius", here.corner_r, lib.corner_r),
        ("Pitch", here.pitch, lib.pitch),
        ("Minimum pitch", here.pitch_min, lib.pitch_min),
        ("Width", here.width, lib.width),
        ("Nose radius", here.nose_radius, lib.nose_radius),
        ("Flute length", here.flute_len, lib.flute_len),
        ("Shank diameter", here.shank_d, lib.shank_d),
        ("Shank outside the holder", here.shank_len, lib.shank_len),
        ("Holder diameter", here.holder_d, lib.holder_d),
        ("Holder length", here.holder_len, lib.holder_len),
        ("Tip diameter", here.tip_diameter, lib.tip_diameter),
    ] {
        if a != b {
            let display = |v| format!("{} {}", size(v, u), u.suffix());
            if display(a) == display(b) {
                add(field, length(Some(a)), length(Some(b)));
            } else {
                add(field, display(a), display(b));
            }
        }
    }
    add("Type", kind_name(here.kind).to_owned(), kind_name(lib.kind).to_owned());
    add("Point angle", format!("{}°", here.tip_angle), format!("{}°", lib.tip_angle));
    add("Tip shape", here.tip_form.word().to_owned(), lib.tip_form.word().to_owned());
    add("Cutter hand", hand(here.cutter_hand.is_right()), hand(lib.cutter_hand.is_right()));
    add("Thread hand", hand(here.thread_hand.is_right()), hand(lib.thread_hand.is_right()));
    add("Thread form", here.thread_form.name().to_owned(), lib.thread_form.name().to_owned());
    add("Centre cutting", yes(here.center_cutting), yes(lib.center_cutting));
    add("Load by hand", yes(here.manual_load), yes(lib.manual_load));
    add("Maximum chip load per tooth", length(here.max_chip_load), length(lib.max_chip_load));
    add("Orientation", stated(here.orientation.map(|v| v.to_string())), stated(lib.orientation.map(|v| v.to_string())));
    add("Flutes", stated(here.flutes.map(|z| z.to_string())), stated(lib.flutes.map(|z| z.to_string())));
    add("Tool material", stated(here.tool_material.map(|m| m.label().to_owned())), stated(lib.tool_material.map(|m| m.label().to_owned())));
    add("Material group", here.material_group.clone(), lib.material_group.clone());
    let speeds = |rpm: f64, feed: f64| format!("S {rpm} · F {feed} mm/min");
    add("Speed and feed", speeds(here.rpm, here.feed), speeds(lib.rpm, lib.feed));
    let turning = |t: &Tool| stated(t.turning.as_ref().map(|d| {
        let limit = stated(d.max_rpm.map(|v| format!("{v} rpm")));
        format!("{} m/min · {} mm/rev · limit {limit}", d.vc, d.feed_per_rev)
    }));
    add("Turning", turning(here), turning(lib));
    let row = |t: &Tool, m| t.cutting.iter().find(|r| r.material == m && !r.is_recipe()).map(|r| {
        format!("{} · stepdown {} · stepover {}", speeds(r.rpm, r.feed), length(r.stepdown), length(r.stepover))
    });
    let mut seen = Vec::new();
    for r in here.cutting.iter().chain(&lib.cutting) {
        if !seen.contains(&r.material) {
            seen.push(r.material);
            add(material_label(r.material), stated(row(here, r.material)), stated(row(lib, r.material)));
        }
    }
    let catalogue = |t: &Tool| {
        let c = &t.catalog;
        [c.part_number.clone(), c.vendor.clone(), c.coating.clone(), c.helix_deg.map(|v| format!("Helix {v}°")), c.notes.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    };
    add("Catalogue", catalogue(here), catalogue(lib));
    let outline = |t: &Tool| t.outline.iter().map(|[x, y]| format!("X{x} Y{y} mm")).collect::<Vec<_>>().join(" · ");
    add("Outline", outline(here), outline(lib));
    let form = |t: &Tool| stated(t.form.as_ref().map(|f| {
        let points = f.points.iter().map(|[z, r, a]| format!("Z{z} R{r} arc {a}")).collect::<Vec<_>>().join(" · ");
        format!("Pilot {} mm · {points} mm", f.pilot_len)
    }));
    add("Form", form(here), form(lib));
    let indexable = |t: &Tool| stated(t.indexable.as_ref().map(|i| {
        let degrees = |d: Option<f64>| stated(d.map(|v| format!("{v}°")));
        format!("Ø{} to Ø{} mm · {} · depth {} mm · lead {} · ramp {} · {} seats · {} edges each · {} · {}",
            i.nominal_diameter, i.max_diameter, i.diameter_basis.label(), i.apmx,
            degrees(i.lead_angle_deg), degrees(i.max_ramp_angle_deg), i.occupied_seats, i.engaged_edges_per_insert,
            stated(i.insert_grade.clone()), stated(i.body_material.clone()))
    }));
    add("Indexable cutter", indexable(here), indexable(lib));
    if out.is_empty() && here != lib {
        out.push(Change { what: "Other values".to_owned(), here: "of this document".to_owned(), library: "of the library".to_owned() });
    }
    out
}

pub(super) fn holder_words(body: Option<&ToolBody>, tool: &Tool, u: Unit) -> String {
    // Without a separate body the holder can still be defined by the
    // cutter's own diameter and length. Show what the side view draws.
    let Some(b) = body else {
        return if tool.holder_d > 0.0 && tool.holder_len > 0.0 {
            format!("Ø{} × {} mm", tool.holder_d, tool.holder_len)
        } else {
            "No holder".to_owned()
        };
    };
    match &b.library {
        Some(r) => format!("{} · gauge {} · stick-out {} {}", r.entry, size(r.gauge_len, u), size(r.projection, u), u.suffix()),
        None => super::list::holder::read(Some(b.clone())).map(|r| r.name).unwrap_or_default(),
    }
}

/// ImportTools retains a fitted body and a drawn cutter when the source
/// omits them. A component stack, in contrast, follows the incoming tool.
fn geometry(state: &State, name: &str, tool: &Tool, lib: &Source, rows: &mut Vec<Change>) -> Vec<String> {
    let mut kept = Vec::new();
    let Some(e) = model::find_by_name(&state.world, name) else { return kept };
    let mine = match lib {
        Source::Mine(t) => Some(t),
        Source::Shipped(_) => None,
    };
    let body = tool_body::body_of(&state.world, &e);
    let incoming = mine.and_then(|t| t.body.as_ref());
    if body.as_ref() != incoming {
        let here = holder_words(body.as_ref(), tool, state.units());
        if incoming.is_none() {
            kept.push(format!("Holder stays fitted · {here}"));
        } else {
            let mut library = holder_words(incoming, lib.tool(), state.units());
            if library == here {
                library.push_str(" (different shape or setting)");
            }
            rows.push(Change { what: "Holder".to_owned(), here, library });
        }
    }
    let cutter = tool_cutter::cutter_of(&state.world, &e);
    let profile = mine.and_then(|t| t.cutter.as_ref());
    if cutter.as_ref() != profile {
        if profile.is_none() {
            kept.push("The drawn cutter profile stays.".to_owned());
        } else {
            let here = if cutter.is_some() { "Document profile" } else { "From dimensions" };
            rows.push(Change { what: "Cutter".into(), here: here.into(), library: "Library profile".into() });
        }
    }
    if let Some(t) = mine {
        let before = tool_assembly::assembly_of(&state.world, &e);
        let after = t.assembly.as_ref().map(|a| &a.stack);
        if before.as_ref() != after {
            let parts = |stack: Option<&ToolAssembly>| stack.map_or_else(|| "No stack".into(), |s| s.0.iter().map(|l| l.component.as_str()).collect::<Vec<_>>().join(", "));
            rows.push(Change { what: "Component stack".into(), here: parts(before.as_ref()), library: parts(after) });
        }
    }
    kept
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
    let kept = geometry(state, &name, &here, &lib, &mut rows);
    let update = !rows.is_empty();
    let users = super::tool_card::users(state, &name);
    let ok = kit_prompt::named("Update", std::slice::from_ref(&name));
    let labels = Labels { ok: if update { &ok } else { "Close" }, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::CutRecipe);
    let answer = kit_prompt::ask(ctx, Id::unique("tool-update-prompt"), ("refresh", "Update from library", Tone::Info), &labels, keys, |ui| {
        if update {
            table(ui, &rows, lib.words());
            ui.add_space(8.0);
            kit_prompt::message(ui, toolpaths(&users));
        } else {
            kit_prompt::message(ui, "There are no values to update.");
        }
        for line in kept {
            kit_prompt::message(ui, line);
        }
    });
    let Some(answer) = answer else { return };
    drop_question(state);
    if update && answer == Action::Ok {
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

pub(super) fn table(ui: &mut Ui, rows: &[Change], from: &str) {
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
