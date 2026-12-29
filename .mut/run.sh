#!/bin/bash
for m in none slide bolt_way bolt_close; do
  MUT=$m cargo test -p camcraft-app --test files_c -- carried_vise_seat::stack > .mut/out 2>&1; c=$?
  echo "MUT $m: exit $c"; grep -E "^test .*FAILED|panicked|^test result|^error" -A1 .mut/out
done
git checkout -q HEAD~1 -- crates || exit 9
git apply .mut/budget.patch
cargo test -p camcraft-app --lib fixture_stack::rests > .mut/out 2>&1; echo "MUT budget: exit $?"; grep -E "^test .*FAILED|^test result|^error" .mut/out
