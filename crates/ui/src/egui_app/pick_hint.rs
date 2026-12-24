//! Provenance: CamCraft's viewport pick modes and command feedback.
//! The line is paint only. The view underneath owns every pointer event.

use egui::{Align2, Context, FontId, Id, Rect, Ui};
use solidcraft_ui_kit::paint_anchored;

use crate::egui_app::{heights_key, theme};
use crate::interact::{self, Mods};
use crate::pick_collectors::{self, Collector};
use crate::start_exit_pick::StartExitRole;
use crate::state::{BoundaryPick, GeoPick, State};

fn prompt(state: &State) -> String {
    if state.look_at_plane_armed {
        return "Picking a work plane to look at".into();
    }
    if state.look_at_armed {
        return "Picking a face to look at".into();
    }
    let target = match pick_collectors::current(state) {
        Some(Collector::Axis) => return "Picking a direction for the work axis".into(),
        Some(Collector::Plane) => return "Picking faces for the work plane".into(),
        Some(Collector::Wcs) => return "Picking geometry for work zero".into(),
        Some(Collector::Points) => return "Picking three points for the plane".into(),
        Some(Collector::Cylinder) => return "Picking a cylinder for work zero".into(),
        Some(Collector::Origin) => return "Picking an origin for work zero".into(),
        Some(Collector::Locate) => return "Picking a face or point for a fixture mate".into(),
        Some(Collector::ModelAlign) => return "Picking geometry to align the model".into(),
        Some(Collector::TiltFace) => "a face for the tilted plane",
        Some(Collector::StartExit) => match state.op_ui.start_exit_pick {
            Some(StartExitRole::Exit) => "an exit point",
            _ => "a start point",
        },
        Some(Collector::HolePick) => "holes",
        Some(Collector::SheetTabs) => "tab positions",
        Some(Collector::Text) => return "Picking a position for text on the stock".into(),
        Some(Collector::WireSync) => "wire sync points",
        Some(Collector::StartHoles) => return "Picking wire start holes".into(),
        Some(Collector::WcsAnchor) => return "Picking an anchor for work zero".into(),
        Some(Collector::WcsCircle) => return "Picking a circle centre for work zero".into(),
        Some(Collector::Boundary) => match state.boundary_pick {
            Some(BoundaryPick::DoNotTouch) => "protected faces or edges",
            _ => "a boundary",
        },
        Some(Collector::Measure) => return "Picking geometry to measure".into(),
        None => match state.geo_pick {
            GeoPick::Face => "faces",
            GeoPick::Edge => "edges",
            GeoPick::Vertex => "vertices",
            GeoPick::Model => "models",
        },
    };
    if state.op_ui.name.is_empty() {
        format!("Picking {target}")
    } else {
        format!("Picking {target} for {}", state.op_label(&state.op_ui.name))
    }
}

/// A queued command may refuse the pick after this frame. Observe only
/// the next status write from the drain, never a previous error on the page.
#[derive(Clone, Copy)]
struct Notice {
    serial: u64,
    pending: bool,
    armed: bool,
    until: f64,
}

fn id() -> Id {
    Id::unique("viewport_pick_notice")
}

pub(in crate::egui_app) fn click(ctx: &Context, state: &mut State, p: [f32; 2], mods: Mods) {
    let count = state.pending.len();
    let accepted = crate::play_setup::pick_at(state, p, mods);
    let pending = state.pending.len() > count || state.edge_job.is_some();
    if accepted && !pending {
        ctx.data_mut(|d| d.remove::<Notice>(id()));
    } else {
        let notice = Notice {
            serial: state.status.serial(),
            pending,
            armed: interact::pick_armed(state),
            until: ctx.input(|i| i.time) + 4.0,
        };
        ctx.data_mut(|d| d.insert_temp(id(), notice));
    }
    ctx.request_repaint();
}

fn refusal(ctx: &Context, state: &State, armed: bool) -> Option<String> {
    let mut notice = ctx.data(|d| d.get_temp::<Notice>(id()))?;
    let remaining = notice.until - ctx.input(|i| i.time);
    let serial = state.status.serial();
    if notice.pending && serial != notice.serial && state.feedback.as_ref().is_some_and(|(_, why)| why == state.status.as_str()) {
        notice.serial = serial;
        notice.pending = false;
        ctx.data_mut(|d| d.insert_temp(id(), notice));
    }
    if serial != notice.serial || remaining <= 0.0 || armed != notice.armed {
        ctx.data_mut(|d| d.remove::<Notice>(id()));
        return None;
    }
    if notice.pending {
        return None;
    }
    if let Ok(delay) = std::time::Duration::try_from_secs_f64(remaining) {
        ctx.request_repaint_after(delay);
    }
    let reason = state.status.as_str();
    if reason.contains("is a point") && reason.contains("faces or edge chains") {
        return Some("That’s a point. Pick a face or an edge.".into());
    }
    let reason = reason.strip_prefix("geometry selection not updated: ").unwrap_or(reason);
    Some(crate::pick_words::plain(reason).split_whitespace().collect::<Vec<_>>().join(" "))
}

pub(in crate::egui_app) fn paint_pick(ui: &Ui, pane: Rect, state: &State, cube: Option<Rect>, bar: Rect, key: Option<Rect>, font: &FontId) {
    let armed = interact::pick_armed(state);
    let line = match refusal(ui.ctx(), state, armed) {
        Some(reason) => reason,
        None if armed => prompt(state),
        None => return,
    };
    let pad = 8.0;
    let font = FontId::proportional(font.size.max(12.0));
    let pal = theme::current();
    let ink = heights_key::card_ink(&pal);
    let mut left = key.map_or(pane.left(), |r| r.right()) + pad;
    let mut right = cube.map_or(pane.right(), |r| r.left()) - pad;
    let mut top = pane.top() + pad;
    // On a very narrow view use the first free row below the corners.
    if right - left < 150.0 {
        top = key.into_iter().chain(cube).fold(top, |y, r| y.max(r.bottom() + pad));
        left = pane.left() + pad;
        right = pane.right() - pad;
    }
    let width = right - left - 2.0 * pad;
    let suffix = if armed { " · Esc to stop" } else { "" };
    let measure = |text: &str| ui.painter().layout_no_wrap(text.to_owned(), font.clone(), ink.text).size();
    let mut text = format!("{line}{suffix}");
    if measure(&text).x > width {
        // Keep the action and Escape visible even for a long operation name.
        let ends: Vec<_> = line.char_indices().map(|(i, _)| i).collect();
        let n = ends.partition_point(|&i| measure(&format!("{}…{suffix}", &line[..i])).x <= width);
        let Some(&end) = ends.get(n.saturating_sub(1)) else { return };
        text = format!("{}…{suffix}", &line[..end]);
    }
    let size = measure(&text) + egui::vec2(2.0 * pad, pad);
    let x = pane.center().x.max(left + size.x * 0.5).min(right - size.x * 0.5);
    let center = egui::pos2(x, top + size.y * 0.5);
    let card = Rect::from_center_size(center, size);
    if card.bottom() > pane.bottom() || card.intersects(bar) || size.x > right - left + 1.0 {
        return;
    }
    ui.painter().rect_filled(card, f32::from(pal.radius_window), ink.fill);
    paint_anchored(ui.painter(), center, Align2::CENTER_CENTER, text, font, ink.text);
}
