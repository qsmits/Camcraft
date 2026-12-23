//! The programs of the document in the Post window (flow slice 47a, flow v2
//! 4.4): while a post writes more than one file, a line for each with its state
//! and a button that writes only that file. The whole document is judged for it,
//! as for "Post": a refusal in another program still holds this one.
//! Provenance: our own design notes (flow v2 4.4); no vendor material.

use std::path::PathBuf;

use camcraft_app::posting::job;
use egui::{Align, Layout, RichText, Ui};
use solidcraft_ui_kit::{CheckStatus, check_status_line};

use super::post_verdict::Verdict;
use super::readiness;
use crate::egui_app::post_dialog::PostDialogState;
use crate::egui_app::program_page::{NOT_CHECKED, OUT_OF_DATE, POSTED};
use crate::programs::Word;
use crate::state::{CommandKind, State};

pub(crate) const TITLE: &str = "Programs";
pub(crate) const POST_ONE: &str = "Post only this";
pub(crate) const NOT_POSTED: &str = "Not posted";

/// The state of the program of `setups`.
pub(crate) fn word(state: &State, setups: &[String]) -> (CheckStatus, &'static str) {
    let programs = state.programs();
    let record = programs.iter().filter_map(|v| v.record.as_ref()).find(|r| r.setups == setups);
    match record.map(|r| r.word(state)) {
        None => (CheckStatus::Warning, NOT_POSTED),
        Some(Word::Posted) => (CheckStatus::Ok, POSTED),
        Some(Word::OutOfDate) => (CheckStatus::Warning, OUT_OF_DATE),
        Some(Word::NotChecked) => (CheckStatus::Warning, NOT_CHECKED),
    }
}

/// The lines, only while the document posts more than one program.
pub(crate) fn show(ui: &mut Ui, state: &mut State, dlg: &mut PostDialogState, verdict: &Verdict) {
    let planned = job::planned(&state.world);
    if planned.len() < 2 {
        return;
    }
    let ready = !readiness::holds(verdict) && *verdict != Verdict::Unapplied;
    let mut asked = None;
    ui.separator();
    ui.label(RichText::new(TITLE).strong());
    for setups in planned {
        let (status, word) = word(state, &setups);
        let name = setups.join(" + ");
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let tip = if ready { format!("Checks the whole document and writes only the file of {name}") } else { "The post is held: see the lines above".to_owned() };
                let button = ui.push_id(&name, |ui| crate::egui_app::layout::kit_button(ui, ready, false, POST_ONE)).inner;
                if button.on_hover_text(&tip).on_disabled_hover_text(tip).clicked() {
                    asked = Some(setups);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    check_status_line(ui, &format!("camcraft:post:program:{name}"), &format!("{name} \u{b7} {word}"), status);
                });
            });
        });
    }
    if let Some(setups) = asked {
        post_one(state, dlg, setups);
    }
}

/// The folder and the name of the window, as "Post" takes them.
fn post_one(state: &mut State, dlg: &mut PostDialogState, setups: Vec<String>) {
    let dir = dlg.target_dir.trim();
    let dir = if dir.is_empty() {
        crate::file_dialog::FileDialog::new().set_title("Post the program into").pick_folder()
    } else {
        Some(PathBuf::from(dir))
    };
    let Some(dir) = dir else { return };
    dlg.target_dir = dir.display().to_string();
    let name = Some(dlg.file_name.trim()).filter(|n| !n.is_empty()).unwrap_or("program");
    let path = dir.join(name);
    state.post_last_dir = Some(dir);
    state.post_last_name = Some(name.to_owned());
    state.pending.push_back(CommandKind::PostOneProgram(path, setups));
}
