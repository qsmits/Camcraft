## #7764 - test the eight calculation crates at opt-level 1

**What was decided.** The workspace `Cargo.toml` sets
`[profile.dev.package.<crate>] opt-level = 1` for camcraft-geometry,
camcraft-motion, camcraft-sim, camcraft-pathkernel, camcraft-kernel,
camcraft-tools, camcraft-gcode and camcraft-post. `debug-assertions` and
`overflow-checks` are not touched: they stay on (dev default), so an integer
overflow still panics in these crates. This is part B of #7764. Part A (xtask
grouping) is a separate change.

**Why.** Their tests are compute-heavy and ran at opt-level 0. A speed lab on
a 40-thread host measured the same wide quick plan with identical test
outcomes at opt 0 and at opt 1 (see the PR body for the numbers). Third-party
dependencies already build at opt-level 1 (#900), so this extends a known
choice to our own calculation code.

**Dropped.**
- `camcraft-app` at opt-level 1: no gain on the gate (16:28 against 16:33).
- `camcraft-ui` at opt-level 1: no gain in the UI phase (4:49 against 4:43)
  and a slower build.
- Setting `debug-assertions = false` or `overflow-checks = false`: it would
  be faster still, but it removes the checks that guard the Prime Directive.

**Cost to change later.** Delete the eight sections. The price of the choice
is a rebuild after an edit in one of the eight crates, about one minute
longer (a camcraft-sim edit through the UI build: 6:24 at opt 0, 7:37 at
opt 1).
