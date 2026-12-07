#!/usr/bin/env bash
# usage: shots.sh <phase>; run inside the worktree (lane cwd)
cd crates/ui || exit 1
CAMCRAFT_SHOTS_OUT="$PWD/../../shots-out/$1" cargo test -p camcraft-ui --lib shot_5960 -- --nocapture 2>&1 | grep -E "test result|panicked|error" ; exit ${PIPESTATUS[0]}
