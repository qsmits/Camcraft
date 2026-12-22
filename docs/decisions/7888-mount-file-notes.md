## #7888 - Pins for the header notes of a program that posts several files

**What was decided.** The open SHOULD-FIX finding of #7415's review is
answered with tests only. Each file of a program over several mounts, and each
file of a per-operation post, carries the header notes of its own setups and
none of another's:

- the bake-yaw note and the Bake warning (#6771), in
  `crates/app/tests/wcs_rotation_carry/grbl_bake_warning.rs`: three setups on
  three posts, turned 90, 30 and 0 degrees;
- the exact-ride note (#6594), in
  `crates/app/tests/chamfer_open_edges/exact_ride_files.rs`: the ride and a
  face operation in the first setup, a face operation in the second.

**Why.** The notes were already right on main, but no test turned red when
`post_each` gave an empty setup list to `document_program_id_for_setups`. The
two notes then fail in opposite ways: the bake-yaw note disappears from each
file, and the exact-ride note appears in each file, also in one without the
ride. The per-operation post reads the same seam, so it gets the same pins.

**Considered and dropped.** A test of `document_program_id_for_setups` alone:
it does not show which setups the post gives to it. An exact ride in both
mounts: the rule proves a ride in the first setup of the program only, so the
second file can never hold one.

**Cost to change later.** None in product code. A new header note that depends
on the setup gets its case in these two suites.
