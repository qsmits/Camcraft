//! #4334 (U8 of #3663): the frame of the tool library's editors. A header
//! with the way back to the list and the name (the tool, the holder or the
//! component), and the editor's footer: a hint on the left; Duplicate,
//! Cancel, Apply and (#7697) Delete on the tool editor. Flow v2 slice 34a:
//! the pages stand under the shared library frame's page switch, and a list
//! page has the item actions and Close in its footer (`window`).
//! #4338 (U12): a user holder in the holder form has Duplicate, Cancel and
//! Apply too, and the hint says how many tools Apply updates.
//! Provenance: our own dialog frame after the #3663 mock-ups and the egui
//! panel docs; no HSMWorks material involved.
//! #5958: the kit `Window` draws the title and the close button above
//! this header row, and this footer row stands in its footer band
//! (`window`).

use crate::egui_app::layout::button;
use egui::{Align, Button, Layout, RichText, Ui};

use crate::state::{ErrorScope, LibraryPage, State, ToolSource};
use camcraft_app::tools::ToolKind;

/// The way back from an editor to its list.
pub(crate) const BACK: &str = "‹ List";
/// The footer's button on a list page (the kit's own).
#[cfg(test)]
pub(crate) const CLOSE: &str = "Close";
/// #5958: the kit title row's close button: its AccessKit name is the
/// kit's `ui.close` word (`layout::kit_text`).
#[cfg(test)]
pub(crate) const CLOSE_WINDOW: &str = crate::egui_app::layout::KIT_CLOSE;
pub(crate) const DUPLICATE: &str = "Duplicate";
pub(crate) const CANCEL: &str = "Cancel";
pub(crate) const APPLY: &str = "Apply";
/// #7697: the tool editor's Delete - the one word the app uses for
/// `CommandKind::DeleteTool`, in Properties and in the Browser's old menu.
pub(crate) const DELETE: &str = "Delete";
/// #7697: its hover, and why it is dark when the document has no such tool.
const DELETE_HOVER: &str = "delete this tool from the document; it asks first, and the delete is one undo step";
const DELETE_NOT_OWNED: &str = "the document has no tool of this name";
/// The footer hints.
pub(crate) const HINT_LIBRARY: &str = "Click a document component to edit it.";
pub(crate) const HINT_APPLY: &str = "Apply is one undo step.";
pub(crate) const HINT_COMPONENT: &str = "Apply component changes each tool built from it in one undo step.";
pub(crate) const HINT_USER_HOLDER: &str = "Apply updates each tool that uses the holder. It is one undo step.";
/// The `frame_cost` names of the header and the footer (crates/ui/AGENTS.md "Frame cost").
pub(crate) const HEADER_SPAN: &str = "ui/tool_library.header";
pub(crate) const FOOTER_SPAN: &str = "ui/tool_library.footer";
/// What the tool editor's Duplicate does (#4340).
pub(crate) const DUPLICATE_TOOL_HINT: &str =
    "a new tool, copied from this tool as it is applied, with its holder and component stack (one undo step)";
/// Why the tool editor's Duplicate is disabled: the draft has unapplied
/// edits, which the copy would not carry (#4340).
pub(crate) const DUPLICATE_DIRTY: &str = "the draft has unapplied changes: Apply or Cancel them first";
/// #4506: the same, naming each draft that holds unapplied edits.
pub(crate) fn duplicate_dirty(drafts: &[&str]) -> String {
    if drafts.is_empty() {
        return DUPLICATE_DIRTY.to_owned();
    }
    format!("unapplied changes in {}: Apply or Cancel them first", drafts.join(", "))
}

/// What the window shows; the header and the footer follow it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Face {
    /// A list page: the tools (from a source) or the holders.
    List(LibraryPage, ToolSource),
    /// The tool editor: the name, the kind and the tool number (0: none).
    Tool { name: String, kind: ToolKind, number: u32 },
    /// The component editor, by the draft's name.
    Component(String),
    /// #4338: a user holder in the holder form: the draft's name and the
    /// count of the tools that use the holder.
    UserHolder { name: String, users: usize },
}

impl Face {
    /// An editor is open: the header offers the way back.
    pub(crate) fn has_back(&self) -> bool {
        !matches!(self, Face::List(..))
    }
}

/// What the user asked of the frame this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Page(LibraryPage),
    /// Flow v2 slice 34a: a tool page of the window, by its source.
    Source(ToolSource),
    Back,
    Close,
    Cancel,
    Apply,
    /// #4338: copy the open user holder as a new user holder; #4340: copy
    /// the open tool as a new tool.
    Duplicate,
    /// #7697: the open tool's Delete. It queues nothing itself: the question
    /// names the tool (`delete_prompt`), and only its confirm deletes.
    Delete,
}

/// The face of the open window, or `None` when it is closed.
#[must_use]
pub(crate) fn face(state: &State) -> Option<Face> {
    let v = state.tool_library.as_ref()?;
    if let Some(d) = &v.component_edit {
        // The count of users is the window's to fill (`body`).
        return Some(if d.shape.is_some() { Face::UserHolder { name: d.name.clone(), users: 0 } } else { Face::Component(d.name.clone()) });
    }
    Some(match v.page {
        LibraryPage::Tools => match &v.editor {
            Some(e) => Face::Tool { name: e.draft.name.clone(), kind: e.draft.tool_kind(), number: e.draft.number },
            None => Face::List(LibraryPage::Tools, v.source),
        },
        LibraryPage::Holders => Face::List(LibraryPage::Holders, v.source),
    })
}

/// The header row of an editor (and of the component list): the way back and
/// the name. The other list pages have none: the kit window names them.
pub(crate) fn header(ui: &mut Ui, face: &Face) -> Option<Ask> {
    let _s = crate::frame_cost::span(HEADER_SPAN);
    let mut ask = None;
    ui.horizontal(|ui| {
        if face.has_back() && button(ui, BACK).on_hover_text("back to the list; an unapplied draft is dropped").clicked() {
            ask = Some(Ask::Back);
        }
        match face {
            Face::List(..) => {
                if button(ui, BACK).on_hover_text("back to the tools").clicked() {
                    ask = Some(Ask::Back);
                }
                ui.label(title(ui, super::item_actions::COMPONENTS.trim_end_matches('…')));
            }
            Face::Tool { name, kind, number } => {
                ui.label(title(ui, name));
                let t = if *number > 0 { format!("T{number}") } else { "T?".to_owned() };
                ui.weak(format!("{} · {t}", super::super::browser_tree::kind_name(*kind)));
            }
            Face::Component(name) => {
                ui.label(title(ui, name));
                ui.weak("component");
            }
            Face::UserHolder { name, users } => {
                ui.label(title(ui, name));
                ui.weak(format!("holder · used by {}", super::holder_view::count(*users)));
            }
        }
    });
    ask
}

/// What the footer reads that the frame cannot: whether the component or
/// holder draft differs, and why the holder draft cannot be applied.
#[derive(Clone, Debug, Default)]
pub(crate) struct Draft {
    pub changed: bool,
    pub holder_refusal: Option<String>,
}

/// Whether the tool editor has a refusal to show under its page.
#[must_use]
pub(crate) fn shows_refusal(state: &State, face: &Face) -> bool {
    matches!(face, Face::Tool { .. }) && state.error_for(ErrorScope::Tool).is_some()
}

/// The tool editor's refusal, under its page (#5958: the kit's footer
/// band holds one row, the hint and the buttons). It says only that the
/// command was refused; the reason is a row of the Issues card (#6300).
pub(crate) fn refusal(ui: &mut Ui, state: &State) {
    super::super::issues_card::tool_library_reasons::refusal_word(ui, state);
}

/// The footer row in the kit's footer band: the hint on the left and the
/// face's buttons on the right.
pub(crate) fn footer(ui: &mut Ui, state: &State, face: &Face, draft: &Draft) -> Option<Ask> {
    let component_changed = draft.changed;
    let _s = crate::frame_cost::span(FOOTER_SPAN);
    let mut ask = None;
    ui.horizontal(|ui| {
        match face {
            Face::UserHolder { users, .. } if *users > 0 => {
                ui.weak(format!("Apply updates {}. It is one undo step.", super::holder_view::count(*users)));
            }
            _ => {
                ui.weak(hint(face));
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| match face {
            // The kit's own Close stands at the right of these pages.
            Face::List(..) => {}
            Face::Tool { name, .. } => {
                let refusal = tool_refusal(state);
                if primary(ui, APPLY, refusal.is_none())
                    .on_hover_text("write this draft to the tool (one undo step)")
                    .on_disabled_hover_text(refusal.as_deref().unwrap_or_default())
                    .clicked()
                {
                    ask = Some(Ask::Apply);
                }
                if button(ui, CANCEL).on_hover_text("drop the unapplied draft and go back to the list").clicked() {
                    ask = Some(Ask::Cancel);
                }
                let drafts = state.unapplied_drafts();
                if ui
                    .add_enabled(drafts.is_empty(), Button::new(DUPLICATE))
                    .on_hover_text(DUPLICATE_TOOL_HINT)
                    .on_disabled_hover_text(duplicate_dirty(&drafts))
                    .clicked()
                {
                    ask = Some(Ask::Duplicate);
                }
                // #7697: the delete of a DOCUMENT tool, offered only while
                // the document owns the name the editor shows.
                if ui
                    .add_enabled(super::owns_tool(state, name), Button::new(DELETE))
                    .on_hover_text(DELETE_HOVER)
                    .on_disabled_hover_text(DELETE_NOT_OWNED)
                    .clicked()
                {
                    ask = Some(Ask::Delete);
                }
            }
            Face::Component(_) => {
                if primary(ui, super::component_edit::APPLY, component_changed)
                    .on_hover_text("write this draft to the component and each tool built from it (one undo step)")
                    .on_disabled_hover_text("the draft does not differ from the component")
                    .clicked()
                {
                    ask = Some(Ask::Apply);
                }
                if button(ui, CANCEL).on_hover_text("drop the unapplied draft and go back to the list").clicked() {
                    ask = Some(Ask::Cancel);
                }
            }
            Face::UserHolder { .. } => {
                let why = draft.holder_refusal.clone().unwrap_or_else(|| "the draft does not differ from the holder".to_owned());
                if primary(ui, APPLY, component_changed && draft.holder_refusal.is_none())
                    .on_hover_text("write this draft to the holder and derive each tool that uses it again (one undo step)")
                    .on_disabled_hover_text(why)
                    .clicked()
                {
                    ask = Some(Ask::Apply);
                }
                if button(ui, CANCEL).on_hover_text("drop the unapplied draft and go back to the list").clicked() {
                    ask = Some(Ask::Cancel);
                }
                if button(ui, DUPLICATE).on_hover_text("a new user holder, copied from this holder as it is applied (one undo step)").clicked() {
                    ask = Some(Ask::Duplicate);
                }
            }
        });
    });
    ask
}

/// The footer's hint for `face`.
#[must_use]
pub(crate) fn hint(face: &Face) -> &'static str {
    match face {
        Face::List(..) => HINT_LIBRARY,
        Face::Tool { .. } => HINT_APPLY,
        Face::Component(_) => HINT_COMPONENT,
        Face::UserHolder { .. } => HINT_USER_HOLDER,
    }
}

/// The header's title: a little larger than the body text, in the body
/// ink (the theme's strong ink is not readable on every window fill).
fn title(ui: &Ui, text: &str) -> RichText {
    RichText::new(text).size(15.0).color(ui.visuals().text_color())
}

/// The primary button: filled with the theme's accent while enabled.
fn primary(ui: &mut Ui, label: &str, enabled: bool) -> egui::Response {
    // #655: the SolidCraft kit's primary button while enabled.
    if enabled {
        super::super::layout::kit_primary(ui, true, label)
    } else {
        super::super::layout::kit_button(ui, false, false, label)
    }
}

/// Why the tool editor's draft cannot be applied (a torch that states a
/// spindle speed), read from the window's draft.
fn tool_refusal(state: &State) -> Option<String> {
    let d = &state.tool_library.as_ref()?.editor.as_ref()?.draft;
    (d.tool_kind() == ToolKind::Waterjet).then(|| d.to_tool().torch_refusal()).flatten()
}
