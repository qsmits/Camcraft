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
mut depth_formula crates/tools/src/spot_kinds.rs "0.5 * mouth / th" "mouth / th" $M
mut depth_flute crates/tools/src/spot_kinds.rs "depth > t.flute_len + 1e-9" "depth > t.flute_len + 1e9" $T spot_kinds
mut depth_wide crates/tools/src/spot_kinds.rs "mouth > t.diameter + 1e-9" "mouth > t.diameter + 1e9" $M
mut center_cycle_refusal crates/tools/src/spot_kinds.rs "(t.kind == ToolKind::CenterDrill).then" "(false).then" $M
mut floor_refusal crates/motion/src/drilling/spot_to.rs "bottom < h.floor_z - 1e-9" "bottom < h.floor_z - 1e9" $M
mut bottom_beside_mouth crates/motion/src/drilling/cycle.rs "p.bottom_z.is_some() && matches!(p.cycle, CycleChoice::SpotTo" "false && matches!(p.cycle, CycleChoice::SpotTo" $M
mut app_depth crates/motion/src/drilling/spot_to.rs "let bottom = h.entry_z - depth;" "let bottom = h.entry_z - depth * 2.0;" $A spot_drill_verify spot_kinds_897::a_spot_to_a_stated
mut chamfer_family crates/app/src/operation/tool_law.rs "ToolKind::FormMill, ToolKind::SpotDrill];" "ToolKind::FormMill];" $A spot_drill_verify spot_kinds_897::one_spot_drill
mut chamfer_door crates/app/src/operation/generate.rs "ToolKind::Taper | crate::tools::ToolKind::SpotDrill)" "ToolKind::Taper)" $A spot_drill_verify spot_kinds_897::one_spot_drill
mut stamp_mouth crates/app/src/operation/params/holes.rs "h.write_u32(*mouth_um);" "" $A spot_drill_verify spot_kinds_897::a_spot_to_names
mut spot_to_refusal_zero crates/app/src/operation/types/spot_to.rs "if mouth_um == 0 {" "if false {" $A spot_drill_verify spot_kinds_897::a_spot_to_with_no_mouth
mut spot_to_refusal_bottom crates/app/src/operation/types/spot_to.rs "bottom_z.is_some().then" "false.then" $A spot_drill_verify spot_kinds_897::a_spot_to_with_no_mouth
mut feed_curve crates/tools/src/drill_data.rs "(6.0, 0.07)" "(6.0, 0.17)" $A cutting_data drill_897::the_drill_feed
mut feed_carbide crates/tools/src/drill_data.rs "ToolMaterial::Carbide => base * CARBIDE_FEED_SHARE," "ToolMaterial::Carbide => base," $A cutting_data drill_897::the_drill_feed
mut feed_spot_share crates/app/src/cutting_hole.rs "frev *= drill_data::SPOT_FEED_SHARE;" "" $A cutting_data drill_897::the_spot_drill
mut feed_center_pilot crates/app/src/cutting_hole.rs "tool.kind == ToolKind::CenterDrill { tool.tip_diameter }" "tool.kind == ToolKind::CenterDrill { tool.diameter }" $A cutting_data drill_897::the_spot_drill
mut feed_machine_max crates/app/src/cutting_hole.rs "rpm = hi.floor();" "" $A cutting_data drill_897::the_machines
mut feed_machine_min crates/app/src/cutting_hole.rs "rpm = lo.ceil();" "" $A cutting_data drill_897::the_machines
mut feed_tabulated crates/app/src/cutting_hole.rs "ToolKind::Drill | ToolKind::SpotDrill | ToolKind::CenterDrill)" "ToolKind::Drill | ToolKind::SpotDrill)" $A cutting_data drill_897::the_spot_drill
mut apply_plunge crates/app/src/commands/cutting_data.rs "(*feed, *plunge) = (s.feed, s.feed);" "*feed = s.feed;" $A cutting_data drill_897::apply_writes
mut old_cycle_word crates/app/src/project/params_impl.rs "(mouth * 1000.0).round() as u32" "(mouth * 100.0).round() as u32" $A tool_library tool_library::spot_kinds_897
mut kind_word_in crates/app/src/project/file.rs "ToolKindDto::SpotDrill => ToolKind::SpotDrill," "ToolKindDto::SpotDrill => ToolKind::Drill," $A mcp spot_drill_897
mut kind_word_lib crates/app/src/project/file.rs "ToolKindDto::CenterDrill => ToolKind::CenterDrill" "ToolKindDto::CenterDrill => ToolKind::Drill" $A tool_library spot_kinds_897
mut library_version crates/app/src/tool_library.rs "version = version.max(SPOT_KINDS_VERSION);" "" $A tool_library spot_kinds_897
mut catalog_word crates/tools/src/catalog_asset.rs "KindWord::SpotDrill => ToolKind::SpotDrill," "KindWord::SpotDrill => ToolKind::Drill," $T catalog_asset
mut nc_swept crates/app/src/nc_sim/tools.rs "    ToolKind::SpotDrill,
];" "];" $A stock_sim_document nc_a_spot_drill
mut nc_cone crates/app/src/nc_sim/tools.rs "ToolKind::SpotDrill => (Some(cone_of(\"spot drill\")?), true)," "" cargo test -p camcraft-app --lib nc_sim::tools::tests
mut sim_cone crates/app/src/stock_sim_plan.rs "crate::tools::ToolKind::Drill | crate::tools::ToolKind::SpotDrill => {" "crate::tools::ToolKind::Drill => {" $A spot_drill_verify spot_kinds_897::a_spot_to_a_stated
mut verify_cone crates/sim/src/verify/probe.rs "ToolKind::Drill | ToolKind::Taper | ToolKind::SpotDrill =>" "ToolKind::Drill | ToolKind::Taper =>" $A spot_drill_verify spot_kinds_897
mut cone_profile crates/tools/src/tools.rs "ToolKind::Drill | ToolKind::Taper | ToolKind::SpotDrill => {" "ToolKind::Drill | ToolKind::Taper => {" $T spot_kinds
mut ui_index crates/ui/src/state.rs "26 => ToolKind::SpotDrill," "26 => ToolKind::EndMill," cargo test -p camcraft-ui --lib tool_hole_kind_row
mut ui_cycle crates/ui/src/operations.rs "11 => C::SpotTo { mouth_um: 0 }," "11 => C::Auto," cargo test -p camcraft-ui --lib cycle_combo
mut ui_row crates/ui/src/egui_app/holes_page/spot_to.rs "(mm * 1000.0).round() as u32" "(mm * 100.0).round() as u32" cargo test -p camcraft-ui --lib spot_to
echo REDCHECK-DONE
