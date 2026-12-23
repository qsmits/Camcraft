## #8000 - a tool name with a control character is refused at each door

**Decided.** One function, `camcraft_tools::tool_name::refusal`, holds the
rule that the tool rename had: a name with a control character
(`char::is_control`) is refused, and the message shows the name with the
character escaped. The rename, `AddTool`, `ImportTools`, the tool library
parse and the project load call it.

- The library parse and `ImportTools` both check. A machine tool table
  (Hurco, PathPilot) does not go through the library parse.
- The project load refuses the file and says where to remove the character:
  in the tool and in each operation that uses it. The save runs the same
  check.

**Why.** A name is one line of a `TOOL` record. A line break in it adds
records to the posted program (#7999).

**Dropped.**

- A silent repair at load (a space in place of the character): the document
  would differ from its file, and an operation names its tool by that name.
- The check inside `reserved`: the model copy uses that function too, and its
  message would speak of a tool.
- Setup names and operation names: they have more doors. They are a follow-up.

**Cost to change later.** One function. A project that holds such a name does
not open until the name is corrected in its file.
