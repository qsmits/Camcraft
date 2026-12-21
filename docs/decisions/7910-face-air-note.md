## #7910 - A Face that cuts only air says so by name

**Decided.** A Face whose every cut stands at or above the material top
gets the path note `FACE_AIR_NOTE` ("Face cuts no material: ...",
`crates/app/src/operation/air_law.rs`). The material top is the stock top
and the highest vertex of the Face's source and of the setup's parts that
the Face keeps, so a part that stands over the stock top is material. A cut
exactly at the top removes nothing: the floor of the proof is the top less
the height tolerance `Z_TOL` (1e-6 mm). The proof is the one of the 3D
finish all-air note (`verify::cuts_no_material`: upright, planar cuts only),
so a tilted Face is never noted. The op page shows the note as a warning
line, so the operation reads "Review" and the Issues card has a row for it;
the MCP `generate` and `verify` rows carry it in `notes`. The note is
advisory, like the finish note: nothing unsafe happens, so it does not hold
the post. Pins: `crates/app/tests/face_air.rs`,
`crates/ui/src/egui_app/tests/issues_card/state_words/face_air.rs` and the
`air_law` unit tests.

**Not decided here (left to the maintainer): the default Cut Z of a new
Face.** It stays the stock top (`seed.rs`, `kinds.rs` `seed_face`). The
issue asks for the part top. Measured on a block (part top Z 20, stock top
Z 22, 6 mm end mill):

- `main` 63e42ad9fd: Cut Z Top of model gives one level at Z 20 with no
  stepdown, and also with a stepdown of 0.5 mm (a Face without Top Z
  ignores its stepdown, #6549).
- Open PR #6588 (head b5180bc318): the same with no stepdown; with a
  stepdown of 0.5 mm it stages Z 21.5, 21.0, 20.5, 20.0 from the stock top.

So on `main` a part-top default cuts the whole stock over the part at one
level, however thick it is. Options: (1) part top plus a seeded
stepdown, after #6588 merges; (2) part top with one pass; (3) keep the stock
top and rely on this note; (4) refuse a Face that cuts no material. About 78
files under `crates/` (other than this PR's) build a new Face from the seed
(`seed_params` or MCP `add_operation`), so a changed default moves many tests
and goldens and needs its own PR.

**Dropped.** A note for a Face that only re-cuts what an earlier operation
already removed: it needs the in-process stock, which #6588 reworks for the
Face (#7213). A warning that holds the post: an air pass is not unsafe.

**Cost to change later.** Low: one note and one test file; the default
question is open.
