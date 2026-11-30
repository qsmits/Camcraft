## #655 - The complete SolidCraft look (trial, fork only)

**Context.** The maintainer reported on Discord on 2026-11-29: "we got OK on
using Solidcrafts-UI kit, so we could look at reusing that skinning model,
should be a complete look n feel essentially". Decision 655
(`655-solidcraft-ui-kit.md`) records that permission and the pinned
source. The user approved a trial of the complete look on the fork branch
`side/solidcraft-full`, and on 2026-11-29 set its rule: "Stay as closely as
possible to the SolidCraft look." The workflow stays CAM-first (#4245).

**Chosen: one seam, in the design-system crate.** `camcraft-ui-kit`
depends on `solidcraft-theme` (the same pinned rev as `crates/ui`).
`crates/ui-kit/src/theme/skin.rs` maps SolidCraft's palette onto CamCraft's
token names at compile time:

- `Tokens::DARK = from_solidcraft(solidcraft_theme::Tokens::dark(), CLASSIC_DARK)`
- `Tokens::LIGHT = from_solidcraft(solidcraft_theme::Tokens::light(), CLASSIC_LIGHT)`

Every caller of the built-in tables (the live table, the theme switcher, the
theme-file overlays, the painted strips, the tests) gets the SolidCraft look
from this one place. No page names a SolidCraft colour.

`Tokens::visuals()` follows SolidCraft's skinning model: windows on the
panel ground with a 1 px hairline, header fills one step up, the same hover
fill in both themes, pressed and selected fills on `accent_soft`, title bars
on the header ground, SolidCraft's window shadow (`shell_shadow`) and menu
shadow (`Container::menu_frame`). `apply_to` also publishes the theme to the
kit (`solidcraft_theme::set_dark` and, for a theme file, `set_accent`), so
SolidCraft's own controls draw with the palette on screen.

`theme::apply` installs SolidCraft's faces (`solidcraft_look::fonts`: IBM
Plex Sans in the kit's four weight families, Plex Mono, Hack last for the
symbols, so the U+2192 fix of #4626 holds) and SolidCraft's type sizes for
egui's text styles: body, button and monospace at `font_body` (12), small at
`font_small` (11), headings at `font_heading` (14).

**Mapping (SolidCraft -> CamCraft).**

| CamCraft token | SolidCraft token |
|---|---|
| `ink` | `panel` |
| `ink_alt` (strips, headers, window title) | `panel_header` |
| `well` | `field` |
| `text` | `text` |
| `text_dim` | `text_dim`, 36 % (dark) or 20 % (light) toward `text` (deviation 7) |
| `text_faint` | `text_dim` moved 31 % toward `panel` (SolidCraft has no third step) |
| `border` | `border` |
| `accent`, `selection_stroke` | `accent` |
| `accent_hover` | `accent`, 19 % lighter (dark) or 16 % darker (light); SolidCraft has no hover accent |
| `field_bg`, `field_hover`, `field_active` | `control_fill`, `hover`, `accent_soft` |
| `selection_bg` | `accent_soft` |
| `viewport` | `viewport_top` |
| `ribbon_ink` | `icon` |
| text on an accent fill (`theme::on_accent`) | black (`contrast::on_fill`), not SolidCraft's white (deviation 9) |
| `item_spacing_x`, `button_padding_x` | `space_6`, `space_6` |
| `font_row`, `font_row_suffix`, `font_label`, `font_caption`, `font_label_min`, `font_op_tab` | `font_label`, `font_small`, `font_small`, `font_panel`, `font_micro`, `font_body` |
| `radius_widget`, `radius_window`, `radius_menu` | `radius_sm / 2`, `radius_xl` (its window surface), `radius_md` |

A theme file that changes no accent keeps the base's selection stroke
(SolidCraft's accent); a file that changes its accent strokes at its hover
(`contrast::follow_states`), which clears 3:1 where its own accent may not.

**Shell chrome.**

- The menu bar is SolidCraft's application bar: a dark band in both
  themes (`app_bar`), its titles in `app_bar_text`, a quiet hover
  (`app_bar_hover`) and open fill (`app_bar_tab_active`).
  `theme::app_bar(t)` gives these inks for the built-in tables; a theme file
  keeps the strip ground and its own text (the file format has no app bar
  keys; three more keys would pass its 64-entry colour cap).
- The page status banner is a slim band: a 3 px bar in the tone's ink left
  of the line, no box or card.
- The kit's `ribbon`, `app_bar`, `panel` and `status` components were not
  taken: each brings SolidCraft's own command model and layout state. The
  ribbon, pane headers, fold chips and status strip keep CamCraft's code
  and take the SolidCraft palette through the tokens.
- Every window and dialog is built by CamCraft's one window component
  (`window_chrome::window` / `frame`, #4813). Its frame reads the visuals,
  and the skin gives the visuals SolidCraft's `Surface::Window` chrome: the
  panel fill, the `dialog_border` hairline, the `radius_xl` corner and
  `shell_shadow`. The tool library takes the same frame and shadow.

**Form controls (the form seam, `layout/solidcraft.rs`).** The seam's
controls draw with SolidCraft's kit components:

- `check_row` and captioned checkboxes: `solidcraft_ui_kit::checkbox`;
- seam buttons: `solidcraft_ui_kit::button` (normal and small);
- number fields keep CamCraft's commit policy (`fields_numeric`, from
  main: text commits on Enter or focus loss, non-finite text is refused)
  on egui's `DragValue`, with the kit's input bevel; the kit's number field
  has no such policy;
- `combo` / `combo_owned`: `solidcraft_ui_kit::dropdown`;
- action bar secondary buttons: kit buttons; the primary buttons keep the
  accent fill with black text (deviation 9);
- inch lens fields, configured `DragValue`s and text rows keep egui's widget
  and take the kit's input bevel.

A kit control outside a kit row reports an empty label; the adapter clears
it so the row's `labelled_by` name holds (each input keeps its name).

**What stays CamCraft's.** The CAM-only token groups keep the classic
values of the same ground: viewport furniture (view cube, axes, marker,
hover gold), overlays, tool drawings with their refusal and warning inks
(`bad_ink`, `warn_ink`), mount marks, the window close button, and the
colour-vision palettes (`theme/verdict.rs`); destructive actions keep the
colour-vision danger ink. Control and row heights stay egui's 18 and
CamCraft's 20 (SolidCraft's own egui widgets use 18 too; its 28-point
height belongs to its kit form rows, which are not used).

**Deviations from SolidCraft (each forced by CamCraft's layout at
1280x720 or by a CAM rule).**

1. Vertical item spacing 3 and button padding 1 (SolidCraft 4 and 3).
2. The machine page's own row gaps are 1 and 0 (were 2 and 2).
3. The Do-not-touch row wraps, so its pick button stays in the pane.
4. Two WCS/origin page tests use a 1000 px window (was 900 px).
5. `accent_hover` is derived (SolidCraft has none).
6. App bar inks and shadows apply to the built-in tables
   only; a theme file keeps CamCraft's behaviour.
7. `text_dim` moves 36 % (dark) / 20 % (light) toward `text`, so it reads
   4.5:1 on the header, hover and selection grounds (the user's decision,
   2026-11-30: "Lift only the dim text").
8. Number fields are egui's `DragValue` under CamCraft's commit policy,
   with the kit bevel, not the kit's `number_field`.
9. Text on the accent is black, not SolidCraft's white: white reads 3.54:1
   (dark) and 4.39:1 (light) on the accent, and no light ink reaches 4.5:1
   on the dark accent; black reads 5.94:1 and 4.78:1. The accent fill stays
   SolidCraft's. Primary buttons therefore draw CamCraft's accent button,
   not the kit's primary (the user's decision, 2026-11-30: "Fix the text
   color to get above the rule"). Pinned by
   `text_on_the_accent_clears_the_body_floor`.

**Contrast (decided 2026-11-30).** SolidCraft's palette against CamCraft's
contrast law, measured (WCAG):

| Pair | Dark | Light | Floor |
|---|---|---|---|
| SolidCraft `text_dim` on `panel` | 5.07 | 4.53 | 4.5 |
| SolidCraft `text_dim` on `panel_header` | 4.47 | 4.04 | 4.5 |
| SolidCraft `text_dim` on `hover` | 3.91 | 3.88 | 4.5 (tree rows) |
| SolidCraft `text_dim` on `accent_soft` | 3.42 | 3.70 | 4.5 (tree rows) |
| lifted `text_dim` on `panel_header` / `hover` / `accent_soft` | 5.99 / 5.24 / 4.58 | 5.03 / 4.82 / 4.60 | 4.5 |
| white on `accent` (SolidCraft's `on_accent`) | 3.54 | 4.39 | 4.5 |
| black on `accent` (CamCraft's `on_accent`, deviation 9) | 5.94 | 4.78 | 4.5 |

The user chose to lift only the dim text (deviation 7) and to fix the text
on the accent (deviation 9).

**Dropped.**

- A hand-written copy of SolidCraft's palette: it drifts.
- `solidcraft_theme::apply` for the egui visuals: it writes only the active
  theme slot and fixes the OS theme; CamCraft writes both slots (#506).
- `solidcraft_look::install` (icons, glyphs, built-in themes): CamCraft keeps
  its own icons (#661). Only the font definitions are used.

**Cost to change later.** Remove the skin: point `DARK`/`LIGHT` back at the
classic tables, drop `solidcraft-theme` from the kit and `solidcraft-look`
from `crates/ui`, and route the seam helpers back to egui's widgets.
