//! Flow v2 slice 32: the footer parts that each library window shares: one
//! row of an item menu (New…, Import…, More), shut with its reason when it
//! cannot run, the line beside a shut primary action that says why, "Show the
//! file" (the system's file manager with the file selected) and the text
//! editor for a file of the user.
//! Provenance: our own glue over the SolidCraft kit's menu rows and note
//! text (flow v2 design 2.1 and 2.3); no HSMWorks material involved.

use std::path::Path;

use egui::{Align, Layout, Ui};
use solidcraft_ui_kit::{Text, text};

/// One row of an item menu. `why`: the reason that shuts it, if one does.
/// Returns whether it was picked.
pub(crate) fn entry(ui: &mut Ui, label: &str, why: Option<&str>) -> bool {
    let row = ui.add_enabled(why.is_none(), egui::Button::selectable(false, label));
    match why {
        Some(why) => row.on_disabled_hover_text(why).clicked(),
        None => row.clicked(),
    }
}

/// The line beside a shut primary action, at the right end of the footer's
/// left slot. It is drawn whole or not at all: on a narrow window the hover
/// of the action still says it.
pub(crate) fn reason(ui: &mut Ui, why: Option<&str>) {
    let Some(why) = why.filter(|w| !w.is_empty()) else { return };
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui.painter().layout_no_wrap(why.to_owned(), font, egui::Color32::PLACEHOLDER).size().x;
    if width + 2.0 * ui.spacing().item_spacing.x > ui.available_width() {
        return;
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| text(ui, why, Text::Inline));
}

/// The command that shows `path` in the system's file manager.
#[cfg(not(target_arch = "wasm32"))]
fn file_manager(path: &Path) -> std::process::Command {
    use std::process::Command;
    #[cfg(target_os = "macos")]
    let (program, args) = ("open", vec![std::ffi::OsString::from("-R"), path.into()]);
    #[cfg(target_os = "windows")]
    let (program, args) = {
        let mut select = std::ffi::OsString::from("/select,");
        select.push(path);
        ("explorer", vec![select])
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let (program, args) = ("xdg-open", vec![path.parent().unwrap_or(path).as_os_str().to_owned()]);
    let mut command = Command::new(program);
    command.args(args);
    command
}

/// The command that opens the file `path` in the program that the system
/// uses for it.
#[cfg(not(target_arch = "wasm32"))]
fn opener(path: &Path) -> std::process::Command {
    #[cfg(target_os = "macos")]
    // "-t": the text editor, also for an extension that no program takes.
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg("-t");
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("notepad");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(path);
    command
}

/// Show `path` in the system's file manager.
pub(crate) fn show_file(path: &Path) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    return run(path, file_manager);
    #[cfg(target_arch = "wasm32")]
    Err(format!("a browser has no file manager for {}", path.display()))
}

/// Open the text file `path` in the system's text editor.
pub(crate) fn open_file(path: &Path) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    return run(path, opener);
    #[cfg(target_arch = "wasm32")]
    Err(format!("a browser has no editor for {}", path.display()))
}

/// Start `program` on `path`. It runs on its own; no shell reads the path.
#[cfg(not(target_arch = "wasm32"))]
fn run(path: &Path, program: impl Fn(&Path) -> std::process::Command) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{} is not there any more", path.display()));
    }
    let mut child = program(path).spawn().map_err(|e| e.to_string())?;
    // Waited for on a thread of its own, so no dead process stays.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A path with a shell's own signs stays one argument, and a file that is
    /// gone starts no program.
    #[test]
    fn the_file_manager_gets_the_path_as_one_argument() {
        let path = Path::new("/shop/a & b; c/mill \"1\".mch");
        let command = file_manager(path);
        let last = command.get_args().last().expect("the path is an argument").to_string_lossy().into_owned();
        assert!(last.ends_with("a & b; c/mill \"1\".mch") || last.ends_with("a & b; c"), "{last}");
        assert_eq!(opener(path).get_args().last(), Some(path.as_os_str()));
        assert!(show_file(path).is_err_and(|why| why.contains("not there")));
        assert!(open_file(path).is_err_and(|why| why.contains("not there")));
    }
}
