## #2072 - Built-in post snippets, slice 1 (camcraft-post data, no store, no UI)

**What was decided.** Slice 1 of #2072 adds the built-in snippet library as
data in `camcraft-post`: `crates/post/src/post/snippets.rs` holds
`BuiltinSnippet { id, name, category, description, code }`, the list
`BUILTIN_SNIPPETS` (program start, program end, comments, tool change,
spindle speed, flood coolant, rapid and linear moves, XY arcs, drilling
cycles, work offset), `find(id)` and `compose(&[snippet])`.

- **Home.** `camcraft-post`, next to `preview.rs` (which holds
  `BLANK_TEMPLATE` and `SAMPLES`). Snippets are plain text and need no
  world, schema or app code.
- **Shape and composition.** A snippet is top-level `function`
  declarations, plus a `var snippet...` where it keeps state between
  hooks (the coolant snippet's on/off flag). `compose` writes `BLANK_TEMPLATE` and then each
  fragment, so a fragment's `function onX` replaces the template's empty
  stub (later declaration wins in one global scope). No two snippets
  define the same function, and every function is a hook (`on...`) or a
  helper named `snippet...`, so a post can take any set of them together
  and no snippet shadows a host helper. A test checks both rules.
- **Refusal.** A snippet refuses with `throw new Error("<snippet id>
  snippet: ...")`, which the engine returns as `PostError::Script`.
  `message()` is only a counted warning, and a sample preview keeps its
  program on a warning, so it is not a refusal. The spindle snippet
  refuses a speed above `machine.spindleMax` when the machine states one;
  the coolant snippet refuses a machine that states no flood code (no
  snippet invents an M-code); arcs outside XY, cycle types other than
  DRILL/SPOT/PECK/DEEP and work offsets other than G54-G59 are refused.
- **Words.** Each fragment writes RS-274 / ISO 6983 word forms only
  (NIST RS274NGC: `%`, `O`, G0-G3, G17, G20/G21, G40, G43, G49, G53,
  G54-G59, G80-G83, G90, G94, G99, M3, M5, M6, M8, M9, M30, `( )`
  comments). G82's `P` is the dwell in seconds, as in RS274NGC. Lengths
  and feeds follow `machine.units`. The modal safety block states `G94`,
  because each F the snippets write is per minute.
- **Tool length offset** (review of #7663). `program-start` cancels the
  length offset with `G49`, so `tool-change` writes `G43 H<n>` after
  `T<n> M6`, with H the tool number. Each Z after the tool change is then
  the tool tip, not the spindle gauge line. A test checks that `G43`
  comes before the first Z move of each sample.
- **Cycle chain** (review of #7663). The engine sends a hole as the
  cycle hooks and then as its expanded chain of plain moves. The
  `drill-cycle` snippet writes `G99` (return to R) in each cycle block and
  `G80` after each hole, and it remembers the hole (X, Y, R). While a
  hole is remembered, `linear-motion` and `arc-motion` leave out each move
  that stays on the hole (its XY, at or below R): that is the cycle's own
  motion. The first rapid that leaves the hole ends the chain and posts as
  the stream says. A cut that leaves the hole before such a rapid is
  refused by name. The motion snippets ask for the helper with `typeof
  snippetCycleChain === "function"`, so each one still runs alone. The
  `coolant` snippet already uses `onCommand`, so the chain is not
  swallowed through `onCommand("Drilling") === false`. A `G80` after each
  hole (not only at the group's end) keeps the snippet correct without
  `onSectionEnd` and `onClose`, which other snippets own.
- **Tests.** Path B: `crates/post/tests/post_engine/builtin_snippets.rs`
  runs each snippet alone, and all of them together, through
  `post::post` on the four preview SAMPLES (Facing, Contour, Pocket,
  Drilling) on the default VMC. These are engine tests; the app's preview
  gate (`app::post_preview`, program context and machine checks) is not
  exercised. A first run showed that the raw-file door of `post::post`
  does not read the VMC's `spindle.max_speed` under `kinematics.default`
  into `machine.spindleMax` (a 3000 rpm edit there refused nothing), and
  `machine.rs` reads coolants only from the mirror path or the top level,
  so the test machine states `spindleMax` and `coolants` at the top level.
- **Coolant timing.** The preview samples carry no `SECTION` record, so
  `onSection` never fires on them. The coolant snippet turns flood on in
  `onCommand`, before the first move of each section, and writes M9 in
  `onSectionEnd`; the program-end snippet also writes M9.

**Why.** The issue asks for clean-room built-in snippets checked against
the preview sample streams. Data in the lowest crate keeps slice 2 (user
snippet store, which must not use the `.cps` save API, per the scope
check on the issue) and slice 3 (the library UI, after #2071) free to
read the same list.

**Considered and dropped.** A fragment that holds only hook bodies,
filled into a fixed template per hook (more machinery, no gain once the
override order was proven by test). Test path A through
`camcraft_app::post_preview` (needs a `World`; the testing rule puts a
post-only test in `crates/post/tests/`). Sequence-number and option-block
snippets (they would wrap `writeBlock`, a host helper; left for a later
slice).

**Cost to change later.** Low: no shipped post and no other code reads
the module, so posted G-code does not change. Renaming an id later breaks
nothing until slice 2 stores references to ids.
