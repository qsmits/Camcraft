set -x
echo "=== HEAD probes"
cargo test -p camcraft-app --test probe_5869 -- --nocapture --test-threads=1 2>&1 | grep -E "PROBE|test result|panicked|^error"
echo "=== HEAD PR tests"
cargo test -p camcraft-app --test pass_start_thin_stock 2>&1 | grep -E "^test |test result|panicked"
echo "=== MUTATION M-arm: 2D kinds dropped from the thin_missed arm"
perl -pi -e 's/\(OpParams::Pocket3D \{ \.\. \} \| OpParams::Pocket \{ \.\. \} \| OpParams::Offset2D \{ \.\. \} \| OpParams::Adaptive2D \{ \.\. \}, Some\(fp\)\)/(OpParams::Pocket3D { .. }, Some(fp))/' crates/app/src/operation/generate.rs
git diff --stat
cargo test -p camcraft-app --test pass_start_thin_stock 2>&1 | grep -E "^test |test result|panicked"
git checkout -- crates/app/src/operation/generate.rs
echo "=== BASE c1ea4d6 probes"
git checkout c1ea4d6 -- crates/app/src/operation/generate.rs crates/app/src/operation/mod.rs crates/app/src/operation/pass_start_stock.rs crates/app/src/operation/stamp.rs
rm -f crates/app/src/operation/stamp_air_stock.rs
git status --short
cargo test -p camcraft-app --test probe_5869 -- --nocapture --test-threads=1 2>&1 | grep -E "PROBE|test result|panicked|^error"
echo DONE
