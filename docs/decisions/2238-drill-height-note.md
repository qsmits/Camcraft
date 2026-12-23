## #2238 - Reuse the Drill height note across hole picks

The Drill branch of `resolve_params_with` reads clearance, top, optional bottom and optional retract. Keep those four heights, including each reference and offset, with the existing geometry and source inputs. Adding or moving a hole leaves this note unchanged. Comparing the complete draft would copy and compare the hole list per frame. Other operation kinds keep their existing keys because their height rules differ.

Each Drill height has its own check for a change to an unresolved reference and then a different offset. Another check adds, moves and removes holes without rebuilding the note. Generation and posting resolve their own inputs.

For the height geometry key, check for a raw stock mark before reading the program. With no mark, no source model can qualify. If a mark exists, ask the original stock reader every time so that changes to the mark or its source take effect. For viewport setup and selection fields, borrow the operation and copy just the requested field.
