## #3638 - the optional `kinematics.default.urdf` block of a `.mch` file

**What was decided**

- One reader, `camcraft_post::machine::urdf`, gives the data (`UrdfSpec`)
  and the refusal list (`urdf_refusals`) from the same pass.
  `parse_mch_tree` takes the first refusal as its error. `validate_text`
  shows the full list. The two cannot disagree.
- The block is stored on `MachineTree.urdf` only. `parse_mch` and `Machine`
  do not read it, so no check and no post changes.
- A joint letter is the uppercase `name` of a `linear` or `rotary` part
  (its `id` where it states no name). This is the walk of `parse_mch`.
- `sign` is stored as `1.0` or `-1.0`. An unstated `sign` is 1 and an
  unstated `zero` is 0, in the object form too.
- `root_frame` states `offset`, `rpy` or the two. An unstated vector is zero.
- `file` refuses each `scheme://`, not only the three schemes that the
  issue names. It refuses `/...`, `\...` and a drive letter (`C:`) as
  absolute on each platform, because a machine file moves between systems.
- The `body` rule reads the raw part tree: a part with a `body` that is
  not null refuses the file when `urdf` is stated. The key `body` (#2591)
  is not on main, so the rule has no effect on a shipped file.
- A file with `urdf` and no `kinematics.default.parts` refuses: each joint
  letter is not a driven axis.

**Why**

Research #2593 selected this file contract. A machine model with a wrong
joint map moves the wrong axis in a collision check, so each mismatch is a
named refusal and not a silent default.

**Considered and dropped**

- A second validator in `crates/app/src/machine/validate.rs`. Two lists
  drift. The trunnion fields (#1962) already use one shared helper.
- Refusal of `..` in `file`. The issue does not ask for it, and a URDF file
  beside the machine folder is a legal layout. The loader of the URDF file
  (a later issue) owns that decision.
- A check that the URDF file exists or that the joint names are in it.
  This issue reads the `.mch` grammar only and opens no file.
- An integer type for `sign`. The consumer multiplies a joint value by it.

**Cost to change later**

Small. The types are pure data and have one producer. A new key is one
entry in the key list, one field and one test.
