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
- **Which doors:** the window, `add_operation`, a pocket of `detect_pockets`, a quick op and the Bore of
  a hole pattern. A test names each place that makes an operation. A feed
  that the caller names is given, each one alone. A paste, a duplicate and a recipe take the marks of
  their operation along. An operation of a saved project has none and stays as it is.
- **The operation graph** hands over all parameters as they run. It says which port the user edited, so
  that feed is given, also with the number that stood there, and no other one. For a Face it stays as
  #9636 has it.
- **A tool that states less than 10 mm/min** holds nothing. The helix entry of a pocket can take a tenth
  of the cutting feed, and a post in inches writes less than F0.005 as F0. A Face has no such entry.
- **A speed that the machine holds** (#7569): where the stored feed of before refuses the edit of a tool,
  the edit goes in only when each feed that runs is inside the limit, a given finish feed too.
- **Files.** An older build reads a mark on a Face only: it would run the stored F1200. So a project
  with a mark on another kind has version 116, and a library with such a recipe version 4. An older
  build refuses both by the version. A file without such a mark keeps the version that it had. A mark
  that somebody puts in a file of an older version is not taken, and the open says it (for a recipe
  library: a line in the log).
- **The page.** One quiet line says which values run, and a click on it shows the stock, the one
  place that states the material: "Mild steel · values from the tool". Where the tool gives more than
  the start value, the line says so. It says nothing of a feed that somebody gave, because an operation
  does not remember who gave its numbers. Where the tool has no row for the material, a warning says
  what runs and what the chip table suggests.
- **"Use suggestion"** writes the suggested speed and feed in this operation alone. "Save in the tool"
  is the button of before ("Apply suggestion"), which writes the tool too. Nothing follows either later.
- **The list on the Stock page** has the materials only. Where the stock states none and the document
  does, the field shows it with the word "(document)".

**Why.** Each new operation started with F1200 and a plunge feed of F300, with each tool.

**Dropped.** Lower feeds for thirteen shipped cutters: they change the start and the hold of each tool of
the catalog, and need a proof of their own. A larger form, in which the numbers of an operation follow the tool, the material and the
machine up and down, and a typed number keeps its chip load. It has to remember who gave each number
and what it was typed for, and some doors had that memory wrong.
Also dropped here: the depth per pass and the stepover from the tool. A material with a row of its own
moves a step only while that is the start value of its kind (#8143). A smaller start value would stay
where the row states less, so the cut would be deeper than before.

**Cost to change later.** The rule is in `open_feeds.rs`; the stored numbers need no change.
