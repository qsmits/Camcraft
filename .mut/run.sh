#!/bin/bash
for m in .mut/*.patch; do
  git apply "$m" || { echo "MUT $m: does not apply"; continue; }
  timeout 900 cargo test -p camcraft-app --test files_c carried_vise_seat::stack > .mut/out 2>&1; c=$?
  if [ $c = 0 ]; then cargo test -p camcraft-app --lib commands::seat_left > .mut/out 2>&1; c=$?; fi
  echo "MUT $(basename $m .patch): exit $c"; grep -E "^test .*FAILED|^error" .mut/out
  git apply -R "$m"
done
git diff --stat
