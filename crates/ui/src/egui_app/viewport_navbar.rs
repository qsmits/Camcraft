//! #5892: CamCraft's host of the SolidCraft kit's navigation bar
//! (`solidcraft_ui_kit::nav_bar`): the bar's slot catalogue (slot id = the
//! command-table id), the measured layout the pointer law and the furniture
//! share, the kit's `show`, and what each `NavAction` runs. The kit draws the
//! card, the buttons, the More menu and the Customise / Hide / Reset / Remove
//! context menu; this module only describes data and runs actions.
//!
//! Provenance: the kit's published component API (`nav_bar`, `navigation_bar`,
//! `nav_bar_layout`, pinned rev in `Cargo.toml`) used with the maintainers'
//! permission (decision 655); the slot table is our own.

use solidcraft_ui_kit::nav_bar::{self, Bar, BarLabels, ContextItem, Menu, NavAction, SlotView};
use solidcraft_ui_kit::nav_bar_layout::{BarLayout, measure};
use solidcraft_ui_kit::navigation_bar::{Catalogue, NavigationBar, Slot, find, install_catalogue};
use solidcraft_ui_kit::{NavigationIdle, NavigationKind};

use super::viewport_bar::{HINT_ROW, Nav, is_active, label, tooltip};
use super::viewport_toolbar as items;
use crate::state::State;

/// The Display button's slot id: the kit slot that opens the Display menu.
pub(crate) const DISPLAY: &str = "display";

const fn slot(id: &'static str, kind: NavigationKind, icon: &'static str, text: &'static str) -> Slot {
    Slot {
        id,
        kind,
        icon,
        label: text,
        description: text,
        command: None,
        needs_orbit: false,
        needs_pick: false,
        value_icons: &[],
    }
}

use NavigationKind::{Action, Separator, Tool, Toggle};

/// The slots, in the order the customiser lists them. Slot ids are the
/// command-table ids (`viewport_toolbar::id_of`), so the stored list is the
/// `viewportToolbar` preference as it was before the kit.
const SLOTS: &[Slot] = &[
    slot("view.front", Action, "view_front", "Front view"),
    slot("view.back", Action, "view_back", "Back view"),
    slot("view.left", Action, "view_left", "Left view"),
    slot("view.right", Action, "view_right", "Right view"),
    slot("view.top", Action, "view_top", "Top view"),
    slot("view.bottom", Action, "view_bottom", "Bottom view"),
    slot("view.iso", Action, "iso", "Isometric view"),
    slot("view.orbit", Tool, "orbit", "Orbit tool"),
    slot("view.pan", Tool, "pan", "Pan tool"),
    slot("view.zoom", Tool, "zoom", "Zoom tool"),
    slot("inspect.frame", Action, "fit", "Frame all"),
    slot("view.projection", Toggle, "perspective", "Switch projection"),
    slot("view.wireframe", Toggle, "wireframe", "Switch wireframe"),
    slot("inspect.paths", Toggle, "paths", "Show or hide toolpaths"),
    slot("operation.run", Action, "generate", "Generate toolpath"),
    slot("inspect.simulate", Toggle, "simulate", "Simulate toolpath"),
    slot("file.post", Action, "post", "Post program"),
    slot(DISPLAY, Toggle, "display", "Display menu"),
    slot("separator", Separator, "", "Separator"),
];

static HOST: Catalogue = Catalogue {
    slots: SLOTS,
    default_bar: &[
        "view.front",
        "view.top",
        "view.right",
        "view.iso",
        "view.orbit",
        "view.pan",
        "view.zoom",
        "inspect.frame",
        DISPLAY,
    ],
    value_menus: &[],
    icon_menus: &[],
    strong: &[],
};

/// Install the catalogue (once per process, before a bar is measured) and the
/// bar's icons.
pub(crate) fn install() {
    install_catalogue(&HOST);
    super::layout::ensure_kit_icons();
}

/// The icon names of the slots (tests: each has a master).
#[cfg(test)]
pub(crate) fn slot_icons() -> impl Iterator<Item = &'static str> {
    SLOTS.iter().map(|s| s.icon)
}

/// The Nav kind of a slot id; `None` for a separator or an unknown id.
#[must_use]
pub(crate) fn nav_of_slot(id: &str) -> Option<Nav> {
    if id == DISPLAY { Some(Nav::Display) } else { items::nav_of_id(id) }
}

/// The kit's stored bar for the person's `list`: their buttons, then Display.
fn prefs(list: Option<&[Nav]>) -> NavigationBar {
    install();
    // `None`: the person hid the bar - no slot, no bar.
    let mut slots: Vec<String> = Vec::new();
    if let Some(list) = list {
        slots.extend(list.iter().filter_map(|k| items::id_of(*k)).map(str::to_owned));
        slots.push(DISPLAY.to_owned());
    }
    // The bar stays at full strength: it floats over a view that the person
    // is turning, and the tests and screenshots read it at rest.
    NavigationBar { slots, idle: NavigationIdle::Always, ..NavigationBar::default() }
}

/// The kit's measured row on `pane` for `list`; the empty layout when no
/// button fits.
#[must_use]
pub(crate) fn layout(pane: egui::Rect, list: Option<&[Nav]>) -> BarLayout {
    let content = egui::Rect::from_min_max(pane.min, pane.max - egui::vec2(0.0, HINT_ROW));
    measure(content, &prefs(list), |_| true, |_| 0.0)
}

/// The bar's rect, or the empty rect where it would stand.
#[must_use]
pub(crate) fn bar_rect(pane: egui::Rect, list: Option<&[Nav]>) -> egui::Rect {
    let l = layout(pane, list);
    if l.rect.is_positive() {
        return l.rect;
    }
    let h = solidcraft_ui_kit::NavigationMetrics::for_size(solidcraft_ui_kit::NavigationSize::Regular).height();
    let bottom = pane.max.y - HINT_ROW - solidcraft_ui_kit::NAV_BOTTOM;
    egui::Rect::from_min_size(egui::pos2(pane.center().x, bottom - h), egui::vec2(0.0, h))
}

/// One slot as the kit draws it.
fn view<'a>(state: &State, list: &[String], id: &'a str, rect: egui::Rect, text: bool) -> SlotView<'a> {
    let (kind, icon) = find(id).map_or((NavigationKind::Action, ""), |s| (s.kind, s.icon));
    let nav = nav_of_slot(id);
    let name = nav.map_or("", label).to_owned();
    SlotView {
        index: list.iter().position(|s| s == id).unwrap_or(usize::MAX),
        id,
        kind,
        icon,
        text: name.clone(),
        name,
        tip: nav.map_or_else(String::new, |n| tooltip(n, state)),
        key: None,
        selected: nav.is_some_and(|n| is_active(state, n)),
        enabled: nav.is_none_or(|n| items::live(state, n)),
        hidden: false,
        show_text: text,
        rect,
        alias: None,
        dot: false,
        context: Vec::new(),
    }
}

/// Draw the bar for `pane` and run what the person chose. The pointer law
/// (`viewcube::Hud`) already keeps the press from the 3D view.
pub(crate) fn show(ui: &mut egui::Ui, state: &mut State, pane: egui::Rect, list: Option<&[Nav]>) {
    let l = layout(pane, list);
    if !l.rect.is_positive() {
        return;
    }
    let stored: Vec<String> = prefs(list).slots;
    let slots = l.slots.iter().map(|(s, r)| view(state, &stored, s.id, *r, l.labels)).collect();
    let overflow = l.overflow.iter().map(|s| view(state, &stored, s.id, egui::Rect::NOTHING, false)).collect();
    let bar = Bar {
        rect: l.rect,
        size: solidcraft_ui_kit::NavigationSize::Regular,
        edge: solidcraft_ui_kit::NavigationEdge::Bottom,
        idle: NavigationIdle::Always,
        active: false,
        slots,
        overflow,
        more: l.more,
        labels: BarLabels {
            more: "More view buttons".into(),
            customise: "Customise\u{2026}".into(),
            hide: "Hide".into(),
            reset: "Reset".into(),
            remove: "Remove".into(),
        },
    };
    // In its own area: the view's furniture is drawn under the dock's cards,
    // and the kit's widgets take the pointer only above them.
    let ctx = ui.ctx().clone();
    let action = egui::Area::new(egui::Id::NULL.with("viewport_navbar"))
        .order(egui::Order::Foreground)
        .fixed_pos(bar.rect.min)
        .constrain(false)
        .show(&ctx, |ui| {
            // A toolbar node for assistive tools, over the kit's buttons.
            // Allocating the bar's rect gives the area that extent, so the
            // pointer reaches the kit's widgets in it (not the view below).
            let toolbar = ui.allocate_rect(bar.rect, egui::Sense::hover());
            toolbar.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Toolbar, true, super::viewport_bar::PILL_LABEL));
            nav_bar::show(ui, &bar, |_| Menu::default())
        })
        .inner;
    if let Some(action) = action {
        eprintln!("DBG action {action:?}");
        run(state, &stored, &action);
    }
}

/// Run what the bar returned: a slot runs its command (the Display slot
/// toggles the Display menu); the context menu edits the person's set.
fn run(state: &mut State, stored: &[String], action: &NavAction) {
    match action {
        NavAction::Slot(id) => {
            if let Some(kind) = nav_of_slot(id) {
                items::press(state, kind);
            }
        }
        NavAction::Context(ContextItem::Customise) => {
            super::settings_window::open_at(state, super::settings_window::Section::Toolbar);
        }
        NavAction::Context(ContextItem::Hide) => {
            state.viewport_toolbar_hidden = true;
            state.status = String::from("viewport toolbar hidden: show it again in Settings > Viewport toolbar");
        }
        NavAction::Context(ContextItem::Reset) => items::reset(state),
        NavAction::Context(ContextItem::Remove(index)) => {
            if let Some(kind) = stored.get(*index).and_then(|id| nav_of_slot(id)).filter(|k| *k != Nav::Display) {
                items::remove(state, kind);
            }
        }
        NavAction::Item { .. } | NavAction::Percent { .. } => {}
    }
}
