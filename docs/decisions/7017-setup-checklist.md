## #7017, #7633 - The headers of the Setup home are the checklist

**Decided.**

- Each group header has one mark: a tick (set), a ring (not set yet), "!" (an Issues row points here) or a dash (optional and empty). While the group is folded it shows one line of facts, for example "G54 · top of stock, front-left corner".
- The guide "Set up first" under the Browser goes, with its file and its button. The question for the machine is now the open Machine group with one primary button, "Choose machine…". The group opens by itself once for each setup without a machine; a fold by the user stands.
- What a person did not choose says so. The line of a default machine starts with "default", and the open group says it in a sentence. A proposed stock has "!" and starts with "proposed", never a tick. The word stands first, because a narrow pane cuts the end of the line.
- A work zero that nobody placed is the model origin, and each place that names it says so: "G54 · model origin (not placed)" in the group, the compass, the chip and the origin line. Once the setup has an operation, one Issues row asks for a look, with "Set work zero" and "Model origin is right". It does not hold the post (owner, 21 Dec). The second button sets the zero at the model origin with the existing command: the program does not change, the answer is saved with the project, and no new file key is needed. An older project without a placed zero asks once in the same way.
- One primary button at a time: "Use this stock" while a stock is proposed, else "Choose machine…" while there is none.
- A mark only reads the document. It is not a gate: a tick says that a fact is set, not that a check passed. The generators and the post keep their own gates and texts.
- The reason behind "!" is in the Issues card only.

**Considered and dropped.** The kit's `check_status_line` for the header: its glyphs are private and it has no fold. The strokes are painted in `op_page/groups.rs` until the kit offers them.

**Cost to change.** One function for each group in `setup_home/checklist.rs`.
