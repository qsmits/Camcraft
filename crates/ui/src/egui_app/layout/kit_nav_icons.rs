//! #5892: the masters of the viewport navigation bar's slots, by the names the
//! kit asks for (`orbit`, `pan`, `zoom`, `fit`, ...). Our own simple strokes
//! on the kit's 64-unit grid (`currentColor` is the kit's `line` role); not
//! SolidCraft's artwork, which needs written permission (LICENSE-BRAND).
//! Provenance: original geometric glyphs, drawn for CamCraft; no vendor assets.

use solidcraft_ui_kit::icons;

/// One master: the open tag, the shapes and the close tag.
macro_rules! svg {
    ($body:expr) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
    };
}

/// A cube drawn obliquely with one face (`$lit`) filled: the standard views.
macro_rules! cube {
    ($lit:literal) => {
        svg!(concat!(
            r#"<path d="M12 24H40V52H12Z M24 12H52V40 M12 24L24 12 M40 24L52 12 M40 52L52 40"/>"#,
            r#"<path d="#, $lit, r#" fill="currentColor"/>"#
        ))
    };
}

/// The masters, `(name, svg)`.
const MASTERS: &[(&str, &str)] = &[
    ("view_front", cube!(r#""M12 24H40V52H12Z""#)),
    ("view_back", cube!(r#""M24 12H52V40H24Z""#)),
    ("view_top", cube!(r#""M12 24H40L52 12H24Z""#)),
    ("view_bottom", cube!(r#""M12 52H40L52 40H24Z""#)),
    ("view_left", cube!(r#""M12 24V52L24 40V12Z""#)),
    ("view_right", cube!(r#""M40 24V52L52 40V12Z""#)),
    ("iso", svg!(r#"<path d="M32 8L54 20V44L32 56L10 44V20Z M10 20L32 32L54 20 M32 32V56"/>"#)),
    ("orbit", svg!(r#"<ellipse cx="32" cy="32" rx="23" ry="11" transform="rotate(-30 32 32)"/><circle cx="32" cy="32" r="4" fill="currentColor"/>"#)),
    ("pan", svg!(r#"<path d="M32 10V54 M10 32H54 M26 16L32 10L38 16 M26 48L32 54L38 48 M16 26L10 32L16 38 M48 26L54 32L48 38"/>"#)),
    ("zoom", svg!(r#"<circle cx="28" cy="28" r="16"/><path d="M40 40L54 54"/>"#)),
    ("fit", svg!(r#"<path d="M10 22V10H22 M42 10H54V22 M54 42V54H42 M22 54H10V42"/>"#)),
    ("perspective", svg!(r#"<path d="M8 52L22 14H42L56 52Z"/>"#)),
    ("wireframe", svg!(r#"<path d="M12 24H40V52H12Z M24 12H52V40H24Z M12 24L24 12 M40 24L52 12 M40 52L52 40 M12 52L24 40"/>"#)),
    ("paths", svg!(r#"<path d="M10 46L24 22L36 40L54 14"/>"#)),
    ("generate", svg!(r#"<path d="M22 12L52 32L22 52Z"/>"#)),
    ("simulate", svg!(r#"<circle cx="32" cy="32" r="23"/><path d="M27 22L43 32L27 42Z" fill="currentColor"/>"#)),
    ("post", svg!(r#"<path d="M16 8H40L50 18V56H16Z M40 8V18H50 M24 32H42 M24 42H42"/>"#)),
    ("display", svg!(r#"<path d="M10 20H54 M10 44H54"/><circle cx="24" cy="20" r="6" fill="currentColor"/><circle cx="40" cy="44" r="6" fill="currentColor"/>"#)),
    ("dots", svg!(r#"<circle cx="14" cy="32" r="4" fill="currentColor"/><circle cx="32" cy="32" r="4" fill="currentColor"/><circle cx="50" cy="32" r="4" fill="currentColor"/>"#)),
];

/// Add the masters to the kit's installed set (it must be ours: call after
/// `icons::install`). A name that is already there is kept.
pub(super) fn add_all() {
    for (name, src) in MASTERS {
        if let Err(why) = icons::add(name, src) {
            diag_warn!("viewport toolbar icon {name}: {why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each slot's icon name of the viewport bar has a master here.
    #[test]
    fn every_slot_icon_has_a_master() {
        crate::egui_app::layout::ensure_kit_icons();
        for slot in crate::egui_app::viewport_navbar::slot_icons() {
            assert!(MASTERS.iter().any(|(n, _)| *n == slot) || slot.is_empty(), "no master for {slot}");
        }
        assert!(MASTERS.iter().any(|(n, _)| *n == "dots"), "the kit's More button asks for dots");
    }
}
