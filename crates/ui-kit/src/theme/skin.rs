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
    // The user's one deviation (#655, 2026-11-30): SolidCraft's dim ink
    // reads 3.4 to 4.5:1 on the header, hover and selection grounds, under
    // CamCraft's 4.5:1 floor; it moves toward the body text (36 % dark,
    // 20 % light). Every other colour is SolidCraft's.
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
    t.selection_stroke = sc.accent;
    t.viewport = sc.viewport_top;
    t.ribbon_ink = sc.icon;
    // SolidCraft's horizontal egui spacing (its `apply`) and its type sizes
    // for the painted rows and captions. Control and row heights stay
    // egui's 18 / CamCraft's 20, which SolidCraft's own egui widgets use too
    // (its kit form rows bring their own 28-point height).
    // Vertical spacing stays CamCraft's (3 / 1): with SolidCraft's 4 / 3 the
    // property pages no longer fit at 1280x720 (decision 655).
    t.item_spacing_x = sc.space_6;
    t.button_padding_x = sc.space_6;
    t.font_row = sc.font_label;
    t.font_row_suffix = sc.font_small;
    t.font_label = sc.font_small;
    t.font_label_min = sc.font_micro;
    t.font_caption = sc.font_panel;
    t.font_op_tab = sc.font_body;
    t.radius_widget = sc.radius_sm / 2;
    // SolidCraft's window surface (`Container`, `Surface::Window`).
    t.radius_window = sc.radius_xl;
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

/// The ink of text on an accent fill (a primary button, a selected tab):
/// the better of white and black on the accent (`contrast::on_fill`). The
/// user's decision (2026-11-30, "Fix the text color to get above the
/// rule"): SolidCraft's white reads 3.54:1 (dark) and 4.39:1 (light) on its
/// accent; no light ink reaches 4.5:1 on the dark accent, so the text is
/// black (5.94:1 and 4.78:1). The accent fill stays SolidCraft's.
#[must_use]
pub fn on_accent(t: &Tokens) -> Color32 {
    crate::contrast::on_fill(t.accent)
}

/// SolidCraft's window chrome (its `Surface::Window` frame): the dialog
/// hairline, the window shadow (`shell_shadow`) and the menu shadow (its
/// `Container::menu_frame`). The fill is the panel ground and the corner
/// radius is `radius_window` (both in the table).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowChrome {
    pub stroke: egui::Stroke,
    pub window_shadow: egui::Shadow,
    pub popup_shadow: egui::Shadow,
}

/// [`WindowChrome`] for the two built-in tables; `None` for a theme file,
/// which keeps egui's own shadows and the table's border.
#[must_use]
pub fn window_chrome(t: &Tokens) -> Option<WindowChrome> {
    if !t.is_built_in() {
        return None;
    }
    let sc = if crate::contrast::light_ground(t.ink) { Sc::light() } else { Sc::dark() };
    let menu = egui::Shadow {
        offset: [0, sc.space_14 as i8],
        blur: (sc.space_24 + sc.space_12) as u8,
        spread: 0,
        color: sc.app_bar.gamma_multiply(0.18),
    };
    Some(WindowChrome { stroke: sc.primary_border(sc.dialog_border), window_shadow: sc.shell_shadow(), popup_shadow: menu })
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
            assert_eq!(t.radius_window, sc.radius_xl);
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
            assert_eq!(t.cell_h, c.cell_h);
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
    fn text_on_the_accent_clears_the_body_floor() {
        for t in [Tokens::DARK, Tokens::LIGHT] {
            let r = crate::contrast::ratio(on_accent(&t), t.accent);
            assert!(r >= crate::contrast::BODY, "text on the accent reads {r:.2}:1");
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
