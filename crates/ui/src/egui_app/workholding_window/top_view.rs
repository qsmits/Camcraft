//! Workholding library slice 42b: the top view of the detail card, to
//! scale: a vise's body (also a saved set-up's vise, 42e) and its two jaws at half the opening (the jaws lie
//! along X, the screw along Y, the fixed jaw at the back), a plate with its
//! hole grid, a saved shape's box. Drawn from the entry's figures with the
//! painter (rectangles and dots); nothing is derived from a mesh on a frame.
//! Provenance: our own drawing over the SolidCraft kit's tokens (CamCraft's
//! own view, flow v2 6.1); no HSMWorks material involved.

use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Text, text};

use camcraft_app::fixture_library::ItemKind;

use super::rows::{Entry, What};

/// The most grid dots drawn (a large plate shows a sample of its grid).
const MAX_DOTS: usize = 400;

/// Draw the top view of `e` in a column `width` wide.
/// The stock as the fit holds it (slice 42d): its side along the jaws, its
/// side between them, whether the part is turned, and its size in words.
pub(super) struct Held {
    pub along: f64,
    pub across: f64,
    pub turned: bool,
    pub words: String,
}

/// Draw the top view of `e` in a column `width` wide; a vise shows `held`
/// between its jaws when the stock fits.
pub(super) fn draw(ui: &mut Ui, e: &Entry, width: f32, held: Option<&Held>) {
    let t = Tokens::get();
    ui.vertical(|ui| {
        ui.set_width(width);
        let (rect, _) = ui.allocate_exact_size(vec2(width, width * 1.2), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, f32::from(t.radius_md), t.panel);
        let ink = t.text_dim;
        let steel = Stroke::new(1.0, ink);
        let fill = t.panel_header;
        let caption = match (e.vise(), &e.what) {
            (Some(v), _) => {
                // X: across the jaws (the body width); Y: along the screw.
                // The jaws close on the held stock, else stand half open.
                let held = held.filter(|h| h.across <= v.max_opening && h.across > 0.0);
                let open = held.map_or(0.5 * v.max_opening, |h| h.across);
                // The drawing holds the stock too when it is wider than the vise.
                let wide = held.map_or(v.width, |h| h.along.max(v.width));
                let at = scale(rect, wide, v.length);
                let dx = 0.5 * (wide - v.width);
                at.rect(dx, 0.0, v.width, v.length, &p, fill, steel);
                let x0 = dx + 0.5 * (v.width - v.jaw_width);
                let back = 0.5 * v.length - 0.5 * open - v.jaw_thickness;
                at.rect(x0, back, v.jaw_width, v.jaw_thickness, &p, t.border, steel);
                at.rect(x0, back + v.jaw_thickness + open, v.jaw_width, v.jaw_thickness, &p, t.border, steel);
                if let Some(h) = held {
                    at.rect(0.5 * (wide - h.along), back + v.jaw_thickness, h.along, open, &p, t.accent_soft, Stroke::new(1.0, t.accent));
                }
                match held {
                    Some(h) if h.turned => format!("Top view · part turned 90° · stock {} between the jaws", h.words),
                    Some(h) => format!("Top view · stock {} between the jaws", h.words),
                    None => "Top view · fixed jaw at the back".to_owned(),
                }
            }
            (None, What::Item(ItemKind::Plate(pl))) => {
                let at = scale(rect, pl.length, pl.width);
                at.rect(0.0, 0.0, pl.length, pl.width, &p, fill, steel);
                let nx = holes(pl.length, pl.offset_x, pl.pitch_x);
                let ny = holes(pl.width, pl.offset_y, pl.pitch_y);
                for k in 0..(nx * ny).min(MAX_DOTS) {
                    let (i, j) = (k % nx.max(1), k / nx.max(1));
                    let c = at.point(pl.offset_x + i as f64 * pl.pitch_x, pl.offset_y + j as f64 * pl.pitch_y);
                    p.circle_filled(c, 1.5, ink);
                }
                "Top view · hole A1 at the front left".to_owned()
            }
            (None, What::Mesh { size, .. }) => {
                let at = scale(rect, size[0], size[1]);
                at.rect(0.0, 0.0, size[0], size[1], &p, fill, steel);
                "Top view · its box".to_owned()
            }
            (None, What::Item(_)) => "No top view for an accessory".to_owned(),
        };
        crate::egui_app::kit_window::wrap_text(ui);
        text(ui, &caption, Text::Note("workholding-top-view"));
    });
}

/// How many holes fit `span` from `offset` at `pitch`, at least one.
fn holes(span: f64, offset: f64, pitch: f64) -> usize {
    let n = ((span - 2.0 * offset) / pitch).floor();
    if n.is_finite() && n >= 0.0 { (n as usize).saturating_add(1).min(MAX_DOTS) } else { 1 }
}

/// Millimetres to points in the view: the item's box fitted in the rect
/// with a margin, centred; Y up the screen is the back.
struct Scale {
    origin: Pos2,
    k: f32,
    h: f64,
}

fn scale(rect: Rect, w: f64, h: f64) -> Scale {
    let room = rect.shrink(12.0);
    let (w, h) = (w.max(1e-3), h.max(1e-3));
    let k = (f64::from(room.width()) / w).min(f64::from(room.height()) / h) as f32;
    let size = vec2(w as f32 * k, h as f32 * k);
    Scale { origin: room.center() - size * 0.5, k, h }
}

impl Scale {
    fn point(&self, x: f64, y: f64) -> Pos2 {
        pos2(self.origin.x + x as f32 * self.k, self.origin.y + (self.h - y) as f32 * self.k)
    }

    #[allow(clippy::too_many_arguments)]
    fn rect(&self, x: f64, y: f64, w: f64, h: f64, p: &egui::Painter, fill: Color32, stroke: Stroke) {
        let r = Rect::from_two_pos(self.point(x, y), self.point(x + w, y + h));
        p.rect(r, 2.0, fill, stroke, StrokeKind::Inside);
    }
}
