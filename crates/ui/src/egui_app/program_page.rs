//! Flow slice 28 (flow v1 2.8, flow v2 4.4): the program row of the Browser
//! and its page in Properties. After a post the Browser shows the program
//! after the last setup that it holds, one row for each posted file (flow
//! slice 46), with its word: "Posted", or "Out of date" when an input of its
//! own setups moved since, and "Not checked" until the text of a post now was
//! compared with it. Its page has the band, a find field (a text finds
//! the next line that holds it; a number and Enter goes to that line), the
//! listing, and Close and "Post again…". A click on a line marks its move in
//! the view (`PostView::line`, the path of the G-code window). The record is
//! the post's own, in memory (`programs::PostRecord`); nothing here is a command.
//! Provenance: our own design notes (flow v1 2.8) over the SolidCraft kit's
//! banner, search field and table; no HSMWorks material consulted.

use egui::{Id, Label, RichText, ScrollArea, Sense, Ui, Vec2};
use solidcraft_ui_kit::AssistantTone;

use crate::programs::Word;
use crate::state::{PostView, State, UiTarget};

use super::browser_tree::{Leaf, push_row};
use super::icons::Icon;
use super::layout::kit_button;
use super::tree_rows;
use super::tree_state::{RowState, Tone};

/// The program row's words (flow v1 2.10).
pub(crate) const POSTED: &str = "Posted";
pub(crate) const OUT_OF_DATE: &str = "Out of date";
/// The document moved, and the text of a post now is not compared yet.
pub(crate) const NOT_CHECKED: &str = "Not checked";
/// The find field's hint, also its accessible name.
pub(crate) const FIND_HINT: &str = "Find, or type a line number";
/// The footer's measured height (`layout::band_reserve`).
const FOOTER: &str = "program_page_footer";
/// The find field's text and whether its last search missed (view state).
const FIND_ID: &str = "program-page-find";
/// A line that the listing scrolls into view on its next pass.
const REVEAL_ID: &str = "program-page-reveal";

/// What the row and the page say of the last post.
struct Facts {
    name: String,
    lines: usize,
    at: String,
    word: Word,
    /// Issues rows to review now, and whether a check did not run at the post.
    review: usize,
    partial: bool,
}

fn facts(state: &State) -> Option<Facts> {
    facts_of(state, state.post_view.as_ref()?)
}

fn facts_of(state: &State, view: &PostView) -> Option<Facts> {
    let record = view.record.as_ref()?;
    let name = view.path.file_name().map_or_else(|| view.path.display().to_string(), |n| n.to_string_lossy().into_owned());
    // One entry per program line (`posting::Posted::line_pos`).
    let review = super::issues_card::rows::Counts::from_rows(&super::issues_card::rows::collect(state)).review;
    Some(Facts { name, lines: view.line_pos.len(), at: record.ago(), word: record.word(state), review, partial: view.not_judged.is_some() })
}

/// The program rows whose last setup is `after` (`""`: the implicit one, and
/// each program whose setups are gone), at the setups' level; none before the
/// first post of this document.
pub(super) fn rows(state: &State, t: &UiTarget, after: &str, rows: &mut Vec<tree_rows::Row>, leaves: &mut Vec<Leaf>) {
    let names = camcraft_app::setup::names(&state.world);
    let shown = state.post_view.as_ref().map(|v| v.path.as_path());
    let programs = state.programs();
    let several = programs.len() > 1;
    for view in programs {
        let setups = view.record.as_ref().map(|r| r.setups.as_slice()).unwrap_or_default();
        if names.iter().rfind(|n| setups.contains(n)).map_or("", String::as_str) != after {
            continue;
        }
        let Some(f) = facts_of(state, view) else { continue };
        let selected = matches!(t, UiTarget::Program) && shown == Some(view.path.as_path());
        // The row cuts a long name at its end, and there the files of one job
        // differ: with more programs the setup stands first.
        let label = if several { format!("{} \u{b7} {}", setups.join(", "), f.name) } else { f.name.clone() };
        push_row(rows, leaves, label, String::new(), tree_rows::Kind::Section, Some(Icon::Post), selected, false, 0, Leaf::Program(view.path.clone()));
        let (word, tone, glyph) = match f.word {
            Word::Posted => (POSTED, Tone::Quiet, Icon::BadgeOk),
            Word::OutOfDate => (OUT_OF_DATE, Tone::Warn, Icon::BadgeStale),
            Word::NotChecked => (NOT_CHECKED, Tone::Warn, Icon::BadgeStale),
        };
        if let Some(row) = rows.last_mut() {
            row.state = Some(RowState { word, tone, glyph: Some(glyph), hover: format!("Program {} \u{b7} {} lines \u{b7} {}", f.name, f.lines, f.at) });
            // With more setups the row says which ones the file holds.
            if names.len() > 1 {
                let post = super::panes::status_chips::setup_post_words(&state.world, setups.first().map(String::as_str)).replace(" (built-in)", "");
                row.subtitle = if several { post } else { format!("{} \u{b7} {post}", setups.join(", ")) };
            }
        }
    }
}

/// Where the find field sends the cursor. On Enter a number goes to that
/// line (1-based, as the gutter counts) and a text to the next line after
/// `from` that holds it; while typing, a text finds the first line from
/// `from` on. Both wrap at the end; case does not count.
pub(crate) fn find(program: &str, text: &str, from: usize, enter: bool) -> Option<usize> {
    let text = text.trim();
    let count = program.lines().count();
    if text.is_empty() || count == 0 {
        return None;
    }
    if let Ok(n) = text.parse::<usize>() {
        if !enter {
            return None;
        }
        // The number that the user sees: the block number where the
        // program has its own, else the line counted from 1.
        if own_numbers(program) {
            let block = program.lines().position(|l| l.split_whitespace().next().and_then(|t| t.parse::<usize>().ok()) == Some(n));
            return Some(block.unwrap_or(count - 1));
        }
        return Some(n.saturating_sub(1).min(count - 1));
    }
    let needle = text.to_lowercase();
    let start = (if enter { from.saturating_add(1) } else { from }) % count;
    let lines: Vec<(usize, &str)> = program.lines().enumerate().collect();
    let (after, before) = (lines.get(start..).unwrap_or_default(), lines.get(..start).unwrap_or_default());
    after.iter().chain(before).find(|(_, l)| l.to_lowercase().contains(&needle)).map(|(i, _)| *i)
}

/// Draw the Program page; false when there is no post to show (the caller
/// shows the Setup home).
pub(super) fn page(ui: &mut Ui, state: &mut State) -> bool {
    let Some(f) = facts(state) else { return false };
    header(ui, state, &f.name);
    band(ui, &f);
    let was = state.post_view.as_ref().map(|v| v.line);
    find_row(ui, state);
    let max_h = (ui.available_height() - super::layout::band_reserve(ui, FOOTER, 40.0)).max(80.0);
    if let Some(view) = state.post_view.as_mut() {
        listing(ui, &view.program, &mut view.line, max_h);
    }
    // A line of another setup is chosen: its setup is the one in the view.
    if state.post_view.as_ref().map(|v| v.line) != was {
        state.follow_shown_program();
    }
    footer(ui, state);
    // The band's "12 min ago" moves on while the page is open.
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(30));
    true
}

/// A glyph of the icon set, `size` square.
fn glyph(ui: &mut Ui, icon: Icon, size: f32, ink: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if let Some(set) = super::icons::IconSet::from_ctx(ui.ctx())
        && let Some(tex) = set.texture(icon)
    {
        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
        ui.painter().image(tex.id(), rect, uv, ink);
    }
}

/// The file name and the word "Program", as the operation page's header.
fn header(ui: &mut Ui, state: &mut State, name: &str) {
    ui.horizontal(|ui| {
        let ink = ui.visuals().text_color();
        glyph(ui, Icon::Post, 16.0, ink);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // The big listing window (with Trace) opens on request only.
            if kit_button(ui, true, false, OPEN_IN_WINDOW).on_hover_text("The listing in its own window, with Trace").clicked()
                && let Some(v) = state.post_view.as_mut()
            {
                v.open = true;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(Label::new(RichText::new(name).heading()).truncate());
                ui.label(RichText::new("Program").weak());
            });
        });
    });
}

/// The header button that opens the G-code window.
pub(crate) const OPEN_IN_WINDOW: &str = "Open in window";

/// The band: "Posted · 696 lines · 12 min ago", or "Out of date" with the same facts.
fn band(ui: &mut Ui, f: &Facts) {
    // A post with rows to review, or with a check that did not run, is not green.
    let (word, tone, icon) = match (f.word, f.review, f.partial) {
        (Word::OutOfDate, ..) => (OUT_OF_DATE.to_owned(), AssistantTone::Warning, Icon::BadgeStale),
        (Word::NotChecked, ..) => (format!("{NOT_CHECKED}: the document changed"), AssistantTone::Warning, Icon::BadgeStale),
        (Word::Posted, 0, false) => (POSTED.to_owned(), AssistantTone::Success, Icon::BadgeOk),
        (Word::Posted, 0, true) => (format!("{POSTED}, not every check ran"), AssistantTone::Warning, Icon::BadgeStale),
        (Word::Posted, n, _) => (format!("{POSTED} with {n} to review"), AssistantTone::Warning, Icon::BadgeStale),
    };
    solidcraft_ui_kit::banner(ui, tone, |ui| {
        ui.horizontal_wrapped(|ui| {
            let ink = ui.visuals().text_color();
            glyph(ui, icon, 14.0, ink);
            ui.label(RichText::new(word).strong());
            ui.label(format!("\u{b7} {} lines \u{b7} {}", f.lines, f.at));
        });
    });
}

/// The find field: what it finds becomes the cursor, and the listing scrolls to it.
fn find_row(ui: &mut Ui, state: &mut State) {
    let id = Id::unique(FIND_ID);
    let (mut text, mut miss) = ui.ctx().data(|d| d.get_temp::<(String, bool)>(id)).unwrap_or_default();
    let resp = solidcraft_ui_kit::search_field(ui, id.with("field"), &mut text, FIND_HINT);
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if (resp.changed() || enter)
        && let Some(view) = state.post_view.as_mut()
    {
        let to = find(&view.program, &text, view.line, enter);
        miss = to.is_none() && !text.trim().is_empty() && (enter || text.trim().parse::<usize>().is_err());
        if let Some(to) = to {
            view.line = to;
            ui.ctx().data_mut(|d| d.insert_temp(Id::unique(REVEAL_ID), to));
        }
        if enter {
            resp.request_focus();
        }
    }
    if miss {
        ui.label(RichText::new(format!("No line holds \u{201c}{}\u{201d}", text.trim())).weak());
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, (text, miss)));
}

/// The height of one listing row: a dense code list (the coordinator's
/// review of 23 Dec: 20 to 22 pt), denser than the kit's compact table row
/// (a kit gap: the kit has no code listing).
pub(crate) const ROW_H: f32 = 20.0;

/// Whether the program numbers its own blocks (Klartext: `0 BEGIN PGM`,
/// `1 BLK FORM`, ...): every line starts with a number, except the
/// indented lines that go on a block (`  Q339=+1`). Then the listing shows
/// only those numbers, and a typed number is a block number.
pub(crate) fn own_numbers(program: &str) -> bool {
    let mut any = false;
    for l in program.lines().filter(|l| !l.trim().is_empty() && !l.starts_with(char::is_whitespace)) {
        any = true;
        if l.split_whitespace().next().is_none_or(|t| t.parse::<u64>().is_err()) {
            return false;
        }
    }
    any
}

/// The listing: one dense monospace row for each line, the cursor line
/// marked; a line that does not fit shows in full on hover. With the
/// program's own block numbers there is no second number column. Only the
/// rows in view are built.
fn listing(ui: &mut Ui, program: &str, line: &mut usize, max_h: f32) {
    ui.scope(|ui| listing_in(ui, program, line, max_h));
}

/// [`listing`] in a font one step smaller than the page's monospace, so a
/// line of 40 characters fits the 296 pt card.
fn listing_in(ui: &mut Ui, program: &str, line: &mut usize, max_h: f32) {
    if let Some(f) = ui.style_mut().text_styles.get_mut(&egui::TextStyle::Monospace) {
        f.size = (f.size - 1.5).max(10.0);
    }
    let reveal_id = Id::unique(REVEAL_ID);
    let reveal = ui.ctx().data_mut(|d| d.remove_temp::<usize>(reveal_id));
    let lines: Vec<&str> = program.lines().collect();
    let n = lines.len();
    let own = own_numbers(program);
    let spans = super::gcode_highlight::spans_for(ui.ctx(), program);
    let mut clicked_line = None;
    let mut area = ScrollArea::vertical().id_salt("program-page-scroll").max_height(max_h).auto_shrink([false, false]);
    if let Some(r) = reveal {
        let spacing = ui.spacing().item_spacing.y;
        area = area.vertical_scroll_offset(((r as f32) * (ROW_H + spacing) - max_h / 2.0).max(0.0));
    }
    let sel = ui.visuals().selection.bg_fill;
    let dim = ui.visuals().weak_text_color();
    area.show_rows(ui, ROW_H, n, |ui, range| {
        for i in range {
            let ln = lines.get(i).copied().unwrap_or_default();
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::click());
            if i == *line {
                ui.painter().rect_filled(rect, 2.0, sel);
            }
            let mut x = rect.left() + 2.0;
            if !own {
                let g = ui.painter().layout_no_wrap(super::gcode_highlight::gutter_text(i + 1), egui::TextStyle::Monospace.resolve(ui.style()), dim);
                ui.painter().galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g.clone(), dim);
                x += g.size().x;
            }
            let empty = Vec::new();
            let job = super::gcode_highlight::row_job(ui, ln, spans.get(i).unwrap_or(&empty), false);
            let galley = ui.painter().layout_job(job);
            let cut = galley.size().x > rect.right() - x;
            ui.painter().with_clip_rect(rect).galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, dim);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Label, true, i == *line, ln));
            let resp = if cut { resp.on_hover_text(egui::RichText::new(ln).monospace()) } else { resp };
            if resp.clicked() {
                clicked_line = Some(i);
            }
        }
    });
    if let Some(i) = clicked_line {
        *line = i;
    }
}

/// The footer: the cursor line at the left, Close and "Post again…" at the right.
fn footer(ui: &mut Ui, state: &mut State) {
    let top = ui.cursor().min.y;
    // The number that the user sees: the block number where the program has its own.
    let at = state.post_view.as_ref().map(|v| {
        let own = v.program.lines().nth(v.line).filter(|_| own_numbers(&v.program)).and_then(|l| l.split_whitespace().next().filter(|t| t.parse::<u64>().is_ok()).map(str::to_owned));
        own.map_or_else(|| format!("Line {}", v.line + 1), |b| format!("Block {b}"))
    });
    let (close, again) = super::layout::pane_row(ui, |ui| {
        let row = egui::vec2(ui.available_width(), solidcraft_ui_kit::row_height().max(ui.spacing().interact_size.y));
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let again = kit_button(ui, true, false, "Post again\u{2026}").on_hover_text("Open the Post window for this document").clicked();
            let close = kit_button(ui, true, false, "Close").on_hover_text("Close this page").clicked();
            ui.add(Label::new(RichText::new(at.as_deref().unwrap_or("Line 1")).small().weak()).truncate());
            (close, again)
        })
        .inner
    });
    super::layout::note_band(ui, FOOTER, ui.min_rect().bottom() - top + ui.spacing().item_spacing.y);
    if close {
        state.close_property_editor();
    }
    if again {
        crate::actions::post_program(state);
    }
}
