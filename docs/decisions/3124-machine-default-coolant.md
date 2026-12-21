## #3124 - A machine file states the coolant that new operations start on

### The key is `tool_station.default_coolant`

Chosen: an optional word next to `coolants`, on the head's tool station
(or at `tooling.default_coolant` beside a list kept at the tooling root).
It takes `Off`, `Flood`, `Mist`, `Air` or `Through-tool` (the coolant names
the posts read, case-blind; `Through-spindle` reads too).

- Unstated or `null`: the old rule (`CoolantMode::machine_default`, "Flood
  wins") stays, so each other shipped and user file reads as before.
- The `.mch` reader refuses, by the key it read: a word that is not a
  mode, a value that is not a string, and a mode that the coded list does
  not post. `Off` is always good: it asks the machine for nothing.
  `Flood` is good on an empty list, as `machine_default` reads one: the
  posts refuse no flood ask on a machine that states no list. Each other
  mode on an empty list is refused, as the posts refuse its ask there.
- The same check runs on a stored machine (`Machine::tooling_refusal`, so
  `is_sane`, `LoadMachine`, a setup's own machine, project open and the
  MCP `edit_machine` patch all refuse it). A new op never starts on a
  coolant that its own post would refuse.
- The machine editor's validator names the key
  (`camcraft_post::machine::default_coolant_refusal`). The editor shows no
  field for it yet; it keeps the key on save (it writes unknown keys back
  as read). A user edits it in the file.

Dropped: a document or application preference (the coolant is a fact of
the machine, and the issue asks for the machine file); a change of the
"Flood wins" rule itself (it would move the default on industrial files
that list Flood beside Air); reading `none` as Off (refusing it is the
stricter choice).

### Which files declare Off

The issue: "the Grbl, grblHAL, TinyG and Sienci AltMill files declare Off".

Chosen: the six files the issue lists (Grbl 3-axis, grblHAL 3-axis, TinyG
3-axis, Sienci AltMill 2x4, 4x4, 4x8) and also grblHAL 4-axis. The 4-axis
file is a grblHAL file with the same Flood M8 / Mist M7 list, so the
issue's words cover it.

Not changed: the router files with no coded coolant list (Shapeoko,
X-Carve, WorkBee, FluidNC 3040, Genmitsu 3030). They keep the old rule.
That is a separate question (what a Flood op posts on a machine that
states no codes), not this issue.

### Documents saved before this change

A project embeds its own copy of the machine. Opening it does not read the
`.mch` file again. So a document that already mounts one of these machines
keeps its stored copy without the key, and its new operations still start
on Flood. Choose the machine again (the machine picker, or MCP
`load_machine`) to get the new default. Each operation keeps the coolant that it stores, so nothing an
existing document posts changes.

The shipped router example (`examples/first-router-part.camproj`, Sienci
AltMill 4x4) embeds its machine too. Its machine copy now states
`"default_coolant": "off"` (one line, the value the generator writes;
the test `the_shipped_router_example_starts_new_ops_on_off` pins it). The
file was not regenerated whole: a regeneration also rewrites unrelated
rounded numbers in the stored toolpaths.

### The project file: a new optional key, no version step

A project saved with one of these machines now writes
`"default_coolant": "off"` in its embedded machine. This is not a breaking
schema change, so `PROJECT_VERSION` stays at 88:

- The key is optional (`serde(default)`) and is not written when unset.
  A project with any other machine writes the same bytes as before.
- `Machine` and `MachineDto` do not deny unknown fields, so a v88 reader
  without this change opens the file and drops the key.
- Each operation stores its own coolant (`"off"`, or no key for Flood).
  An older build posts each existing operation exactly as this build does.
  Only an operation created in the older build starts on Flood, which is
  that build's own behaviour. If the older build saves the file again, the
  key is gone and the machine falls back to the old rule.
- The ladder steps a version where an old reader would drop a field and
  post moves different from the ones the author saw (`file.rs`, v88). That
  does not happen here.

Cost to change later: one word in each machine file.
