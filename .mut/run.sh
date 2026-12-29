#!/bin/bash
# each mutation alone; red = the suite finds it
for m in .mut/*.patch; do
  git apply "$m" || { echo "MUT $m: does not apply"; continue; }
  if [ "$m" = .mut/budget.patch ]; then t="--lib fixture_stack::rests"; else t="--test files_c carried_vise_seat::stack"; fi
  cargo test -p camcraft-app $t > .mut/out 2>&1; c=$?
  echo "MUT $(basename $m .patch): exit $c"; grep -E "^test .*FAILED|^error" .mut/out
  git apply -R "$m"
done
git diff --stat
