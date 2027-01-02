#!/bin/bash
# Scratch job of an audit: runs the harness, the pinning tests and the named mutations.
set -u
T=crates/cl/src/cl/tilt_chain.rs; U=crates/cl/src/cl/tilt_unread.rs
harness(){ echo "=== HARNESS $1"; cargo test -p camcraft-post --test script_rotary audit_10354 -- --nocapture; echo "=== END $1 exit $?"; }
pins(){ echo "=== PINS-CL $1"; cargo test -p camcraft-cl --lib tilt_chain_tests; echo "=== END PINS-CL $1 exit $?"
  echo "=== PINS-POST $1"; cargo test -p camcraft-post --test script_rotary tilt_chain_unread; echo "=== END PINS-POST $1 exit $?"; }
back(){ git checkout -q -- $T $U; git status --short -uno; }
git log --oneline -3; rustc --version
case "$1" in
harness) harness "$2";;
full)
  harness head; pins head
  # J1: the refusal is gone
  perl -0pi -e 's/if v\.abs\(\) > DUST && r\.direction\[k\] < 0\.0 \{/if false \&\& v.abs() > DUST \&\& r.direction[k] < 0.0 {/' $U; git diff --stat; git diff -U0 $U
  harness J1; pins J1; back
  # J2: the second solution has a wrong B
  perl -0pi -e 's/lattice_angle\(wrap\(180\.0 - first\[1\]\)\)/lattice_angle(wrap(-first[1]))/' $T; git diff -U0 $T
  harness J2; back
  # M1: the letters are judged before the solve, as on main
  perl -0pi -e 's/let step = solve_pair\(/check_reversed(ra, rb, [a, b])?;\n        let step = solve_pair(/; s/if step\.broken\.is_none\(\) \{\s*check_reversed\(ra, rb, \[step\.joints\[0\], step\.joints\[1\]\]\)\?;\s*\}//' $T; git diff -U0 $T
  pins M1; back
  # M2: the broken guard is gone
  perl -0pi -e 's/if step\.broken\.is_none\(\) \{/if true {/' $T; git diff -U0 $T
  pins M2; back;;
esac
echo "=== JOB DONE"
