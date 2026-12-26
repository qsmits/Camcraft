## #8819 - the turned-stock note reads the steps of the stock walk

**What was decided.** The note that says the carried stock was turned
(`side_on_note`) takes its setups from the program sim's own steps
(`plan_program`, then `step_setups`), not from each operation of the
document. A setup whose operations are all suppressed, or that holds only a
touch probe beside setups that cut, is no handover and gets no note.

**Why.** The note explains how the verdict was read. With its own list of
operations it named a setup change that the walk never made.

**No note without a plan.** When the program cannot be planned (an operation
is stale or has no toolpath, a tool is missing), the "did not judge this
program" line stays and the note is no longer added to it: there is no
verdict to explain.

**Dropped.** A filter on suppressed operations only. It is a smaller edit,
but a turned setup with only a probe would still report a false handover.

**Cost to change later.** Low: one function, and no stored data. It builds
the program plan one more time for each reading of the clause in a document
with two or more setups.
