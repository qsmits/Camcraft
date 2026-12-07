set -u
rc=0
cargo clippy -p camcraft-ui -p camcraft-app --all-targets -- -D warnings || rc=1
cargo test -p camcraft-ui --lib -- home_page start_tip kit_icons layout_page_home recent_door guide_projects escape_closes || rc=1
cargo xtask gate quick --base origin/main || rc=1
cargo xtask gate light --base origin/main || rc=1
echo GATE_RC=$rc
exit $rc
