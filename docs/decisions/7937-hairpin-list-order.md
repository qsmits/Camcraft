## #7937 - The list of the hairpin plan is not a cut order; the link stage (b4) orders the strokes

**Decided.**

- `HairpinPlan::strokes` keeps its order: by rank (branch A first), then by
  front. The list is not a cut order, and no caller cuts it in that order.
- The link stage (step b4 of `docs/design/path-kernel-k0-rev3.md` 7.3) orders
  the strokes. Its rule: a stroke of a front is cut only after the strokes of
  the fronts before it. The hairpin stage reads the new material of each
  stroke in that order.
- The doc of `HairpinPlan` names the stage b4 and the reason. The law
  `hairpin_load_the_list_of_the_diamond_is_not_a_cut_order_and_the_front_order_is`
  pins the answer.

**Readings** (diamond pocket R25, step 1.6, first front 12; the deepest new
material of a cut, the limit is 2.0 mm):

| Cut order | Deepest cut |
|---|---|
| the order of the list (by rank, then by front) | 3.200 mm |
| the front order | 1.801 mm |

The rank of a branch changes between two fronts of the diamond. Thus the list
has a stroke of a front before the stroke of the front before it.

**Why.**

- The two answers that the issue permits are a sorted list, or a doc and a
  decision file that refuse the cut-order reading. The fix of review
  6422323311 on PR #7639 started the second answer in the doc and in
  `4895-b3-hairpin.md`. It had no law, and the doc did not name the stage that
  orders the strokes.
- A list in front order is safe, but the tool changes the branch after each
  front, and each change is a lift. A better order follows the biarcs from
  front to front. That needs the lifts, and the lifts are the link rule.
- Nothing cuts the list today. No caller on `main` reads the plan, and posting
  is held for the path kernel.

**Dropped.**

- A sort by front in the hairpin stage: it hides the choice of the lifts in a
  stage that does not see them. The law `hairpin_turns` pins branch A first.
- A sort by the chain of the biarcs in the hairpin stage: it is the work of b4,
  and a chain that starts late has no rule yet for its first stroke.

**Cost to change later.** Low. One sort in `crates/pathkernel/src/hairpin/mod.rs`,
its doc, and two laws. If b4 changes the list to a cut order, the new law goes
red and must change with it.
