## #5499 - An operation that the active machine cannot run (flow slice 43a, D30)

**Decided.** The command search and the Operations menu list every operation
kind. A kind that the machine of the active setup cannot run says what it
needs ("needs a wire EDM machine"). A click asks where it goes: "Add to
Setup3" when a setup of the document can run it, or "New setup on another
machine…", which opens the Machines window with the machines that can run it.
Cancel changes nothing. The answer is one undo step. The ribbon does not
change.

**The new setup** (`commands::setup::next::add_next`) comes after the last
one. It takes the stock as that setup leaves it, the first work offset that no
other setup on its machine posts, the part alignment of that setup, and no
work zero. The stock is carried on one mill only: the program simulation
refuses a carry across machines, and that refusal stays. In that case the
setup starts with a copy of the raw block, and the status line and the page
say so.

**Also.** The review row for a shared work offset compares setups on the same
machine only: the offsets of two machines are two tables.

**Dropped.** "Load other…" is not offered while the window chooses the machine
of a new setup, because it mounts on the active setup.

**Cost to change later.** Small: the question is one prompt.
