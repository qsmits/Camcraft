//! #9759: a floating card is stored where it is drawn. The host draws a
//! float inside the workspace, but stores the origin where the card was
//! dropped and the size it had, so a card dropped low, or in a window that
//! then gets smaller, was stored under the window edge while it was drawn
//! inside: the stored place and the place under the pointer were two. Each
//! frame without a pressed pointer, a float whose drawn rect is not its
//! stored rect gets the drawn one (`SetFloatingRect`). A card below the view
//! (`below_view`) and a folded float keep their own law.
//! Provenance: our own code over the public API of the panel-layout crate;
//! no HSMWorks material involved.

use egui::{Rect, pos2, vec2};
use solidcraft_panel_layout::{Mutation, Point, SectionLocation, Size, Zone};
use solidcraft_ui_kit::panel_runtime::egui_rect;

use super::below_view;
use super::engine::Engine;

/// Two rects within this distance are one.
const SAME: f32 = 1.0;

/// Store the drawn rect of each free float whose stored rect differs.
/// Gives whether it changed the layout (the cards are then prepared again).
pub(super) fn keep_drawn(engine: &mut Engine) -> Result<bool, String> {
    let Some(frame) = engine.frame() else { return Ok(false) };
    let mut steps = Vec::new();
    for s in &frame.layout.sections {
        if s.zone != Zone::Floating || s.collapsed || s.section.0 == below_view::SECTION_ID {
            continue;
        }
        let drawn = egui_rect(s.outer);
        let Some(section) = engine.layout().sections.iter().find(|x| x.id == s.section) else { continue };
        let SectionLocation::Floating { origin } = &section.location else { continue };
        let stored = Rect::from_min_size(pos2(origin.x, origin.y), vec2(section.size.width, section.size.height));
        if !drawn.is_finite() || !drawn.is_positive() || ((stored.min - drawn.min).length() <= SAME && (stored.size() - drawn.size()).length() <= SAME) {
            continue;
        }
        steps.push(Mutation::SetFloatingRect {
            section: s.section.clone(),
            origin: Point { x: drawn.min.x, y: drawn.min.y },
            size: Size { width: drawn.width(), height: drawn.height() },
        });
    }
    if steps.is_empty() {
        return Ok(false);
    }
    engine.apply(steps)?;
    Ok(true)
}
