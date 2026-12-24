//! #6570, flow v2 slice 31: what the library pages share (Machines, then
//! Workholding and the others):
//! the header row (search, source filter, the page's own controls at the
//! right), the split into list, count line and detail card, and a kit table
//! whose heads stay while its rows scroll. The caller owns its rows; this
//! module keeps only view state, so nothing here queues a command.
//! Provenance: our own glue over the SolidCraft kit's public controls; no
//! HSMWorks material involved.

use std::collections::BTreeSet;

use egui::{Align, Layout, Rect, ScrollArea, Ui, UiBuilder, pos2, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Column, Segments, Table, Text, named_control, search_field, segmented, table_custom, text};

pub(crate) mod card;
pub(crate) mod frame;
pub(crate) mod item_menu;
pub(crate) mod list;
pub(crate) mod sort;

/// A page at least this wide stands its detail beside the list; a narrower
/// one (a dock pane) stands it under the list.
const WIDE: f32 = 700.0;
/// The list's share of a wide page.
const LIST_SHARE: f32 = 0.573;
/// The search box's width in a wide header.
const SEARCH_W: f32 = 236.0;
/// The accessible name of the source filter when it folds to a drop-down.
const SOURCE: &str = "Show from";
/// What stands in the place of the source filter while the user searches.
pub(crate) const SEARCH_ALL: &str = "Search in all items";

/// What the user browses by: view state, never saved, never a command.
#[derive(Clone, Debug, Default)]
pub struct Browse {
    /// The search box's text.
    pub query: String,
    /// The picked source segment.
    pub source: usize,
    /// The sorted column.
    pub order: sort::Order,
    /// The open groups while nothing filters; `None` until the first draw.
    pub open: Option<BTreeSet<usize>>,
    /// The groups that the user closed while a filter is on.
    pub closed: BTreeSet<usize>,
    /// The next frame puts the cursor in the search box (the window opened
    /// on its library).
    pub focus: bool,
}

impl Browse {
    /// Whether the search box holds words.
    pub fn searches(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// The source that the rows come from: a search looks in all of them
    /// (the first segment of each library); the picked one is back when the
    /// box is empty.
    pub fn place(&self) -> usize {
        if self.searches() { 0 } else { self.source }
    }

    /// Whether the search or the source filter hides rows.
    pub fn filters(&self) -> bool {
        self.source != 0 || self.searches()
    }

    /// Whether `group` shows its rows: each group with a hit under a
    /// filter, else the groups that the user opened (`first` at the start).
    pub fn is_open(&mut self, group: usize, first: usize) -> bool {
        if self.filters() {
            return !self.closed.contains(&group);
        }
        self.open.get_or_insert_with(|| BTreeSet::from([first])).contains(&group)
    }

    /// Open or close `group`.
    pub fn set_open(&mut self, group: usize, open: bool) {
        if open {
            self.closed.remove(&group);
        } else {
            self.closed.insert(group);
        }
        if open || !self.filters() {
            let resting = self.open.get_or_insert_default();
            if open { resting.insert(group) } else { resting.remove(&group) };
        }
    }

    /// Drop the search and the source filter, so each row can show.
    pub fn show_all(&mut self) {
        self.query.clear();
        self.source = 0;
        self.closed.clear();
    }
}

/// Whether every word of `query` is in `text` (both lowered).
pub(crate) fn matches(text: &str, query: &str) -> bool {
    query.split_whitespace().all(|word| text.contains(word))
}

/// In the result of a search the favourites stand first, each part in its
/// order; a column that the user sorted by stays the order. For the rows, then
/// for the groups that hold them.
pub(crate) fn favourites_first<T>(browse: &Browse, items: &mut [T], starred: impl Fn(&T) -> bool) {
    if browse.searches() && browse.order.sort == solidcraft_ui_kit::Sort::Listed {
        items.sort_by_key(|i| !starred(i));
    }
}

/// The header: the search box and the source filter at the left, `trailing`
/// at the right (drawn right to left). A narrow page stacks them. `id` is
/// the page's own: two pages on the screen must not share it.
pub(crate) fn header(ui: &mut Ui, id: &str, hint: &str, sources: &[&str], browse: &mut Browse, trailing: impl FnOnce(&mut Ui)) {
    let t = Tokens::get();
    let size = vec2(ui.available_width(), t.control_height);
    let right = Layout::right_to_left(Align::Center);
    if size.x >= WIDE {
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = t.space_12;
            ui.allocate_ui(vec2(SEARCH_W, size.y), |ui| search(ui, id, hint, browse));
            filter(ui, sources, browse);
            ui.with_layout(right, trailing);
        });
    } else {
        search(ui, id, hint, browse);
        filter(ui, sources, browse);
        ui.allocate_ui_with_layout(size, right, trailing);
    }
}

/// The search box alone, for a list that is not on the shared page; `width`
/// points wide at most.
pub(crate) fn search_only(ui: &mut Ui, id: &str, hint: &str, query: &mut String, width: f32) {
    let mut browse = Browse { query: std::mem::take(query), ..Default::default() };
    let size = vec2(width.min(ui.available_width()), Tokens::get().control_height);
    ui.allocate_ui(size, |ui| search(ui, id, hint, &mut browse));
    *query = browse.query;
}

/// The search box. Escape clears it and stays in the window, so a press
/// that ends a search does not also close the window.
fn search(ui: &mut Ui, id: &str, hint: &str, browse: &mut Browse) {
    let r = search_field(ui, egui::Id::unique((id, "search")), &mut browse.query, hint);
    if std::mem::take(&mut browse.focus) {
        r.request_focus();
    }
    if (r.has_focus() || r.lost_focus())
        && !browse.query.is_empty()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        browse.show_hits();
        browse.query.clear();
    } else if r.changed() {
        browse.show_hits();
    }
}

impl Browse {
    /// A new search opens each group that has a hit.
    fn show_hits(&mut self) {
        self.closed.clear();
    }
}

fn filter(ui: &mut Ui, sources: &[&str], browse: &mut Browse) {
    // A page with one kind of row has no source to pick.
    if sources.is_empty() {
        return;
    }
    if browse.searches() {
        let size = vec2(ui.available_width().min(SEARCH_W), Tokens::get().control_height);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| text(ui, SEARCH_ALL, Text::Inline));
        return;
    }
    let config = Segments { intrinsic: true, primary: super::layout::choice_primary(ui, true), ..Default::default() };
    if named_control(ui, SOURCE, |ui| segmented(ui, &mut browse.source, sources, config)) {
        browse.show_hits();
    }
}

/// The places of a library page's parts under its header.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Split {
    /// The list's card.
    pub list: Rect,
    /// The one line under the list (the kit's `catalog_footer`).
    pub count: Rect,
    /// The detail card.
    pub detail: Rect,
    /// Whether the detail stands beside the list.
    pub wide: bool,
}

/// Split `page`: list and count at the left, detail at the right; a narrow
/// page stacks them. The detail takes the room that the list leaves.
pub(crate) fn split(ui: &Ui, page: Rect) -> Split {
    split_at(ui, page, LIST_SHARE)
}

/// The same with the list `share` of a wide page (an editor needs more room
/// than a detail card).
pub(crate) fn split_at(ui: &Ui, page: Rect, share: f32) -> Split {
    let gap = Tokens::get().space_16;
    let foot = solidcraft_ui_kit::catalog_footer_height(ui);
    let wide = page.width() >= WIDE;
    let left = if wide {
        Rect::from_min_size(page.min, vec2(((page.width() - gap) * share).round(), page.height()))
    } else {
        Rect::from_min_size(page.min, vec2(page.width(), (page.height() * 0.5).round()))
    };
    let foot_top = (left.bottom() - foot).max(left.top());
    let detail = if wide { pos2(left.right() + gap, page.top()) } else { pos2(page.left(), left.bottom()) };
    Split {
        list: Rect::from_min_max(left.min, pos2(left.right(), (foot_top - gap * 0.5).max(left.top()))),
        count: Rect::from_min_max(pos2(left.left(), foot_top), left.max),
        detail: Rect::from_min_max(detail, page.max.max(detail)),
        wide,
    }
}

/// Draw in `rect` without moving the caller's cursor.
pub(crate) fn place<R>(ui: &mut Ui, id: &str, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect).layout(Layout::top_down(Align::Min)));
    add(&mut child)
}

/// A column of a library table: its number (what [`sort::Order`] names), its
/// head and its kit column.
pub(crate) struct Head<'a> {
    pub number: usize,
    pub label: &'a str,
    pub column: Column<'a>,
}

/// A compact kit table that fills `rect`: its heads sort and stay while
/// `rows` scroll under them. With no row (`has_rows` is false) the kit shows
/// `empty` under the heads.
pub(crate) fn table(
    ui: &mut Ui,
    place: (&str, Rect),
    heads: Vec<Head<'_>>,
    order: &mut sort::Order,
    (has_rows, empty): (bool, &str),
    rows: impl FnOnce(&mut Ui, &mut Table<'_>),
) {
    table_or_more(ui, place, heads, order, (has_rows, empty, 0), rows);
}

/// The link of an empty list whose filters hide `n` rows.
pub(crate) fn more_words(n: usize) -> String {
    format!("{n} more without the filters")
}

/// [`table`] for a page with filters of its own: they hide `more` rows that
/// match, and an empty list says so in a link. Returns whether it was clicked:
/// the caller lifts its filters.
pub(crate) fn table_or_more(
    ui: &mut Ui,
    (id, rect): (&str, Rect),
    heads: Vec<Head<'_>>,
    order: &mut sort::Order,
    (has_rows, empty, more): (bool, &str, usize),
    rows: impl FnOnce(&mut Ui, &mut Table<'_>),
) -> bool {
    let mut lift = false;
    let own = !has_rows && more > 0;
    let t = Tokens::get();
    let (marks, columns): (Vec<(usize, &str)>, Vec<Column<'_>>) = heads.into_iter().map(|h| ((h.number, h.label), h.column)).unzip();
    // The kit's table card keeps a margin of its own: give it that room
    // outside `rect`, so the card's edge is the rect's.
    place(ui, id, rect.expand(t.space_12), |ui| {
        // A dock tab's style has solid scroll bars. A solid bar takes width
        // from the rows, and the table then scrolls sideways.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
        table_custom(ui, id, &columns, if own { "" } else { empty }, |ui, table| {
            table.compact();
            table.headers(ui, |ui, i| {
                if let Some((number, label)) = marks.get(i) {
                    sort::header(ui, order, *number, label);
                }
                true
            });
            if own {
                ui.add_space(t.space_8);
                ui.horizontal(|ui| {
                    ui.add_space(t.space_12);
                    text(ui, empty, Text::Inline);
                    lift = ui.link(more_words(more)).on_hover_text("Turn the filters of this list off").clicked();
                });
            }
            if !has_rows {
                return;
            }
            let width = ui.min_rect().width();
            let room = (rect.bottom() - 2.0 - ui.cursor().top()).max(table.row_height());
            ScrollArea::vertical().id_salt((id, "rows")).max_width(width).max_height(room).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                rows(ui, table);
            });
        });
    });
    lift
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filter_opens_each_group_and_the_resting_groups_come_back() {
        let mut b = Browse::default();
        assert!(b.is_open(2, 2) && !b.is_open(1, 2), "the first group is the open one");
        b.query = "haas".to_owned();
        assert!(b.is_open(1, 2) && b.is_open(2, 2), "a search opens each group with a hit");
        b.set_open(1, false);
        assert!(!b.is_open(1, 2), "the user can close one");
        b.show_hits();
        assert!(b.is_open(1, 2), "the next search opens it again");
        b.set_open(3, true);
        b.query.clear();
        assert!(b.is_open(2, 2) && b.is_open(3, 2) && !b.is_open(1, 2), "what the user opened stays, the rest folds");
        b.source = 1;
        assert!(b.filters() && b.is_open(1, 2), "a source is a filter too");
        b.show_all();
        assert!(!b.filters() && !b.is_open(1, 2));
    }

    #[test]
    fn a_search_looks_in_all_sources_and_the_picked_one_comes_back() {
        let mut b = Browse { source: 4, ..Default::default() };
        let mut rows = [("a", false), ("b", true), ("c", false), ("d", true)];
        favourites_first(&b, &mut rows, |r| r.1);
        assert_eq!((b.place(), rows[0].0), (4, "a"), "no search: the list keeps its order");
        b.query = "x".to_owned();
        assert_eq!(b.place(), 0);
        favourites_first(&b, &mut rows, |r| r.1);
        assert_eq!(rows.map(|r| r.0), ["b", "d", "a", "c"]);
        b.query = "  ".to_owned();
        assert_eq!(b.place(), 4, "blanks are no search");
    }

    #[test]
    fn a_query_matches_when_each_word_is_in_the_text() {
        let text = "haas vf-2\nmill\nxyz";
        assert!(matches(text, "") && matches(text, "vf haas") && matches(text, "  mill "));
        assert!(!matches(text, "haas lathe"));
    }
}
