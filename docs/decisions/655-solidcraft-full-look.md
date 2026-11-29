## #655 - The complete SolidCraft look (trial, fork only)

**Context.** The maintainer reported on Discord on 2026-11-29: "we got OK on
using Solidcrafts-UI kit, so we could look at reusing that skinning model,
should be a complete look n feel essentially". Decision 655
(`655-solidcraft-ui-kit.md`) records that permission and the pinned
source. The user approved a trial of the complete look on the fork branch
`side/solidcraft-full`. The workflow stays CAM-first (#4245). The visual
language is SolidCraft's: flat docked panes with hairlines, small radii,
structure from type, compact rows.

**Chosen: one seam, in the design-system crate.** `camcraft-ui-kit`
depends on `solidcraft-theme` (same rev). `crates/ui-kit/src/theme/skin.rs`
maps SolidCraft's palette onto CamCraft's token names at compile time:

- `Tokens::DARK = from_solidcraft(solidcraft_theme::Tokens::dark(), CLASSIC_DARK)`
- `Tokens::LIGHT = from_solidcraft(solidcraft_theme::Tokens::light(), CLASSIC_LIGHT)`

Every caller of the built-in tables (the live table, the theme switcher, the
theme-file overlays, the painted strips, the tests) gets the SolidCraft look
from this one place. No page names a SolidCraft colour.

`Tokens::visuals()` follows SolidCraft's skinning model: windows on the panel ground with a 1 px hairline,
header fills one step up, the same hover fill in both themes, pressed and
selected fills on `accent_soft`, title bars on the header ground.
`apply_to` also publishes the theme to the kit (`solidcraft_theme::set_dark`
and, for a theme file, `set_accent`), so SolidCraft's own controls (the
checkbox adapter) draw with the palette on screen. The adapter no longer
copies CamCraft tokens into a scoped SolidCraft palette.

`theme::apply` keeps egui's faces with Hack last (the U+2192 fix of #4626)
and binds the kit's weight families (`type_face::with_weight_families`), the
kit's host contract, so SolidCraft controls draw their medium, semibold and
bold text.

**Mapping (SolidCraft -> CamCraft).**

| CamCraft token | SolidCraft token |
|---|---|
| `ink` | `panel` |
| `ink_alt` (strips, headers, window title) | `panel_header` |
| `well` | `field` |
| `text` | `text` |
| `text_dim` | `text_dim`, 36 % (dark) or 20 % (light) toward `text`: CamCraft's contrast law needs 4.5:1 on each row ground (header, hover, selection); SolidCraft's dim ink reads 4.0 to 4.5:1 there |
| `text_faint` | `text_dim` moved 31 % toward `panel` (SolidCraft has no third step) |
| `border` | `border` |
| `accent` | `accent` |
| `selection_stroke` | `accent_hover` (CamCraft's ride law; SolidCraft strokes with `accent`) |
| `accent_hover` | `accent`, 19 % lighter (dark) or 16 % darker (light) |
| `field_bg`, `field_hover`, `field_active` | `control_fill`, `hover`, `accent_soft` |
| `selection_bg` | `accent_soft` |
| `viewport` | `viewport_top` |
| `ribbon_ink` | `icon` |
| `radius_widget`, `radius_window`, `radius_menu` | `radius_sm / 2`, `radius_md`, `radius_md` |

**Shell chrome.** Two pieces follow SolidCraft's chrome, with CamCraft's
own widgets (no kit component replaces a CamCraft pane):

- The menu bar is SolidCraft's application bar: a dark band in both
  themes (`app_bar`), its titles in `app_bar_text`, a quiet hover
  (`app_bar_hover`) and open fill (`app_bar_tab_active`). The menus that
  open from it keep the window theme. `theme::app_bar(t)` gives these inks
  for the built-in tables; a theme file keeps the strip ground and its own
  text, because the file format has no app bar keys (adding three keys
  would pass the format's 64-entry colour cap).
- The page status banner is a slim band: a 3 px bar in the tone's ink left
  of the line, no box or card.

The kit's `ribbon`, `app_bar`, `panel` and `status` components were not
taken: each brings SolidCraft's own command model and layout state. The
ribbon, the dock pane headers, the fold chips and the status strip keep
CamCraft's code and take the SolidCraft palette through the tokens.

**What stays CamCraft's.** The CAM-only token groups keep the classic
values of the same ground: the viewport furniture (view cube, axes, marker,
hover gold), the overlays, the tool drawings with their refusal and warning inks
(`bad_ink`, `warn_ink`), the mount marks, the window
close button, and the verdict palettes of `theme/verdict.rs`. The height
planes and move-type groups of the #4245 decisions are not in the token
table yet; when they come, they go next to these groups, not into the
mapping. The dense geometry stays too: control height 18, row height 20,
item spacing 8/3, button padding 4/1, all ribbon and tree metrics. SolidCraft's
forms use a control height of 28 and spacing 6/4; at 1366x768 that does not
fit a CAM property pane. Theme files keep their format and overlay the new
built-in tables.

**Theme files.** The shipped light theme `horizon-day.json` spelled a
selection stroke that read 3.0:1 on the old header ground and 2.9:1 on
SolidCraft's. It now spells a darker stroke of the same hue (`#B84822`).
On SolidCraft's dark accent CamCraft's `on_fill` law picks black text
(5.9:1), where SolidCraft draws white (3.5:1).

**Dropped.**

- A second, hand-written copy of SolidCraft's palette in CamCraft: it drifts.
  The mapping reads the token contract at the pinned rev.
- Calling `solidcraft_theme::apply` for the egui visuals: it writes only the
  active theme slot and fixes the OS theme. CamCraft writes both slots
  (#506) and lets the document pick the theme. `visuals()` restates the
  model over CamCraft's names instead, so the painted path and the widget
  path read one table.
- `solidcraft_look` (icons, glyphs, built-in themes, IBM Plex): CamCraft
  keeps its own icons (#661). The Plex faces were tried in this trial
  (`solidcraft_look::fonts::install`). Plex has a taller line than egui's
  default face, and at 1280x720 the property pages no longer fit: the
  Model and Stock pages put Apply under the leaf, the machine page footer
  covers "Load other", the Setup post page's "Load post (.cps)" is wider
  than the leaf, and two pages scroll for 10 frames. Plex waits for a
  design decision on the type scale (smaller body size, or a denser
  layout). Until then no Plex font file is linked.
- The kit number field: it rewrites an untouched value on focus loss
  (#4603). CamCraft's native numeric fields stay.

**Cost to change later.** Remove the skin: point `DARK`/`LIGHT` back at
the classic tables, drop the `solidcraft-theme` dependency of the kit, and
the weight-family binding in `theme::apply`.
