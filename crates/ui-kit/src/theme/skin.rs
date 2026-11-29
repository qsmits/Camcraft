//! The SolidCraft skin (#655, `docs/decisions/655-solidcraft-full-look.md`):
//! the built-in `Tokens::DARK` and `Tokens::LIGHT` are SolidCraft's own
//! dark and light palettes (`solidcraft_theme::Tokens`), mapped onto this
//! table's names at compile time. One place maps the chrome: grounds, text,
//! hairlines, accent, field fills, selection, the viewport ground and the
//! corner radii. The CAM-only groups (viewport furniture, overlays, tool
//! drawings with their refusal and warning inks, mount marks, the window
//! close button) and the
//! dense geometry (row and control heights, ribbon metrics, spacing) stay
//! CamCraft's own, from the classic table of the same ground.
//! Provenance: our own mapping over SolidCraft's public token contract
//! (`crates/theme`, used with the maintainers' permission, LICENSE-BRAND
//! 3a, recorded in decision 655); no HSMWorks material.

use egui::Color32;
use solidcraft_theme::Tokens as Sc;

use super::Tokens;

/// `a` moved toward `b` by `num`/256 per channel, at compile time.
const fn mix(a: Color32, b: Color32, num: u16) -> Color32 {
    const fn ch(x: u8, y: u8, n: u16) -> u8 {
        let (x, y) = (x as u16, y as u16);
        let v = if y >= x { x + (y - x) * n / 256 } else { x - (x - y) * n / 256 };
        v as u8
    }
    Color32::from_rgb(ch(a.r(), b.r(), num), ch(a.g(), b.g(), num), ch(a.b(), b.b(), num))
}

/// Map SolidCraft palette `sc` onto CamCraft's token names. `base` is the
/// classic table of the same ground: it gives every CAM-only colour and
/// all geometry except the corner radii.
#[must_use]
pub const fn from_solidcraft(sc: &Sc, base: Tokens, dark: bool) -> Tokens {
    let mut t = base;
    t.ink = sc.panel;
    t.ink_alt = sc.panel_header;
    t.well = sc.field;
    t.text = sc.text;
    // CamCraft's contrast law needs the dim ink at 4.5:1 on every ground a
    // row sits on: the header ground, the hover fill and the selection
    // fill. SolidCraft's reads 4.0 to 4.5 there, so it moves toward the
    // body text (36 % dark, 20 % light).
    t.text_dim = mix(sc.text_dim, sc.text, if dark { 92 } else { 52 });
    // SolidCraft has no third text step: the faint ink sits between the
    // dim ink and the panel, for disabled painted text only.
    t.text_faint = mix(sc.text_dim, sc.panel, 80);
    t.border = sc.border;
    t.accent = sc.accent;
    t.accent_hover = if dark { mix(sc.accent, Color32::WHITE, 48) } else { mix(sc.accent, Color32::BLACK, 40) };
    t.field_bg = sc.control_fill;
    t.field_hover = sc.hover;
    t.field_active = sc.accent_soft;
    t.selection_bg = sc.accent_soft;
    // CamCraft's ride law: the selection stroke is the hover accent (a
    // theme file that spells only the accent derives both alike).
    t.selection_stroke = t.accent_hover;
    t.viewport = sc.viewport_top;
    t.ribbon_ink = sc.icon;
    t.radius_widget = sc.radius_sm / 2;
    t.radius_window = sc.radius_md;
    t.radius_menu = sc.radius_md;
    t
}

impl Tokens {
    /// The built-in dark theme: SolidCraft's dark palette.
    pub const DARK: Tokens = from_solidcraft(&Sc::dark(), Tokens::CLASSIC_DARK, true);
    /// The built-in light theme: SolidCraft's light palette.
    pub const LIGHT: Tokens = from_solidcraft(&Sc::light(), Tokens::CLASSIC_LIGHT, false);

    /// True for the two built-in (SolidCraft) tables: SolidCraft's own
    /// kit controls then draw with its palette as it is, without an
    /// accent of a theme file.
    #[must_use]
    pub fn is_built_in(&self) -> bool {
        *self == Tokens::DARK || *self == Tokens::LIGHT
    }
}

/// The application bar's inks (SolidCraft's dark top bar, in both themes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppBar {
    pub fill: Color32,
    pub text: Color32,
    pub hover: Color32,
    pub open: Color32,
}

/// The menu bar's inks for table `t`: SolidCraft's app bar for the two
/// built-in tables; a theme file keeps the strip ground and its own text,
/// as before the skin (the file format has no app bar keys).
#[must_use]
pub fn app_bar(t: &Tokens) -> AppBar {
    if t.is_built_in() {
        let sc = if crate::contrast::light_ground(t.ink) { Sc::light() } else { Sc::dark() };
        AppBar { fill: sc.app_bar, text: sc.app_bar_text, hover: sc.app_bar_hover, open: sc.app_bar_tab_active }
    } else {
        AppBar { fill: t.strip_fill(), text: t.text, hover: t.field_hover, open: t.field_active }
    }
}

/// Publish the theme to SolidCraft's kit (its per-thread state): dark or
/// light from the ground, and a theme file's accent over SolidCraft's own.
/// The kit controls CamCraft draws then match the table on screen.
pub fn publish(t: &Tokens) {
    let dark = !crate::contrast::light_ground(t.ink);
    solidcraft_theme::set_dark(dark);
    solidcraft_theme::set_accent(if t.is_built_in() { None } else { Some(t.accent) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_tables_are_solidcraft_palettes() {
        for (t, sc) in [(Tokens::DARK, Sc::dark()), (Tokens::LIGHT, Sc::light())] {
            assert_eq!(t.ink, sc.panel);
            assert_eq!(t.ink_alt, sc.panel_header);
            assert_eq!(t.text, sc.text);
            assert_eq!(t.border, sc.border);
            assert_eq!(t.accent, sc.accent);
            assert_eq!(t.field_bg, sc.control_fill);
            assert_eq!(t.selection_bg, sc.accent_soft);
            assert_eq!(t.radius_window, sc.radius_md);
        }
    }

    #[test]
    fn the_cam_groups_and_the_dense_geometry_stay_camcraft_s() {
        for (t, c) in [(Tokens::DARK, Tokens::CLASSIC_DARK), (Tokens::LIGHT, Tokens::CLASSIC_LIGHT)] {
            assert_eq!(t.tool_ground, c.tool_ground);
            assert_eq!(t.cube_label, c.cube_label);
            assert_eq!(t.overlay_panel, c.overlay_panel);
            assert_eq!(t.control_height, c.control_height);
            assert_eq!(t.row_height, c.row_height);
            assert_eq!(t.item_spacing_y, c.item_spacing_y);
        }
    }

    #[test]
    fn the_app_bar_is_solidcraft_s_on_the_built_ins_only() {
        assert_eq!(app_bar(&Tokens::DARK).fill, Sc::dark().app_bar);
        assert_eq!(app_bar(&Tokens::LIGHT).fill, Sc::light().app_bar);
        let mut file = Tokens::LIGHT;
        file.ink_alt = Color32::from_rgb(240, 240, 240);
        assert_eq!(app_bar(&file).fill, file.ink_alt);
        // Its text reads on its fill in both themes.
        for t in [Tokens::DARK, Tokens::LIGHT] {
            let bar = app_bar(&t);
            assert!(crate::contrast::ratio(bar.text, bar.fill) >= 4.5);
        }
    }

    #[test]
    fn publish_follows_the_ground() {
        publish(&Tokens::LIGHT);
        assert!(!solidcraft_theme::is_dark());
        assert_eq!(solidcraft_theme::accent(), None);
        let mut file = Tokens::DARK;
        file.accent = Color32::from_rgb(200, 90, 40);
        publish(&file);
        assert!(solidcraft_theme::is_dark());
        assert_eq!(solidcraft_theme::accent(), Some(file.accent));
    }
}
