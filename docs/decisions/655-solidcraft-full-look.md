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
| `text_dim` | `text_dim` |
| `text_faint` | `text_dim` moved 31 % toward `panel` (SolidCraft has no third step) |
| `border` | `border` |
| `accent`, `selection_stroke` | `accent` |
| `accent_hover` | `accent`, 19 % lighter (dark) or 16 % darker (light); SolidCraft has no hover accent |
| `field_bg`, `field_hover`, `field_active` | `control_fill`, `hover`, `accent_soft` |
| `selection_bg` | `accent_soft` |
| `viewport` | `viewport_top` |
| `ribbon_ink` | `icon` |
| text on an accent fill (`theme::on_accent`) | `on_accent` (white); a theme file: `contrast::on_fill` |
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
- action bar primary/secondary and the tool library's primary button: kit
  buttons (the primary's white label is SolidCraft's);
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
7. Number fields are egui's `DragValue` under CamCraft's commit policy,
   with the kit bevel, not the kit's `number_field`.

**Contrast rule (the user's decision, 2026-11-30: "Lets adopt that rule
and be done with it").** CamCraft takes SolidCraft's contrast rule (#9468,
SolidCraft `crates/look/src/lib_tests.rs`): 4.5:1 for body text; 3:1 for dim
and secondary labels, icons, bold labels and marks. It replaces CamCraft's
single 4.5:1 floor for every reading pair, and the two earlier deviations
(lifted dim text, black on the accent) are gone. `contrast::ratio` calls
`solidcraft_theme::contrast_ratio` (the same WCAG 2.x formula). The tiers
are `contrast::BODY` (4.5), `contrast::DIM` (3.0) and `contrast::UI` (3.0,
the name for marks).

| Pair (role) | Tier | Dark | Light |
|---|---|---|---|
| `text` on ink, ink_alt, well, field_bg (body) | 4.5 | 10.0+ | 10.0+ |
| tree row label, selected row (body) | 4.5 | pass | pass |
| status line, warning/error/missing text inks per colour-vision mode (body) | 4.5 | pass | pass |
| selected block on the selection fill (selected ink) | 4.5 | pass | pass |
| `text_dim` on panel / header (dim label) | 3.0 | 5.07 / 4.47 | 4.53 / 4.04 |
| tree row suffix on hover / selection (dim label) | 3.0 | 3.91 / 3.42 | 3.88 / 3.70 |
| `ribbon_ink` on the ribbon ground (icon) | 3.0 | pass | pass |
| white on `accent` (bold label, SolidCraft's `on_accent`) | 3.0 | 3.54 | 4.39 |
| strong text on panel, window, well (bold label) | 3.0 | pass | pass |
| `selection_stroke`, text cursor, tool drawings (marks) | 3.0 | pass | pass |

A theme file's accent label uses `contrast::on_fill` (the better of white
and black): a pale accent of a file needs it. A file that spells an accent
strokes its selection at its hover: its own dark accent can fall under 3:1
as a mark (a red accent reads 2.7:1 on the dark header).

**Dropped.**

- A hand-written copy of SolidCraft's palette: it drifts.
- `solidcraft_theme::apply` for the egui visuals: it writes only the active
  theme slot and fixes the OS theme; CamCraft writes both slots (#506).
- `solidcraft_look::install` (icons, glyphs, built-in themes): CamCraft keeps
  its own icons (#661). Only the font definitions are used.

**Cost to change later.** Remove the skin: point `DARK`/`LIGHT` back at the
classic tables, drop `solidcraft-theme` from the kit and `solidcraft-look`
from `crates/ui`, and route the seam helpers back to egui's widgets.
