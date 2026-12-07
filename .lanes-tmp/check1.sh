#!/usr/bin/env bash
set -o pipefail
rc=0
cargo clippy -p camcraft-ui --all-targets -- -D warnings 2>&1 | grep -E "^(error|warning)|-->|^\s+\||Finished" | head -120 || true
[ "${PIPESTATUS[0]}" = 0 ] || rc=1
cd crates/ui || exit 1
cargo test -p camcraft-ui --lib -- tool_library catalog_filters list::sort 2>&1 | grep -E "^test |test result|panicked|FAILED|error\[|^error" | grep -v " ok$" | head -80
[ "${PIPESTATUS[0]}" = 0 ] || rc=1
echo "RC=$rc"
exit $rc
