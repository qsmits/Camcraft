## #6367 - Face: a picked planar face proposes the finish plane (slice 1: data and the heights key)

**What was decided.** Slice 1 adds the proposal only. The proposal is
`operation::face_plane::finish_plane`. It reads the picked faces of a Face
and returns the finish plane they name: the face height, the stock top and
the removal thickness, all in setup Z. A pick that names no single plane
facing up along the tool axis gets a named refusal:

- an edge, chain, vertex, wall or sketch pick;
- a face that is not planar, that slopes (its own Z varies by more than
  0.1 µm), or that faces down (outward normal, from the body's winding);
- faces at several heights (the refusal lists them);
- a face above the stock top, below the stock bottom, or outside the
  stock's plan;
- a tilted Face, or a Face over its whole source.

The viewport heights key shows a "Picked face" row under the Cut row. The
row gives the face height and "(N mm under the stock top)", or a short
form of the refusal. The selection and the cut reference are then shown
side by side, as the UI audit comment of 10 December 2026 asks.

**Why.** The audit comment says that this display can ship before the
finish-plane change. Every change to posted output waits for open PR
#6588, which stages the Face stepdown from the stock top. Without that
staging, a new Face with Cut Z at the picked face would take the whole
removal in one bite. In the issue's test 1 that bite is 2 mm where at most
0.75 mm is allowed. Therefore:

- the default Cut Z of a new Face stays at the stock top (pinned);
- no generation code changes;
- the slice does not touch `face.rs`, `face_stage.rs`, `stamp.rs`,
  `top_stock/`, `generate.rs` or `mill2d_page.rs`, the files that #6588
  changes.

**Memo.** The proposal reads the picked faces once for each exact input:
the picks, the meshes and the poses. It uses the selection-span memo of
#6629, which now keeps two kinds of answer (a span, or the picked flat
faces). Without the memo, the heights key would hash the whole mesh for
the winding verdict on every frame (frame-cost rule, `crates/ui/AGENTS.md`).
The stock check is not kept: it reads the stock box, which the key already
reads every frame.

**Considered and dropped.**
- Setting Cut Z to `TopOfSelection` by default for a new Face with a
  picked face. Dropped until #6588 merges (single-bite reason above).
- Classifying "up" from the feature's normal alone. The feature normal is
  independent of winding, so a bottom face would read as up. The outward
  normal from the facets' winding is used instead (`pick::align::outward_normal`),
  with its refusal for an open or inside-out body.
- A tolerance in degrees for "sloping". The face's own Z spread decides,
  because that spread is what would be cut or left behind.

**Cost to change later.** Low. The proposal is a pure read. Later slices
(the default for a new Face, test 1 on posted output, the terrace,
shoulder and island check of test 2, and the override that survives save
and reopen) build on it, and none of them is in this slice.
