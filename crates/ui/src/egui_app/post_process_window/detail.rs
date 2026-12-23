//! #6571, flow v2 slice 33: the detail card of the post library: the
//! selected post's name, one about line, one verdict line, then the sections
//! "What it writes", "Options" and "Used by", on the kit's sections and value
//! rows. It reads the entry and queues nothing. A post that did not load
//! shows its reason in the card: it is the script's own diagnostic, not a
//! state of the document.
//! Provenance: our own layout over `camcraft_app::post_library` and the
//! SolidCraft kit; no HSMWorks material involved.

use egui::Ui;
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{CheckStatus, StatusTone, Text, check_status_line, section, status_line, text, value_row};

use camcraft_app::post_library::{PostEntry, PostSource};

use super::rows::{Row, WRITES};

/// What the card says with no post picked.
pub(crate) const NOTHING: &str = "Select a post to see what it writes.";

/// The card's content for `e` (its list row is `row`). `mismatch`: the reason
/// that it does not match the machine, if it does not. Why it cannot be used
/// stands beside the footer's primary action.
pub(super) fn draw(ui: &mut Ui, e: &PostEntry, row: &Row, mismatch: Option<&str>) {
    let t = Tokens::get();
    text(ui, &e.name, Text::Heading("post-name"));
    text(ui, &about(e, row), Text::Note("post-about"));
    if let PostSource::File(path) = &e.source {
        text(ui, &path.display().to_string(), Text::Note("post-file"));
    }
    let (line, status) = if row.missing {
        ("The file is not in the post folder", CheckStatus::Error)
    } else if e.problem.is_some() {
        ("The script does not load", CheckStatus::Error)
    } else if e.source == PostSource::Builtin {
        ("Shipped with CamCraft: its script loads", CheckStatus::Ok)
    } else {
        ("Your own script: it loads", CheckStatus::Ok)
    };
    check_status_line(ui, "post-verdict", line, status);
    if let Some(problem) = e.problem.as_ref().filter(|_| !row.missing) {
        status_line(ui, problem, StatusTone::Dim);
    }
    if let Some(mismatch) = mismatch.filter(|_| !row.missing) {
        status_line(ui, mismatch, StatusTone::Warning);
    }
    if !e.description.is_empty() {
        text(ui, &e.description, Text::Note("post-description"));
    }
    ui.add_space(t.space_4);
    if e.problem.is_none() {
        let said = |s: &str| if s.is_empty() { "not stated".to_owned() } else { s.to_owned() };
        section(ui, ("post-writes", &e.id), "What it writes", true, |ui| {
            value_row(ui, "Output", &said(row.cells.get(WRITES).map_or("", String::as_str)));
            value_row(ui, "Units", &said(&e.units));
            value_row(ui, "Serves", &said(&row.serves));
        });
        section(ui, ("post-options", &e.id), "Options", true, |ui| options(ui, e));
    }
    section(ui, ("post-used", &e.id), "Used by", true, |ui| {
        if row.used_by.is_empty() {
            text(ui, "No setup uses this post.", Text::Note("post-unused"));
        }
        for s in &row.used_by {
            value_row(ui, "Setup", s);
        }
    });
}

/// "source · serves kind · units", each where the post states it.
fn about(e: &PostEntry, row: &Row) -> String {
    let source = match &e.source {
        PostSource::Builtin => "Shipped",
        PostSource::File(_) => "Your script",
        PostSource::Session => "Held by this session only",
    };
    let serves = (!row.serves.is_empty()).then(|| format!("serves {}", row.serves));
    [Some(source.to_owned()), serves, (!e.units.is_empty()).then(|| e.units.clone())].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

fn options(ui: &mut Ui, e: &PostEntry) {
    if e.options.is_empty() {
        text(ui, "This post declares no options.", Text::Note("post-no-options"));
    }
    for o in &e.options {
        let label = if o.title.is_empty() { &o.key } else { &o.title };
        // The names are sentences: a value row would cut them.
        ui.add(egui::Label::new(label).wrap());
        text(ui, if o.description.is_empty() { &o.key } else { &o.description }, Text::Note(&format!("post-option-{}", o.key)));
    }
}
