## #7917 - The switch findings judge the post of the setup that the switch edits

**Decided.** `switch_findings(world, kind, Some(setup))` judges the post of that setup: its own, else the document's (`posting::post_of_setup`). Before, it judged the active setup's post. This reverses the second item under "Dropped" in `6885-machine-modes.md`, which kept the active reading until a switch edits a setup that is not active. That file stays as the record of the old choice.

**Why.** MCP `load_machine` takes any setup in `setup`. With Setup1 on a mill post and an active Setup2 on a lathe post, a lathe on Setup1 answered `fits: true`, and a mill on Setup1 warned about the post of Setup2. `post_offer` and `posts_with` in the same answer already read Setup1.

**Unchanged.**

- A switch with no setup named (`None`) reads the active setup's post, as `post_offer` and `posts_with` do in the same answer. In the ribbon, a target is always the active setup, and there is no target only when the document has at most one setup. Thus the ribbon's prompt does not change.
- The status chip (`post_mismatch`) reads the active setup's machine and the active setup's post. The two belong together, and the chip shows that post's name.

**Dropped.**

- Pass `None` straight to `posting::post_of_setup`. There, `None` is the first setup, not the active one, so the answer for a mount on the document would change to a setup that nobody named.
- Judge each setup that follows the document's machine when the mount is the document's. The findings hold one post, and `post_offer` and `posts_with` have the same limit. That is a change of the answer's shape, not part of this finding.

**Cost to change later.** Low: one argument, held by one unit test and one MCP test.
