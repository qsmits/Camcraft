#!/usr/bin/env bash
# usage: take.sh <phase>; run from the worktree root. Not committed.
S=/private/tmp/claude-501/-Users-qsmits-Projects-Camcraft/47cec832-7716-47c2-b99c-061a2a4c656a/scratchpad/5960
rm -rf "shots-out/$1"
cp "$S/shots_5960.rs" crates/ui/src/egui_app/tests/shots_5960.rs
echo 'mod shots_5960;' >> crates/ui/src/egui_app/tests.rs
/Users/qsmits/Projects/Camcraft-notes/tools/lanes/lanes run --wip --needs ui-lib --name "5960-shots-$1" --cwd "$PWD" --fetch "shots-out/$1/*.png" -- bash .lanes-tmp/shots.sh "$1" > "$S/shots-$1.log" 2>&1
echo "exit=$?" >> "$S/shots-$1.log"
git checkout -q -- crates/ui/src/egui_app/tests.rs
rm -f crates/ui/src/egui_app/tests/shots_5960.rs
grep -E "test result|exit=" "$S/shots-$1.log"
