//! Flow v2 slice 36 (after #3893 and #3897): the one tool editor. It stands
//! in the place of the detail card, beside the list, as fold sections: Tool
//! (name, type, number), Geometry, Holder, Cutting data and Details, with the
//! drawing at the right of the first three, where it stays in view while they
//! scroll. Small buttons under the heading go to the sections below the fold.
//! It has no tabs. The draft is the
//! window's own (`ToolLibraryView::editor`); the footer has Close editor,
//! Revert and Apply (`window`), and `leave` says what happens to a draft when
//! the user leaves.
//! Provenance: our own layout over the SolidCraft kit's sections (flow v2
//! design 2.4); no HSMWorks material involved.

use egui::{Align, Ui, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Button, CheckStatus, Text, check_status_line, section_count, text};

use super::{assembly_group, details_tab, help, preview, recipes_tab, tool_tab};
use crate::actions;
use crate::egui_app::browser_tree::kind_name;
use crate::egui_app::layout::field_find;
use crate::egui_app::library_view;
use crate::state::{EditorFace, State, ToolSection, UiTarget};

/// The width of the drawing beside the rows, and the least editor that has
/// room for it there (else it stands under Geometry).
const PREVIEW_W: f32 = 320.0;
/// The height of the drawing with its row of switches.
const PREVIEW_H: f32 = 330.0;
/// The drawing of a tool with a component stack: it stands over the table of
/// the stack, and both are in view on a small screen.
const PREVIEW_LOW: f32 = 230.0;
/// The sections that start below the fold: each has a button to go there.
const JUMPS: [ToolSection; 3] = [ToolSection::Holder, ToolSection::Cutting, ToolSection::Details];
pub(crate) const BESIDE: f32 = 640.0;
/// The choice of a shared tool, and the operation that gets the copy.
const GOES_TO: &str = "This edit goes to";
pub(crate) const COPY: &str = "A copy for one";
pub(crate) const COPY_FOR: &str = "Operation for the copy";
/// Its list: wider than a number field, for the name of an operation.
const COPY_FOR_W: f32 = 240.0;
/// The heading over the draft of a new tool.
pub(crate) const NEW: &str = "New tool";
/// The gap between the rows and the drawing.
const COL_GAP: f32 = 16.0;

/// The rows' and the drawing's widths in an editor `room` wide, or `None`
/// when the drawing stands under the rows.
#[must_use]
pub(crate) fn columns(room: f32) -> Option<(f32, f32)> {
    (room >= BESIDE).then_some((room - PREVIEW_W - COL_GAP, PREVIEW_W))
}

/// The heading of a section.
#[must_use]
pub(crate) const fn title(of: ToolSection) -> &'static str {
    match of {
        ToolSection::Tool => tool_tab::TOOL,
        ToolSection::Geometry => tool_tab::CUTTER,
        ToolSection::Holder => assembly_group::HEADING,
        ToolSection::Cutting => recipes_tab::TAB,
        ToolSection::Details => details_tab::TITLE,
    }
}

/// The accessible name of the button that goes to section `of`; it shows the
/// section's title.
#[must_use]
pub(crate) fn go_to(of: ToolSection) -> String {
    format!("Go to {}", title(of))
}

/// What the editor asks for after its draft is put back.
enum After {
    None,
    /// The open tool left the document (deleted or renamed).
    Gone,
    /// "Edit tool shape" on this tool.
    Shape(String),
}

/// Draw the editor in the room of the detail card. The draft is swapped into
/// `tool_ui` only while it is drawn (`with_library_draft`).
pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    // #7414: a door asked for one row: the section focuses it as it draws.
    // The request belongs to this tool's editor (#7202's owner model).
    if let Some(e) = state.tool_library.as_mut().and_then(|v| v.editor.as_mut())
        && let Some(field) = e.focus.take()
    {
        field_find::request_on(ui.ctx(), field, &find_page(&e.draft.name));
    }
    let (changed, fresh) = (state.library_draft_changed(), state.library_draft_is_new());
    let users = if fresh { Default::default() } else { state.tool_library.as_ref().and_then(|v| v.open_tool()).map(|n| super::tool_card::users(state, n)).unwrap_or_default() };
    let mut copy_for = state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).and_then(|e| e.copy_for.clone());
    // The editor is out of the state while it is drawn, so the choice is stated
    // beside it: the shape window and the stack read it there.
    let name = state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned).unwrap_or_default();
    state.set_copy_choice(&name, copy_for.as_deref());
    let from = state.pending.len();
    let after = state
        .with_library_draft(|state, face| {
            if !state.tool_ui.exists && !fresh {
                return After::Gone;
            }
            let name = state.tool_ui.name.clone();
            // #3895: the holder draft follows the tool before the preview
            // draws it (a turning tool has none).
            if crate::state::is_spun_kind(state.tool_ui.tool_kind()) {
                state.sync_tool_profile_ui();
            }
            let note = if fresh { String::new() } else { help::regeneration_note(state, &name, changed) };
            let mut shape = false;
            // Another tool, or a new one, starts at the top of the scroll.
            let salt = if fresh { "tool-editor-new".to_owned() } else { format!("tool-editor-{name}") };
            library_view::card::detail(ui, &salt, None, |ui| shape = content(ui, state, face, (&note, &users, &mut copy_for)));
            if shape { After::Shape(name) } else { After::None }
        })
        .unwrap_or(After::None);
    if let Some(e) = state.tool_library.as_mut().and_then(|v| v.editor.as_mut()) {
        e.copy_for.clone_from(&copy_for);
    }
    state.set_copy_choice(&name, copy_for.as_deref());
    state.redirect_to_copy(&name, from);
    match after {
        After::None => {}
        After::Gone => state.close_tool_in_library(),
        After::Shape(name) => open_shape(state, &name),
    }
}

/// The heading, then the sections. Gives whether "Edit tool shape" was clicked.
fn content(ui: &mut Ui, state: &mut State, face: &mut EditorFace, (note, users, copy_for): (&str, &[String], &mut Option<String>)) -> bool {
    // egui 0.37's scroll bar takes clicks over the right edge of the
    // content: keep the flush-right check boxes clear of it (#3384).
    crate::egui_app::layout::keep_scroll_gutter(ui, 120.0);
    let kind = kind_name(state.tool_ui.tool_kind());
    let about = match (state.tool_ui.exists, state.tool_ui.number) {
        (false, _) => format!("{kind} · {}", super::tool_card::NOT_YET),
        (true, 0) => format!("In project · {kind} · T?"),
        (true, n) => format!("In project · {kind} · T{n}"),
    };
    let heading = if state.tool_ui.exists { state.tool_ui.name.as_str() } else { NEW };
    text(ui, heading, Text::Heading("tool-editor-name"));
    text(ui, &about, Text::Note("tool-editor-about"));
    let wire = tool_tab::is_wire(state);
    let jump = jumps(ui, wire);
    goes_to(ui, users, copy_for);
    help::show(ui, note);
    // A field that never took the focus is named, as on the operation page.
    if let Some(field) = field_find::on_own_page(ui.ctx(), &find_page(&state.tool_ui.name)) {
        *state.status = format!("Field search: {field} did not take the focus");
    }
    let mut shape = false;
    let room = ui.available_width();
    // The table of a component stack needs the whole width: it stands under the
    // rows and the drawing.
    let split = columns(room).is_some() && state.tool_ui.exists && state.tool_library.as_ref().and_then(|v| v.stack.as_ref()).is_some_and(|s| s.tool == state.tool_ui.name && !s.links.is_empty());
    let mut rows = |ui: &mut Ui, state: &mut State, face: &mut EditorFace| {
        fold(ui, (&mut *face, jump), ToolSection::Tool, None, |ui| tool_tab::tool(ui, state));
        fold(ui, (&mut *face, jump), ToolSection::Geometry, None, |ui| shape = tool_tab::geometry(ui, state));
        // Flow slice 52g: an EDM wire has no holder, and no clamp check.
        if !wire {
            holder(ui, state, (face, jump), split);
        }
    };
    if let Some((rows_w, side)) = columns(room) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = COL_GAP;
            let left = ui.vertical(|ui| {
                ui.set_width(rows_w);
                rows(ui, state, face);
            });
            let height = left.response.rect.height();
            ui.vertical(|ui| {
                // The drawing goes along with the scroll as far as the rows
                // beside it reach.
                let hidden = ui.clip_rect().top() + Tokens::get().space_4 - ui.cursor().top();
                let high = if split { PREVIEW_LOW } else { PREVIEW_H };
                ui.add_space(hidden.min(height - high).max(0.0).round());
                drawing(ui, state, face, vec2(side, high));
            });
        });
    } else {
        rows(ui, state, face);
        drawing(ui, state, face, vec2(room, PREVIEW_H));
    }
    if split && face.is_open(ToolSection::Holder) {
        let top = ui.cursor().top();
        let table_end = ui
            .scope(|ui| {
                super::window::host_style(ui);
                assembly_group::parts(ui, state)
            })
            .inner;
        // The jump of such a tool ends on the table, with the drawing over it;
        // a table that has no room under it starts at the top of the view.
        if jump == Some(ToolSection::Holder) {
            let tall = table_end - top + PREVIEW_LOW > ui.clip_rect().height();
            let end = if tall { top } else { table_end + Tokens::get().space_12 };
            let at = egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), end..=end);
            ui.scroll_to_rect(at, Some(if tall { Align::TOP } else { Align::BOTTOM }));
        }
    }
    let records = Some(state.tool_ui.cutting.len()).filter(|n| *n > 0).map(|n| n.to_string());
    fold(ui, (&mut *face, jump), ToolSection::Cutting, records, |ui| recipes_tab::draw(ui, state));
    fold(ui, (face, jump), ToolSection::Details, None, |ui| details_tab::draw(ui, state));
    ui.add_space(Tokens::get().space_12);
    shape
}

/// The buttons to the sections below the fold. Gives the one that was clicked.
fn jumps(ui: &mut Ui, wire: bool) -> Option<ToolSection> {
    let mut to = None;
    ui.horizontal_wrapped(|ui| {
        for of in JUMPS.into_iter().filter(|s| !(wire && *s == ToolSection::Holder)) {
            let r = solidcraft_ui_kit::button(ui, title(of), Button::Small);
            if crate::egui_app::fields::named(r, &go_to(of)).clicked() {
                to = Some(of);
            }
        }
    });
    to
}

fn holder(ui: &mut Ui, state: &mut State, (face, jump): (&mut EditorFace, Option<ToolSection>), split: bool) {
    let picked = state.tool_profile_ui.library.clone();
    // The jump to a split section goes to its table, which `content` draws.
    let here = jump.filter(|to| !(split && *to == ToolSection::Holder));
    if jump == Some(ToolSection::Holder) {
        face.set_open(ToolSection::Holder, true);
    }
    fold(ui, (face, here), ToolSection::Holder, picked, |ui| assembly_group::draw(ui, state, split));
}

/// Where the edit of a shared tool goes (flow v2 2.5): every operation that
/// uses it, or a copy for one of them.
fn goes_to(ui: &mut Ui, users: &[String], copy_for: &mut Option<String>) {
    if users.len() < 2 {
        *copy_for = None;
        return;
    }
    let t = Tokens::get();
    check_status_line(ui, "tool-editor-users", &format!("Used by {} operations: {}", users.len(), users.join(", ")), CheckStatus::Warning);
    let mut one = usize::from(copy_for.is_some());
    let all = format!("All {} operations", users.len());
    ui.horizontal_wrapped(|ui| {
        ui.label(GOES_TO);
        solidcraft_ui_kit::segmented(ui, &mut one, &[all.as_str(), COPY], solidcraft_ui_kit::Segments { intrinsic: true, ..Default::default() });
    });
    if one == 1 {
        // A row of its own: beside the choice the name of the operation was
        // cut, and two of one kind read the same.
        let mut at = copy_for.as_ref().and_then(|c| users.iter().position(|u| u == c)).unwrap_or(0);
        let names: Vec<&str> = users.iter().map(String::as_str).collect();
        crate::egui_app::layout::prop_row_wide(ui, COPY_FOR, COPY_FOR_W, |ui| {
            let r = crate::egui_app::layout::kit_dropdown(ui, "tool-editor-copy-for", &mut at, &names, COPY_FOR_W);
            crate::egui_app::layout::name_by_row(ui, r)
        });
        *copy_for = users.get(at).cloned();
    } else {
        *copy_for = None;
    }
    ui.add_space(t.space_4);
}

/// One fold section; its open mark is the editor's (`EditorFace::open`), so a
/// door can open it. A section that `jump` names opens at the top of the view.
/// The rows are the dense form rows of CamCraft.
fn fold(ui: &mut Ui, (face, jump): (&mut EditorFace, Option<ToolSection>), of: ToolSection, badge: Option<String>, body: impl FnOnce(&mut Ui)) {
    if jump == Some(of) {
        face.set_open(of, true);
        ui.scroll_to_cursor(Some(Align::TOP));
    }
    let salt = ("tool-editor", title(of));
    let key = ui.make_persistent_id(salt);
    ui.ctx().data_mut(|d| d.insert_persisted(key, face.is_open(of)));
    section_count(ui, salt, title(of), true, badge, |ui| {
        super::window::host_style(ui);
        body(ui);
    });
    face.set_open(of, ui.ctx().data_mut(|d| d.get_persisted::<bool>(key)).unwrap_or(true));
}

fn drawing(ui: &mut Ui, state: &State, face: &mut EditorFace, size: egui::Vec2) {
    super::window::host_style(ui);
    ui.set_width(size.x);
    preview::draw(ui, state, face, size);
}

/// The field search's page key of `tool`'s editor: apart from the operation
/// pages, which use the operation's name.
fn find_page(tool: &str) -> String {
    format!("tool library: Tool tab: {tool}")
}

/// "Edit tool shape": the shape window edits through Properties' draft
/// (`tool_ui`), so when Properties shows another tool, it follows this one
/// first. Otherwise the two windows would show two tools in one draft.
fn open_shape(state: &mut State, name: &str) {
    if matches!(&state.ui_target, UiTarget::Tool(n) if !n.is_empty() && n != name) {
        actions::target(state, UiTarget::Tool(name.to_owned()));
    }
    actions::open_tool_shape_editor(state, name);
}
