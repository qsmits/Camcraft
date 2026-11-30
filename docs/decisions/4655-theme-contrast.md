## #4655 - Strong text, pressed chrome and the text cursor read the theme's text ink

**Decision:** The pressed widget fill (`widgets.active.weak_bg_fill`) is
the pressed field fill `field_active`, and the pressed ink
(`widgets.active.fg_stroke`) is the body text ink `text`. The text cursor
stroke is `text`, 2 px wide. The G-code trace marks its selected block
with the selection fill and the strong weight. This fixes the members
#4537, #4612 and #4538 in one change, as the bundle asks.

**Why:** egui 0.36 has no separate colour for strong text:
`Visuals::strong_text_color()` returns `widgets.active.text_color()`. The
theme set that ink to black, because black reads on the hover accent that
was the pressed fill. So each `ui.strong`, each `.strong()` and each
`layout::group` title drew black on the dark panels (1.38:1). Button
labels always draw in `override_text_color` (`text`), so they read only
2.7:1 (dark) and 3.6:1 (light) on that accent fill while pressed. On
`field_active`, `text` reads 10.3:1 (dark) and 13.0:1 (light). The cursor
kept egui's dark default, a pale blue, which reads about 1.3:1 on the
light theme's white field.

**Alternatives:**
- Keep the pressed ink and replace every `.strong()` in our pages with a
  kit token, plus a lint (the issue's option 2). It touches many files and
  leaves the pressed labels at 2.7:1.
- A darker accent as the pressed fill. No built-in accent shade reads
  4.5:1 with `text` in both themes (accent: 3.8:1 dark, 2.6:1 light).

**Not changed:** a theme file can spell a `field_active` that does not
read with its `text`. The file gate (`contrast::readable`) does not check
that pair. Adding it would refuse files that load today, so it is left
for a separate decision.

**Effect on look:** a pressed button is the dark (or pale) blue field
fill with the accent outline, not the bright accent. Strong text and
group titles are the body text ink in both themes. The selected trace
block is on the selection fill.

**Superseded in part (#655, 2026-11-30).** The single 4.5:1 floor for every
reading pair became SolidCraft's two-tier rule: 4.5:1 for body text, 3:1
for dim labels, icons, bold labels and marks
(`655-solidcraft-full-look.md`, "Contrast rule").

