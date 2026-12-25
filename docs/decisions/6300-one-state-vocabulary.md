## #6300, #6292 - One vocabulary for the state of an operation

**Decided.**

- `operation_state::Word::text` is the one function that gives the state word. The Browser row, the band of the operation page, the Properties chip and the Status column of the Post window all write its text: Up to date, Needs regenerate, Never generated, Review, Incomplete, Refused, Failed, Suppressed. Before, one state had up to four names ("stale", "Stale", "Needs regenerate"; "Ready", "Generated", "OK", "current").
- "Suppressed" is a state. It wins over what the path says, because a suppressed operation is not in the program (`active_program`). The row is dim and has no mark. `OperationState::path` keeps the state of the path itself: the Checks tab still fails on a collision of a suppressed path, and a generation that ends in a refusal still reports it.
- The Issues card has no failed row for a suppressed operation, as it holds no post. A refused run of it is one note.
- A blocked operation and an operation that the post refuses are both "Refused". The reason tells them apart, and it is in the Issues card. `Word` keeps both values.
- On a Browser row a quiet state (Up to date, Never generated) is its glyph. "Needs regenerate", "Suppressed" and "Review" add their word where it fits whole. The word gives way before the name is cut, so no row shows a cut word ("Needs ..."). The word is always the accessible value and the tooltip. The longer words made this necessary now; slice 10 does the rest of the row design.
- "Incomplete" keeps its own word (the Prime Directive names it).
- The Post window no longer says "Ready" or "Generated". "Up to date" says how old the path is and claims no check (#7037). The verification line above the table says what the checks found.
- The folded Browser counts "N refused", "N failed", "N to regenerate", "N never generated" and "N to review". It does not count a suppressed operation or its warnings.

**Why.** A user who reads two words for one state looks for two causes.

**Dropped.** "Never generated" for a blocked operation (the proposal of the design). A blocked operation can have a path, so the word would be false, and the row would lose its error mark.

**Cost to change.** A word changes in one place, plus the tests that pin it (`each_status_word_is_pinned`).
