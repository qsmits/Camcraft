## #9696, #9497 - a new milling operation runs at most the feed of its tool

**Decided.** A new milling operation for which nobody gives a feed has the two marks of a face to
size (`9636-face-to-size-feeds.md`). It stores the numbers that a new operation always stored, and it
runs the lower one of them and the feed of its tool for the material in force; the plunge feed is at
most a quarter of that. It is worked out at each reading, and nothing is remembered.

- **Never faster than before.** The stored numbers go the way that they always went, through each
  change of the material, the tool, the setup and the file. What runs is the lower one. So #9696 is
  closed for a new operation: a feed of mild steel is not posted in stainless.
- **Which kinds:** each mill kind with a cutting and a plunge feed. Not a Drill and a Thread: the post
  refuses more than their tool states, and they have a rule of their own (#2598). Not a Slot Undercut:
  its two feeds are start values that the user sets. Not the kinds without such a pair.
- **Which doors:** the window, `add_operation`, a pocket of `detect_pockets` and a quick op. A feed
  that the caller names is given, each one alone. A paste, a duplicate and a recipe take the marks of
  their operation along. An operation of a saved project has none and stays as it is.
- **A door of the window that hands over all parameters** (the operation graph) gives the feeds that
  differ from those that run (`giving_what_differs`). For a Face it stays as #9636 has it.
- **Files.** An older build reads a mark on a Face only: it would run the stored F1200. So a project
  with a mark on another kind has version 116, and a library with such a recipe version 4. An older
  build refuses both by the version. A file without such a mark keeps the version that it had.
- **The page.** One quiet line says which values run, and a click on it shows the stock, the one
  place that states the material: "Mild steel · values from the tool". Where the tool gives more than
  the start value, the line says so. It says nothing of a feed that somebody gave, because an operation
  does not remember who gave its numbers. Where the tool has no row for the material, a warning says
  what runs and what the chip table suggests.
- **"Use suggestion"** writes the suggested speed and feed in this operation alone. "Save in the tool"
  is the button of before ("Apply suggestion"), which writes the tool too. Nothing follows either later.
- **The list on the Stock page** has the materials only. Where the stock states none and the document
  does, the field shows it with the word "(document)".
- **Thirteen shipped cutters** stated more than the top of our own chip table for aluminium. They
  state the top now (`assets/tools/SOURCES.md`). A tool in a saved project keeps its feed.

**Why.** Each new operation started with F1200 and a plunge feed of F300, with each tool.

**Dropped.** A larger form, in which the numbers of an operation follow the tool, the material and the
machine up and down, and a typed number keeps its chip load. It has to remember who gave each number
and what it was typed for. A read of it found doors at which the memory was wrong.
Also dropped here: the depth per pass and the stepover from the tool. A material with a row of its own
moves a step only while that is the start value of its kind (#8143). A smaller start value would stay
where the row states less, so the cut would be deeper than before.

**Cost to change later.** The rule is in `open_feeds.rs`; the stored numbers need no change.
