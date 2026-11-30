## #4711 - A fixture profile DXF that states no units is refused

**What was decided.** The spun and extruded fixture profile imports refuse a
DXF file that states no units (`$INSUNITS` absent or 0). The refusal names
`$INSUNITS`. One rule, `dxf_scale` in
`crates/geometry/src/dxf_profile_units.rs`, serves the two import paths and
the depth annotation.

The caller can state the drawing unit. `spun_from_dxf_with_units` and
`extruded_from_dxf_with_units` take an optional unit. The
`InsertProfileFixture` DXF constructors and the MCP tool `import_dxf_fixture`
(`units`: `mm` or `inch`) pass it in.

A unit that the file states wins over the stated unit. The stated unit is a
fallback only.

**Why.** The import read such a file as millimetres with no message. A
drawing made in inches gave a fixture solid 25.4 times too small. The
collision check then passed against a solid of the wrong size. The sketch
DXF import and the STEP import already refuse this input.

The file's unit wins because the tool holder import (`import_tool_holder_dxf`)
has the same fallback rule. Two different rules for two profile imports
would be a trap.

**Considered and dropped.**

- A refusal with no way to state the unit. The MCP caller would have to
  edit the drawing. The issue asks for an explicit import parameter.
- The stated unit overrides the file's unit (the rule of `import_dxf` for
  sketches). A wrong argument would then silently rescale a file that is
  correct.
- A units control in the fixture profile dialog. This is a UI change with a
  layout test and screenshots. The dialog now refuses the file by name, which
  is safe. The control is follow-up work.
- A changed signature for `spun_from_dxf` / `extruded_from_dxf`. The plain
  functions keep their signature and refuse, so each caller that states no
  unit is safe by default.

**Other notes.** `dxf_scale` moved out of `dxf_profile.rs` into the new
module. That file was 411 lines and is now 404; the new rule did not make it
longer.

**Cost to change later.** Small. The rule is one function. A change to
"stated unit wins" is one match arm and its two tests.
