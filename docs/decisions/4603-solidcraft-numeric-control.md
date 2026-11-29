## #4603 - Keep the native Contour Plunge feed control

Evaluate Contour → Feeds → Plunge feed. It uses `num_feed`, the same unit
lens as Feed. The lens uses mm/min for storage and in/min for display.
`OpParams::is_sane` and the Apply command enforce the positive,
finite domain. The field does not clamp values to a UI range. Keep that
division of responsibility.

Do not substitute the kit control at pin
`76270f287431560d5d62555e933b4ca63493c4a4`. Its
`crates/ui-kit/src/fields.rs` `number_field_preserving` disables the idle
range clamp, but does not expose the underlying `DragValue` formatter,
commit policy, or edit reason. The underlying widget updates on each
accepted keystroke by default. On focus loss, it can parse its formatted
edit buffer and call its setter even when the user did not change that
buffer (`vendor/egui/crates/egui/src/widgets/drag_value.rs`). The response
reports a numeric change in both cases. Checking
`changed()` on a display copy therefore cannot distinguish an intentional
edit from a rounded no-op. A stage-on-commit filter based on focus events
would duplicate the widget's edit tracking and would not cover every
accessibility or pointer action. Do not add that filter.

The length widget also reports edits through the kit's internal machinery,
but uses length parsing rather than feed units. A text or expression field
would replace the drag, step and focus behavior. Keep the existing native
field while the kit lacks a numeric API that exposes intentional edits
and preserves the untouched original value.

### Exact staging base

The merge with main `c0fde2e7da73acac008ca90b7df5fdec01aa97fd` is the gate
base: `87e4d3cb5f11b643dbb7ef8b30d2dd1c01a94411`. The only common path was
`crates/ui/src/egui_app/tests.rs`; its hunks were disjoint. Use the same
63 untracked public archive files as #4602. This work stays local.

### Verification

Run `native_contour_plunge_feed_preserves_and_edits_metric_values` and
`native_contour_plunge_feed_preserves_and_edits_imperial_values`. These
baseline tests check an untouched high-precision value, the suffix,
invalid text, typed edits, one Apply and one Undo. Compare any broad run
with the exact gate base; do not suppress or assume away inherited failures.

For a future kit candidate, add focus-only, Enter without edits, Tab and
Escape cases with a high-precision value in both units. Check the draft
and live `to_bits()` throughout. Verify that actual typing commits only
at the chosen commit point. Check valid text, invalid and non-finite text,
zero and negative values through the existing Apply validation, pointer
drag and keyboard steps, the named SpinButton, and the focus ring. Verify
both 1280×720 and 1366×768 layouts, one Apply history entry, and one Undo
that restores the original bits.

### Focus-loss rounding fixed in the pinned egui (2026-11-29)

The blocker above is fixed on the fork branch
`qsmits/solidcraft` `camcraft/number-field-focus-loss`, which this branch
now pins. The vendored egui `DragValue` keeps the text it rendered when the
editing began. A field that is left without typing (Tab, Enter, Escape, a
click elsewhere) keeps its value bit for bit and reports no change.

Our native unit-lens fields are the same `DragValue`, so they get the fix
too. `untouched_contour_plunge_feed_keeps_its_bits_{metric,imperial}` and
`untouched_contour_stock_to_leave_keeps_its_bits_{metric,imperial}` pin it.

Chosen: keep the native Plunge feed field for now. Reason: the swap to the
kit control is now a look-and-layout change, not a correctness fix. It
still needs the layout checks above (1280×720, 1366×768, focus ring, named
SpinButton). The kit field also sets its own accessible label from the kit
layout. Dropped: a swap in this commit.
