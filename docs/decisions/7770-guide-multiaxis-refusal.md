## #7770 - The multi-axis guide example is refused for its real collisions

**Decided.** `examples/guide-multiaxis.camproj` stays an unsafe example that
does not post (#2078). It is written again by its own builder, and its
"Between setups" option is now "One file per setup". No check changes.

**Why.** The two causes that the refusal named are correct for the saved data,
but they hid the collisions that the guide explains:

- The 40 limit problems: the project held a copy of the tilt-head machine from
  before the reader kept the parent of each rotary (#1962). The shipped
  `tilthead.mch` states that A carries B. The refusal of the old copy is correct.
- The shared G54: the two setups are two parts with two work zeros. One file
  with one G54 register would put one of the parts in the wrong place.

With the two causes gone, the post engine refuses the program for the 1231
warnings of `Swarf1` (1197 shank hits, 19 sweep hits, 9 rapids in the stock,
6 rapids in the part). The guide now states these counts.

**Dropped.**

- A safe example that posts. The two images, their text and a site test teach
  the warning state on purpose. A safe recipe is new example work.
- G55 for Setup2. The Fanuc post then refuses the setup change after a G43.4
  section, and that message hides the collisions also.
- A load-time refresh of a saved machine from the shipped file. A project keeps
  the machine that its user verified.

**Cost to change later.** Low: one builder, one project file, two guide
paragraphs and one test.
