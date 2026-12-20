## #7822 - A refused project load keeps the caller's world

**Decided:** the refusals that the land loop raises after the first world
write also run in one pass before it, in their own module
(`crates/app/src/project/refuse_before_land.rs`), so `apply.rs` does not grow.
This includes the probe results of #7729, which merged after this PR
opened. Each refusal that a file can reach has its own pin in
`crates/app/tests/load_keeps_world.rs`. The pass keeps four checks that a
file cannot reach today (stock mesh, failure spot, part in spindle, work
offset slots): an earlier check or the JSON reader refuses those inputs
first, so they have no pin.

**Why:** a refused load must leave the document as it was. Running the checks
first is a small change; the land loop stays as it is.

**Dropped:** loading into a staged world and swapping it in on success. It
would not need a second list of checks, but it changes every load path.

**Cost to change later:** a staged load can replace the module; the pins stay.
