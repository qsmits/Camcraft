## #8772 - a cut with no part names the gouge check that did not run

**What was decided.** A program with no judged part still posts. Facing
plain stock is normal work, so the post does not refuse. It carries one
line, the same sentence in Issues, and the Collision check reads "partly
checked": "No part to check against: the gouge check did not run".
Deleting the last part of a program that still has an operation says
"it was the last part, so the gouge check will not run". The delete
still happens. A model an operation or a from-model stock names is
still refused (#5860). A raw-stock-only source that leaves no other
body is still a refusal (#1094), not this note.

**Why.** Stock simulation with no model finds no gouge cell, and that
clean reading was counted as a verdict. After the part was deleted, a
face that had been refused posted with `not_judged` empty. The existing
test `a_judged_program_posts_exactly_as_before_with_no_line` stated that
silence. The issue's proposal is the repair: name the check, do not
refuse. This behaviour is not on the maintainer's short list in
`docs/process/roles.md`, so the recommended option is taken here.

**Considered and dropped.**
- *Refuse every program that has no part.* A face of a box with no
  model is ordinary work. The issue says the post goes out.
- *Ask the maintainer which option to take.* The choice is a product
  behaviour outside the short list. No agent asks about those.
- *Reuse "stock sim did not judge this program".* The sim did run. It
  had no part to compare with, which is a different fact.

**Also decided, after the pre-read of head `a6bb9b93be`.** The same
sentence is joined on the arms the column engine does not judge (a
tilted, rotary, turning or wire program, and a refused wall
refinement). The sim's own line stays in front of it. The Collision
cause keeps that whole line, so a second note is not dropped. The
script path `Request::DeleteEntity` returns only whether the delete
happened, and it has no status line. The note stays on the two GUI
deletes and on `delete_model`, which are the three deletes above.

**Cost to change later.** One sentence (`posting::NO_PART`), every
arm of `judge_clause` that can run with no part, the Collision and
Issues readings of that sentence, and `last_part_loss` on the three
deletes.

**Also decided, after the pre-read of head `5e7b67f1af`.** The Issues
row peels `NO_PART` before it asks whether the refusal already says the
rest. The refusal is the sim line alone, so a contains of the joined
line was always false and the reason was a second note. The tilted
plain-stock face uses a clearance above the stock (local Z 45, cut at
29.5 on a B90 face of the 60 mm box) and the test requires the post to
go out. Left as a note: a housing gap still appends ` Note:` after a
sim line that has no full stop. The other open notes of that pre-read
(a raw-stock-only delete, the MCP wording, the guide page) stay open.
