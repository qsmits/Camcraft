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


mut z_ceiling crates/app/src/cutting_hole.rs "feed_ceiling([0.0, 0.0, 1.0])" "feed_ceiling([1.0, 1.0, 0.0])" $A cutting_data drill_897::the_feed_is_held
mut z_clamp crates/app/src/cutting_hole.rs "feed = ceil.floor();" "" $A cutting_data drill_897::the_feed_is_held
mut hole_feed_reader crates/app/src/cutting_hole.rs "OpParams::Drill { feed, .. } => Some(*feed)," "OpParams::Drill { .. } => None," $A cutting_data drill_897::the_feed_is_held
mut spot_only_spots_motion crates/motion/src/drilling/cycle.rs "tool.kind == crate::tools::ToolKind::SpotDrill && kind != CycleKind::Spot" "false && kind != CycleKind::Spot" cargo test -p camcraft-motion --lib tests_spot_to
mut spot_only_spots_app crates/motion/src/drilling/cycle.rs "tool.kind == crate::tools::ToolKind::SpotDrill && kind != CycleKind::Spot" "false && kind != CycleKind::Spot" $A spot_drill_verify spot_kinds_897::a_spot_drill_on_auto
mut cross_spot_to crates/motion/src/drilling/cross.rs "CycleChoice::FineBore { .. } | CycleChoice::SpotTo { .. }) {" "CycleChoice::FineBore { .. }) {" cargo test -p camcraft-motion --lib tests_spot_to
mut through_run_spot_to crates/motion/src/drilling/hole.rs "CycleChoice::Spot | CycleChoice::SpotTo { .. } | CycleChoice::Tap" "CycleChoice::Spot | CycleChoice::Tap" cargo test -p camcraft-motion --lib tests_spot_to
mut break_through_exclusion crates/app/src/operation/generate.rs "drilling::CycleChoice::Spot | drilling::CycleChoice::SpotTo { .. })" "drilling::CycleChoice::Spot)" $A break_through a_spot_dimple
mut ahead_cone crates/app/src/rest/ahead.rs "crate::tools::ToolKind::Drill | crate::tools::ToolKind::SpotDrill))" "crate::tools::ToolKind::Drill))" cargo test -p camcraft-app --lib rest::ahead
mut ahead_drill_flag crates/app/src/rest/ahead.rs "matches!(t.kind, crate::tools::ToolKind::Drill | crate::tools::ToolKind::SpotDrill));" "t.kind == crate::tools::ToolKind::Drill);" cargo test -p camcraft-app --lib rest::ahead
mut sim_plan_cone crates/app/src/stock_sim_plan.rs "crate::tools::ToolKind::Drill | crate::tools::ToolKind::SpotDrill => {" "crate::tools::ToolKind::Drill => {" $A spot_drill_verify spot_kinds_897::a_spot_to_a_stated
mut ui_idle crates/ui/src/egui_app/holes_page.rs "C::Spot | C::SpotTo { .. } | C::Tap" "C::Spot | C::Tap" cargo test -p camcraft-ui --lib holes_break_through
mut nan_flute crates/tools/src/spot_kinds.rs "!t.flute_len.is_finite() || " "" cargo test -p camcraft-tools --lib spot_kinds
echo REDCHECK-DONE
