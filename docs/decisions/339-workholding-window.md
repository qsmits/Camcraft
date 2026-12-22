## #339 - The Workholding window: a library window for vises, plates, accessories and own fixtures

**Decided (workholding slices 42b to 42d, flow v2 stage 6).** "Insert from
library…" opens a Workholding window on the shared library scaffold (flow
slice 31): pages "This setup" and "Library"; the shipped vises, plates and
accessories and the user's own fixtures in groups; five item actions; the
primary "Add to <setup>".

- "Add to <setup>" queues the command that the item's dialog queues with
  its first figures (a vise fitted to the stock when the setup has one, a
  plate on the table, an accessory placed as its dialog places it, a saved
  shape at its datum). Why: the window must place nothing that the
  dialogs would not; no new placement law. Dropped: a placement form in
  the window (the dialogs keep it: New…, and More > Place by position…).
- New… opens the dialogs of today (vise, plate, accessory, profile); they
  place an item in the setup, they do not write the library. Why: slice
  42b says the dialogs stay reachable from New…; a "new library item"
  form is Duplicate + Edit… for now.
- A star is a line of prefs.json ("favoriteFixtures"), the id
  "shipped:<name>" or "mine:<name>". Why: as machines (#7699); the
  library file stays the user's figures only. Cost to change: an id
  scheme migration in the prefs.
- "Fits the stock" compares the stock between the jaws with the vise's
  largest opening, as it stands and turned 90°, with the dialog's own fit
  law (`vise::fit_to_stock_turned`). It hides only vises; the count line
  says how many and why. It says nothing about grip or collision (D33).
