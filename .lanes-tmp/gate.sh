#!/usr/bin/env bash
set -o pipefail
echo "head $(git rev-parse HEAD)"
rc=0
step() { echo "== $1"; shift; "$@" > .lanes-tmp/gate-step.log 2>&1; local s=$?; grep -E "^error|^test .*FAILED|panicked|test result|FAILED|gate .*(ok|fail|FAIL|PASS|pass)|^(ok|FAIL|PASS)" .lanes-tmp/gate-step.log | grep -v " ok$" | tail -25; echo "== $1 exit $s"; [ $s = 0 ] || rc=1; }
step clippy cargo clippy -p camcraft-ui -p camcraft-app --all-targets -- -D warnings
step touched bash -c "cd crates/ui && cargo test -p camcraft-ui --lib -- tool_library catalog_filters list::sort"
step quick cargo xtask gate quick --base origin/main
step light cargo xtask gate light
echo "RC=$rc"
exit $rc
