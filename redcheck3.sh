#!/bin/bash
# Red-check for #897: each mutation must turn its pin red. Run at the repo root of a clean checkout.
export PATH=$HOME/.cargo/bin:$PATH
mut() { # id file old new testcmd...
  id=$1; f=$2; old=$3; new=$4; shift 4
  python3 - "$f" "$old" "$new" <<'PY'
import sys
f,old,new=sys.argv[1:4]
s=open(f).read()
if old not in s:
    print("MUTATION TEXT NOT FOUND"); sys.exit(3)
open(f,'w').write(s.replace(old,new,1))
PY
  rc=$?
  if [ $rc -ne 0 ]; then echo "RESULT $id: NOT-APPLIED"; git checkout -q -- .; return; fi
  "$@" > /tmp/redcheck-$id.out 2>&1
  t=$?
  git checkout -q -- .
  if [ $t -ne 0 ]; then echo "RESULT $id: RED (good)"; else echo "RESULT $id: STILL GREEN (bad)"; fi
}
T="cargo test -p camcraft-tools --lib"
M="cargo test -p camcraft-motion --lib tests_spot_to"
A="cargo test -p camcraft-app --test"
];" "];" $A stock_sim_document nc_a_spot_drill

mut old_cycle_word crates/app/src/project/params_impl.rs "(mouth * 1000.0).round() as u32" "(mouth * 100.0).round() as u32" $A tool_library spot_kinds_897
mut catalog_word crates/tools/src/catalog_asset.rs "KindWord::SpotDrill => ToolKind::SpotDrill," "KindWord::SpotDrill => ToolKind::Drill," $T the_catalog_reader
mut verify_cone crates/sim/src/verify/probe.rs "ToolKind::Drill | ToolKind::Taper | ToolKind::SpotDrill =>" "ToolKind::Drill | ToolKind::Taper =>" cargo test -p camcraft-sim --lib probe_meridian
echo REDCHECK-DONE
