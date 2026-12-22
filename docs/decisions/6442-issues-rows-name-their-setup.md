## #6442 - Issues rows name their setup (flow slice 48)

**Decided.** With more than one setup, the second line of a row starts with its
setup ("Setup2 · Refused · ..."), unless the title starts with it. The order is
what stops the post, then the failures, the reviews and the notes; inside each
the order of the setups, and rows of the document first. A click that opens a
row selects its operation, so its setup becomes active; so does its button.

**Not built.** Two kinds of row of the design have no reading in the app yet: an
order that cannot work (a probe after the cut that uses it) and a missing
library file.

**Cost to change later.** Small: one module (`issues_card::of_setup`).
