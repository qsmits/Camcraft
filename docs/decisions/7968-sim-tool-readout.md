## #7968 - The tools on the Simulate playback card

**Decided.**
- The place line names the tool that cuts: `{operation} · T{n} {tool} · {move}`. The T number is the number that the tool posts as (`tool_numbers::numbers`). A tool with no free number reads `T?`.
- The tip of each timeline segment adds the tool of its operation in parentheses, for example "Go to the start of Contour2 (T2 EM-0300-2FL)". The painted segment name stays the operation name.
- The timeline marks each tool change with a thin line across the bar: the first tool at the start, then each operation run whose tool is not the tool before it. A mark has a hover tip ("Tool change to T2 EM-0300-2FL at 00:01") and the same AccessKit label. A mark senses hover only, so a press on it still moves the playhead.
- The card reads the tools from the document one time for each script, and builds the change marks with their labels and tips at the same time (review of 1a1ad21ae). The cache is a field of the readout cache (`sim_readout::ReadoutCache::tools`), keyed on the script `Arc`, as the readout's depths are. A still frame builds no list and no label, and the marks draw under the span `ui/playback_tool_marks`. `State` gets no new field.
- The operations guide says what the readout, the marks and the tips show.

**Where it is decided.** `crates/ui/src/egui_app/playback_card/tools.rs` (`place`, `changes`, `segment_tip`, `draw_marks`, `ToolsCache`), with hooks in `playback_card.rs` (the place line), `playback_card/timeline.rs` (`Rows::tools`, the tips, the marks) and `sim_readout.rs` (the cache field).

**Why.** The issue's "What should happen". The 3D view draws the outline of the current tool, but two tools of near sizes look the same. The T word is what the posted program and the setup sheet say, so the card uses it.

**Dropped.**
- A tool name painted under each segment. The names row holds the operation name, and a narrow segment would clip a longer text. The tips and the marks carry the tool.
- A mark that seeks to its change when clicked. A click on a segment name already goes to the start of its operation, which is where a change happens.
- A new `State` field for the cache. The readout cache already keys on the same script.
- A tool for each section of an external NC program. Those sections are not operations of the document, and their names already say `T<n> (line <m>)`, so they get no tool and no mark.

**Cost.** The place line is longer by the tool label. In a narrow card it truncates as before.

**Cost to change.** `tools::place` holds the place-line law and `tools::changes` holds the change law, each in one place.
