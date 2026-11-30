## #4723 - Passive M codes in the G-code parser

**What was decided.** `ParseOptions::passive_m: Vec<u16>` lists the machine
M codes that move no axis (for example a clamp, a door or a conveyor
signal). Each listed code on a block is kept as a `PassiveMEvent { line,
code, section, after_move }` in `ParsedProgram::passive_m`, in program
order. It moves nothing, and the rest of the block runs as usual.
`after_move` is the last move before the event, the move of its own block
included, as for `StopEvent`.

- An M code that is not listed and that the parser does not know is
  refused as before (`UnsupportedCode`). The message now names the
  `passive_m` option and the `--passive-m` flag of the check front end
  (#2586).
- `camcraft-sim check --passive-m <M codes>` (#2586, merged as #4471)
  gives the list: `10,11` or `M10,M11`, each a whole number from 0 to
  65535. A value that is not an M code is refused by the flag name. The
  parser then refuses a code that it reads itself, as above. The flag is
  in `check --help`.
- `parse_with` checks the list before the first block. A code that the
  parser reads (M0, M1, M2, M3, M4, M5, M6, M7, M8, M9, M30, M88, M89) or a
  subprogram code (M98, M99) is refused as `InvalidOptions` with the field
  `passive_m[i]` and the code name.
- A listed code that occurs two times on one block is refused ("duplicate
  M10 on block"). Two different listed codes on one block are kept, in
  written order. This follows the existing block rules: the parser accepts
  M codes from different groups on one block (`M3 M8`), and refuses a
  repeat of the same code (`M6 M6`) or two codes of one group (`M3 M4`).
  The parser does not know the group of a machine code, so it treats each
  listed code as its own group.
- An empty last section is kept when a passive event names it, as for a
  dwell or a stop.

**Why.** Machine M codes that move no axis stop the simulation of a whole
program, but they do not change the toolpath. The caller knows the machine,
so the caller lists them. The event keeps the code and its line for a
consumer that wants to show it. A code that the parser reads changes the
modal state (spindle, coolant, tool, program end). If it were passive, the
parser would show a wrong state without a refusal, so it is refused as an
option value.

**What was considered and dropped.**

- `BTreeSet<u16>` instead of `Vec<u16>`. A set has no repeats and a fixed
  order, but the issue names `Vec<u16>`, a front end makes a list from
  `--passive-m 10,11` directly, and a repeat in the list is harmless (the
  lookup is the same). The list is short, so a linear lookup is fast.
- `u32` (the width of the lexer code number). The issue names `u16`, and
  machine M codes are short numbers. A code above 65535 cannot be listed,
  so it is refused as an unknown code.
- An event order inside the block (before or after the motion). The crate
  does not model when a controller runs a machine code inside a block;
  `after_move` only gives the place in the move list.
- The option with no front end. The review found that the parser message
  names `--passive-m`, but no front end read that flag. The check front
  end (#4471) is merged, so this change adds the flag there too.

**Cost to change later.** `ParseOptions` and `ParsedProgram` have a new
public field. A caller that builds either struct with all its fields must
add it (one test did). A change to the set of codes that the parser reads
must change `READ_M_CODES` in `crates/gcode/src/passive_m.rs`; the parse
suite test `every_code_is_either_read_or_can_be_passive` fails when the two
lists differ.
