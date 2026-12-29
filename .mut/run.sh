#!/bin/bash
for m in none height_only at_stock foreign lift lift_tight no_table below_table clash bolt_way one_way not_down gap_words why_refused; do
  MUT=$m cargo test -p camcraft-app --test files_c -- carried_vise_seat::stack > .mut/out 2>&1; c=$?
  echo "MUT $m: exit $c"; grep -E "^test .*FAILED|^test result|^error" .mut/out
done
git apply .mut/budget.patch
cargo test -p camcraft-app --lib fixture_stack::rests > .mut/out 2>&1; echo "MUT budget: exit $?"; grep -E "^test .*FAILED|^test result|^error" .mut/out
