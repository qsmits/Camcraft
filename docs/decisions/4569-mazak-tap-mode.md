## #4569 - Mazak G84 states its tapping mode, or is refused

**Decided.** The Mazak post refuses each G84 tap by name until the post
option `tapMode` states the control's tapping mode:

- `unstated` (the default): the tap is refused. The refusal names the
  operation and the option.
- `asynchronous`: `F` is the feed per minute (pitch x S), as before. The
  0.01 percent pitch check of #3699 stays.
- `synchronous`: `F` is the thread pitch (F / S), mm at four decimals or
  inch at six, with its point. A pitch that cannot be written within
  0.01 percent is refused by name.

**Why.** A G84 block without `H` leaves the mode to a control parameter.
The control fact graph records this for the Matrix EIA/ISO manual (facts
`G84 H` and `G84 F`): in the synchronous mode `F` is the pitch. The post
cannot read that parameter. The old output `F600.` cuts the correct
pitch only on a control in the asynchronous mode. On the other control
it is a wrong pitch: a silent wrong answer (Prime Directive).

**Dropped.**
- Write the `H` selector. The post has no confirmed public statement of
  the `H` values on each Mazak control generation, and the defaults
  differ between manuals. A wrong `H` is the same wrong pitch.
- Default to `asynchronous`. That keeps the old goldens, but it keeps the
  unsafe guess for each user who does not read the option.
- A machine file field. The mode is a control parameter of one machine,
  but the machine schema has no tapping-mode field yet. A post option
  needs no schema change. A later machine field can set the option.

**Cost to change later.** A Mazak program with a tap now needs the
option. The Mazak tap goldens are posted with `tapMode` set to
`asynchronous`, so their bytes do not change. If a later machine field
states the mode, the post reads it before the option.
