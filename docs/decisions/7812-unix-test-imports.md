## #7812 - An import of unix-only test code sits inside the unix-only code

**Decided.** An import that only unix-only tests use moves into the
unix-only item. `between_setups/shared_file.rs` has only unix tests, thus
the whole file has `#![cfg(unix)]`. `posting_write_shared_tests.rs` imports
`write_all_with` in its `unix` module. `import_dwg.rs` names
`std::time::Instant` at its one use. The issue does not name that third
file: the same reading found it.

**Why.** On Windows these imports have no user, and
`clippy --all-targets -- -D warnings` fails. With one condition for the
file or the module, a later unix-only test cannot bring the error back.

**How it was read.** No Windows host was available. In a temporary edit,
each `cfg(unix)` of the test code of `app`, `post` and `ui` became
`cfg(any())`, which is never true. Clippy on Linux then sees the unix-only
items as Windows does. It does not compile the `cfg(windows)` items.

**Dropped.** `#[allow(unused_imports)]`: it hides the next real one. A
`cfg` on each import line: three conditions that must stay equal.

**Cost to change.** None: test code only.
