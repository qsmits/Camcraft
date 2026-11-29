## #1119 - census of unnamed widgets, and the setup family named

**Decided.** Each named layout test (`layout_page_*`, `layout_window_*`)
runs a census over the AccessKit tree of its page or window. The census
fails the test when an input, a button, a check box or a radio button has
no accessible name. With `CAMCRAFT_NAME_CENSUS=<file>` it also writes each
unnamed widget to that file. The 48 unnamed inputs that the first census
found (setup settings, stock, WCS, setup post, model, panel setups, tool
shape) now take their row label as their name. The new seam helper
`layout::grid_row` draws one `label | controls` row of a `prop_grid` and
names the controls by the label. `fields::captioned` does the same for a
caption over one control.

**Why.** egui_kittest 0.37 fails a test on each unnamed widget (#658: 841
of 1707 ui tests red in the trial). The census makes that check ours now,
on egui 0.36, and a guard keeps new pages from adding unnamed fields.

**Dropped.**
- A census only (a report, no assert): new unnamed fields would come back
  before the egui bump.
- One test that walks every page: the 46 layout tests already open each
  page and window, so the census rides them.
- Naming the dock and egui splitters: they are not drawn by our code. The
  census lists them (80) and does not fail on them. They stay with #658.

**Cost to change.** Low. The census is one test module; `grid_row` is a
thin wrapper over `named_by`.
