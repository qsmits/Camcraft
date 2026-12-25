## #6442, #5859 - An Issues row leads with its cause and has the button of that cause

**Decided.**

- The title of a row is the operation and its cause, one sentence in shop words: "Contour1: the shank of EM-0600-4FL goes into the part (flutes 15 mm, the cut is 32 mm deep)." The second line has the state word, the count and the remedy. The whole reason stays in the opened row and in Copy.
- `issues_card/causes.rs` words each finding (`Warning`) in one exhaustive match, so a new finding does not compile until it has a sentence. Only the words are here. `Warning::blocks_post` still says what stops the post.
- The findings of an operation group by cause. The opened row has one line for each cause, with its count and "Show move". The row leads with the first cause that stops the post.
- A cut deeper than the flutes is a normal way to work (owner, 21 Dec). The note about it leads no row, counts as no cause, asks for no review and makes no row alone. The cause of a refusal is the contact; the flutes are a fact in brackets beside it. The post gate did not change. The sentence says "the shank or the holder" where the law cannot tell which of the two it was.
- The way out of a shank in material follows its cause, as measured: a stepdown deeper than the flutes is refused with any shank ("take steps of at most 15 mm, or use longer flutes", the button opens the stepdown); a shank wider than the cutter needs a neck, or a wider channel where it meets stock. With both, the stepdown comes first. Four measured cases run through the real generator and post in `shank_cases.rs`.
- The folded pill is red while a row stops the post. The kit's status row has no error kind (#6159), so the colour is painted over it.
- The button follows the cause: a parameter opens its field ("Choose tool", "Open Heights", "Open Stepdown", "Open Side"), a finding with no field shows its move, a stale path regenerates.
- A stored failure does not offer "Regenerate": the same inputs fail again. It opens the field, or the operation when the refusal names no field. "Regenerate" stays when the operations ahead were not ready (`GenFailure::ahead`). This changes a point of the entry of #6631.
- The counts say "2 stop the post · 1 failed · 2 to review". "failed" is a failed action that does not hold the post (for example preferences that were not saved). `Say::stops` marks a row that holds the post, so no count claims it for a different row.
- Order: what stops the post, failed actions, reviews, notes; the order of the program inside each.

**Dropped.** One row for each cause: an operation with four causes would hide the next operation, and the counts would not agree with the Browser.

**Kit gap.** The kit's report card has a Delete button that a derived issue cannot use (#7629, #6159). The list of causes is drawn below the card, as the card's details have no room for a button on each line.

**Overlap.** PR #7119 (#7058) changes the Checks rows (`checks.rs`) and adds a module line in `issues_card.rs`. This change does not touch the Checks rows.
