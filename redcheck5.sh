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



mut plan_cone crates/app/src/stock_sim_plan.rs "crate::tools::ToolKind::Drill | crate::tools::ToolKind::SpotDrill => {" "crate::tools::ToolKind::Drill => {" cargo test -p camcraft-app --lib stock_sim_plan
mut peck_spot_to crates/ui/src/egui_app/holes_page.rs "| camcraft_app::drilling::CycleChoice::SpotTo { .. }) { auto_value" ") { auto_value" cargo test -p camcraft-ui --lib holes_spot_to
mut peck_spot crates/ui/src/egui_app/holes_page.rs "if !matches!(cycle, camcraft_app::drilling::CycleChoice::Spot |" "if !matches!(cycle, camcraft_app::drilling::CycleChoice::SpotTo { .. } |" cargo test -p camcraft-ui --lib holes_spot_to
echo REDCHECK-DONE
