//! Workholding library slice 42b: the editor of one of the user's own
//! entries, in the detail card's place (flow v2 2.4: the list stays, so the
//! user sees which entry is open). It edits the name, the note, the
//! zero-point system it fits (slice 42j) and, for a vise, a plate, an
//! accessory or a system, its figures. A new system starts here too. It is a library file edit:
//! "Save" writes the file (the figures held to their law first), "Close
//! editor" drops the draft. Nothing here changes the document.
//! Provenance: our own form over `camcraft_app::fixture_library` and the
//! SolidCraft kit's fields; no HSMWorks material involved.

use egui::{Rect, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{StatusTone, Text, status_line, text, text_field};

use camcraft_app::fixture_library::{self, Fits, ItemKind, LibraryError, LibraryItem, ZeroPointSystem, check_item};
use camcraft_app::units::Unit;

use super::rows::{Entry, What};
use crate::egui_app::fields::num_row;
use crate::egui_app::fixture_accessory_dialog::dims_grid;
use crate::egui_app::layout::{button, prop_row};
use crate::egui_app::library_view;
use crate::state::State;

/// The entry open in the editor.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    original: Option<std::sync::Arc<Entry>>,
    /// The name in the file now; empty for an item that is not in it yet.
    pub was: String,
    pub name: String,
    pub note: String,
    /// The figures; `None` for a saved mesh (name and note only).
    pub kind: Option<ItemKind>,
    /// The zero-point system it fits.
    pub fits: Option<Fits>,
    /// Why the last Save was refused.
    pub error: Option<String>,
}

impl Draft {
    #[must_use]
    pub fn of(e: &Entry) -> Self {
        let kind = match &e.what {
            What::Item(k) => Some(k.clone()),
            What::Mesh { .. } => None,
        };
        Self { original: Some(std::sync::Arc::new(e.clone())), was: e.name.clone(), name: e.name.clone(), note: e.note.clone().unwrap_or_default(), kind, fits: e.fits.clone(), error: None }
    }

    /// A new zero-point system (slice 42j): not in the file before Save.
    #[must_use]
    pub fn new_system() -> Self {
        let kind = Some(ItemKind::System(ZeroPointSystem::stud_and_key()));
        Self { original: None, was: String::new(), name: NEW_NAME.to_owned(), note: String::new(), kind, fits: None, error: None }
    }
}

/// The name a new system starts with.
pub(crate) const NEW_NAME: &str = "My zero-point system";

/// What the user asked for.
enum Act {
    Save,
    Reload,
    Close,
}

/// The width of the top view beside a system's form.
const SYSTEM_VIEW_W: f32 = 130.0;

/// Draw the editor in the detail card's place: the form in a scroll (a
/// system shows its top view beside it), and under it, always in view, why
/// the last Save was refused and the two buttons.
pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    let t = Tokens::get();
    let room = ui.available_rect_before_wrap();
    let refused = state.workholding.editor.as_ref().and_then(|d| d.error.clone());
    let foot = t.control_height + t.space_12 + if refused.is_some() { 2.0 * t.control_height } else { 0.0 };
    let edge = (room.bottom() - foot).max(room.top());
    let card = Rect::from_min_max(room.min, pos2(room.right(), edge));
    let system = match state.workholding.editor.as_ref().and_then(|d| d.kind.as_ref()) {
        Some(ItemKind::System(s)) => Some(*s),
        _ => None,
    };
    let view = system.filter(|_| card.width() > 3.0 * SYSTEM_VIEW_W);
    let beside = if view.is_some() { SYSTEM_VIEW_W + t.space_16 } else { 0.0 };
    library_view::place(ui, "workholding-editor-card", card, |ui| {
        library_view::card::detail(ui, "workholding-editor", None, |ui| {
            let w = ui.available_width() - beside;
            ui.vertical(|ui| {
                ui.set_width(w);
                form(ui, state);
            });
        });
    });
    if let Some(s) = &view {
        // Beside the form's scroll, so it stays while the form scrolls.
        let corner = pos2(card.right() - t.space_16 - SYSTEM_VIEW_W, card.top() + t.space_16);
        let at = Rect::from_min_max(corner, card.max);
        library_view::place(ui, "workholding-editor-view", at, |ui| super::top_view::system(ui, s, SYSTEM_VIEW_W));
    }
    let below = Rect::from_min_max(pos2(room.left(), edge + t.space_8), room.max);
    let act = library_view::place(ui, "workholding-editor-foot", below, |ui| {
        if let Some(why) = &refused {
            status_line(ui, why, StatusTone::Error);
        }
        ui.horizontal(|ui| {
            if button(ui, "Save").clicked() {
                return Some(Act::Save);
            }
            if refused.is_some()
                && state.workholding.editor.as_ref().is_some_and(|d| d.original.is_some())
                && crate::egui_app::layout::kit_danger(ui, true, "Discard edits and reload").clicked()
            {
                return Some(Act::Reload);
            }
            button(ui, "Close editor").clicked().then_some(Act::Close)
        })
        .inner
    });
    match act {
        Some(Act::Save) => save(state),
        Some(Act::Reload) => reload(state),
        Some(Act::Close) => state.workholding.editor = None,
        None => {}
    }
}

/// Only discard on an explicit request and a successful read.
fn reload(state: &mut State) {
    let Some(name) = state.workholding.editor.as_ref().map(|d| d.was.clone()) else { return };
    super::reread(state, Some(&name));
    if let Some(entry) = super::add::selected(state) {
        state.workholding.editor = Some(Draft::of(entry));
    } else if let Some(d) = state.workholding.editor.as_mut() {
        d.error = Some(format!("Cannot read '{name}'. Your edits are still here."));
    }
}

/// The rows of the draft.
fn form(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    let list = state.workholding.list.clone().unwrap_or_default();
    let Some(d) = state.workholding.editor.as_mut() else { return };
    let title = if d.was.is_empty() { "New zero-point system".to_owned() } else { format!("Edit {}", d.was) };
    text(ui, &title, Text::Heading("workholding-editor"));
    prop_row(ui, "Name", |ui| text_field(ui, &mut d.name, "Name"));
    prop_row(ui, "Note", |ui| text_field(ui, &mut d.note, "A note for this item"));
    match d.kind.as_mut() {
        Some(ItemKind::Vise(p)) => figures(ui, u, vec![("Jaw width", &mut p.jaw_width), ("Jaw height", &mut p.jaw_height), ("Opens", &mut p.max_opening), ("Length", &mut p.length), ("Width", &mut p.width), ("Base height", &mut p.base_height)]),
        Some(ItemKind::Plate(p)) => figures(ui, u, vec![("Length", &mut p.length), ("Width", &mut p.width), ("Thickness", &mut p.thickness), ("Pitch X", &mut p.pitch_x), ("Pitch Y", &mut p.pitch_y)]),
        Some(ItemKind::Accessory(a)) => dims_grid(ui, u, "workholding-figures", a, None),
        Some(ItemKind::Setup(st)) => figures(ui, u, st.above_jaws.as_mut().map(|a| ("Over the jaws", a)).into_iter().collect()),
        Some(ItemKind::System(s)) => super::system::form(ui, u, s),
        None => {}
    }
    if !matches!(d.kind, Some(ItemKind::System(_))) {
        super::system::fits_row(ui, &mut d.fits, &list);
    }
}

fn figures(ui: &mut Ui, u: Unit, rows: Vec<(&str, &mut f64)>) {
    for (label, v) in rows {
        prop_row(ui, label, |ui| num_row(ui, u, v));
    }
}

/// Save: the entry under its (new) name, the figures held to their law
/// first; a new name that the library holds already is refused by name.
fn save(state: &mut State) {
    let Some(d) = state.workholding.editor.clone() else { return };
    let name = d.name.trim().to_owned();
    let note = Some(d.note.trim().to_owned()).filter(|n| !n.is_empty());
    let done = state.fixture_library_path().and_then(|path| {
        let change = fixture_library::change_library(&path, |lib| {
            if let Some(original) = &d.original {
                original.check_original(lib)?;
            }
            if name != d.was && lib.has(&name) {
                return Err(LibraryError::Exists(vec![name.clone()]));
            }
            match &d.kind {
                Some(kind) => {
                    let item = LibraryItem { name: name.clone(), note, kind: kind.clone(), fits: d.fits.clone() };
                    check_item(&item).map_err(LibraryError::Refused)?;
                    lib.items.retain(|e| e.name != d.was);
                    lib.items.push(item);
                }
                None => {
                    let f = lib.fixtures.iter_mut().find(|f| f.name == d.was).ok_or_else(|| LibraryError::NotFound(d.was.clone()))?;
                    f.name.clone_from(&name);
                    f.note = note;
                    f.fits.clone_from(&d.fits);
                }
            }
            Ok(())
        });
        change.map_err(|e| e.to_string())
    });
    match done {
        Ok(()) => {
            state.workholding.editor = None;
            if d.was.is_empty() {
                // A new item is starred, and shows whatever the list shows now.
                super::star_added(state, std::slice::from_ref(&name));
                state.workholding.browse.show_all();
            }
            // Slice 42c: a renamed item keeps its star.
            let (was, now) = (format!("mine:{}", d.was), format!("mine:{name}"));
            if was != now && state.session_prefs.library.fixture_is_favorite(&was) {
                state.session_prefs.library.toggle_fixture(&was);
                state.session_prefs.library.star_fixture(&now);
                state.persist_prefs();
            }
            super::actions::finish(state, Ok(format!("Saved {name}")), Some(&name));
        }
        Err(why) => {
            if let Some(e) = state.workholding.editor.as_mut() {
                e.error = Some(why);
            }
        }
    }
}

#[test]
fn libs_red_s14_note_edit_cannot_restore_an_old_plate_thickness() {
    let dir = std::env::temp_dir().join(format!("camcraft-stale-plate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut state = State::new();
    state.fixture_lib_dir = Some(dir.clone());
    let path = state.fixture_library_path().unwrap();
    let mut plate = fixture_library::shipped().into_iter().find(|i| matches!(i.kind, ItemKind::Plate(_))).unwrap();
    plate.name = "Shop".into();
    fixture_library::add_item(&path, plate.clone(), false).unwrap();
    let entries = super::rows::catalogue(fixture_library::load_library(&path).unwrap());
    let mut draft = Draft::of(entries.iter().find(|e| !e.shipped).unwrap());
    draft.note = "Rack 2".into();
    state.workholding.editor = Some(draft);
    if let ItemKind::Plate(p) = &mut plate.kind {
        p.thickness += 5.0;
    }
    fixture_library::add_item(&path, plate.clone(), true).unwrap();
    save(&mut state);
    assert_eq!(fixture_library::load_library(&path).unwrap().items[0].kind, plate.kind);
    let kept = state.workholding.editor.as_ref().unwrap();
    assert!(kept.error.is_some());
    assert_eq!(kept.note, "Rack 2");
    reload(&mut state);
    let loaded = state.workholding.editor.as_ref().unwrap();
    assert_eq!(loaded.kind.as_ref(), Some(&plate.kind));
    assert!(loaded.error.is_none());
    let _ = std::fs::remove_dir_all(dir);
}
