#!/bin/bash
# mutation check of #6374 S4: each mutant must turn a pin red. Not for merge.
cd "$(git rev-parse --show-toplevel)" || exit 2
run() { # name file from to testcmd
  n="$1"; f="$2"; a="$3"; b="$4"; shift 4
  python3 - "$f" "$a" "$b" <<'PY'
import sys
f,a,b=sys.argv[1:4]
s=open(f).read()
assert a in s, "mutant text not found"
open(f,'w').write(s.replace(a,b,1))
PY
  if [ $? -ne 0 ]; then echo "MUTANT $n: NOT APPLIED"; return; fi
  if "$@" >/tmp/mut-$n.log 2>&1; then echo "MUTANT $n: SURVIVED (tests green)"; else echo "MUTANT $n: killed"; fi
  git checkout -q -- .
}
U="cargo test -p camcraft-app --lib thread_holes"
M="cargo test -p camcraft-app --test mcp -- hole_threads::the_plate_names"
C="cargo test -p camcraft-app --test commands_undo -- detect_threads"
run axis crates/app/src/thread_holes.rs "<= AXIS_MATCH_MM &&" "<= 1000.0 &&" $U
run zoverlap crates/app/src/thread_holes.rs "z[0] <= hi + Z_SLACK_MM && z[1] >= lo - Z_SLACK_MM" "true" $U
run upright crates/app/src/thread_holes.rs "< UPRIGHT_SIN" "< 10.0" $U
run replaced crates/app/src/mcp/hole_thread_view.rs '"replaced": false,
        "note": format!("modeled thread {}, not replaced: the hole stays' '"replaced": true,
        "note": format!("modeled thread {}, not replaced: the hole stays' $M
run notag crates/app/src/mcp/hole_thread_view.rs 'cell["modeled_thread"] = tags[0].clone();' '' $M
run facets crates/app/src/mcp/detect_threads.rs "graded.mesh.facets[..] != now[..]" "false" $C
run invert crates/app/src/commands/detect_threads.rs "modeled_threads::put_raw(world, &e, self.prev.as_ref());" "" $C
run notchecked crates/app/src/thread_holes.rs 'Read::Missing => Named::NotChecked("threads not checked: the model has STEP text and no scan record; run detect_threads".to_owned()),' 'Read::Missing => Named::Checked { threads: Vec::new(), ranges_valid: true },' $C
