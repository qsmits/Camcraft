## #7769 - The 3D guide's finish tolerance stays inside the program gate

Date: 2026-12-19

**Decided:** Keep the program gate's verdict tolerance (`DEV_TOL`, 0.01 mm). Set the bundled 3D Finish in `examples/guide-3d.camproj`, and the builder that writes that project, to a 0.01 mm tolerance.

### Measurements

Baseline `6be5a1f579406aaa7c0a4778c787f1ef8350fcd0`, macOS, debug `camcraft-cli` built from that commit. `camcraft-cli process` on a copy of `examples/guide-3d.camproj` (saved stamps, and the same file with both stamps set to null):

- tolerance 0.08 mm (shipped): exit 1, 16 cells, worst 0.06 mm, reached by 3D Finish1. No program.
- tolerance 0.04 mm: exit 1, 4 cells, worst 0.02 mm, reached by 3D Finish1.
- tolerance 0.02 mm: exit 0, program written.
- tolerance 0.01 mm: exit 0, program written.

The intrusion shrinks with the finish tolerance. It is a true cut below the model, not a mis-labeled cell. The gate is the display law on purpose: it does not reuse an operation's authoring tolerance.

**Why:** The guide has to post. Loosening the gate would let every finish spend its authoring tolerance into the part and still ship. Tightening this one example keeps the refusal, and the guide completes.

**Considered and dropped:** Treating 0.06 mm as a false positive and raising the gate to the finish's 0.08 mm tolerance. The cells are below the model by more than 0.01 mm.

**Cost to change later:** Low. One field on the example and the same field on the guide builder.
