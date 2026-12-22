## #7916 - Pins for the four fixture yaw guards, and true refusal texts in the #6884 record

**What was decided.** The four SHOULD-FIX findings of #6954's review are
answered with tests and corrected records; no product code changes.

- `crates/ui/src/egui_app/fixture_yaw_tests.rs` holds one pin for each guard
  (vise, plate, accessory, profile fixture), through the dialog's own Place
  command. Each asserts the whole refusal text, that no fixture lands and
  that the history stays clean, and then that 90 degrees lands turned.
- `6884-ui-finite-checks.md` now says that the four page guards exist, lists
  the stock yaw, and records the refusal texts before and after #6954. The
  doc comment of `commands::from_euler_degrees` quotes the text that shows.

**Why.** With all four guards replaced by the unchecked `quat_from_euler`,
the whole `camcraft-ui` lib suite stayed green: a NaN yaw said "placed ..."
and landed an unrotated fixture. The existing pins hold the WCS, the place
draft, the stock and the quarter turns, not these four.

**Considered and dropped.** `CommandError::Needs` in `angles.rs`, which the
review recommends: it drops the "invalid parameters: " prefix, so it changes
what a user and an MCP client read. This issue corrects the record; the
wording stays a separate choice.

**Cost to change later.** Small. A move to `Needs` changes three lines in
`angles.rs`, the constant `LAW` of the new pins, the doc comment and the
wording table.
