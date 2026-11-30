## #4787 - A skill and a rule for a second session

**Decided.**

- A new skill `second-session` holds the procedure. The main session starts it.
- Section 4 of `start-orchestrator` (the review session, "SlaveSession") moves into the new skill. One place describes a second session. The maintainer asked for the move on 2026-11-29.
- The fallback to read-only reviews and the ownership guard of a dispatch stay in `start-orchestrator`, because the coordinator needs them without a second session.
- AGENTS.md gets the short rule "A second session", a table row and a role row.
- The skill asks the maintainer with `AskUserQuestion`. Each question has a default.
- A model that does not meet the review tier posts a pre-check only. It sets no label and merges nothing.
- Each approval travels with all of its conditions.
- The setup is recorded in `.claude/tmp/second-session.md`. That file is not committed.

**Why.**

- The maintainer asked for a standard skill for the work that a second session did on 2026-11-29.
- On that day the main session sent a list of approved PRs without their conditions. Two PRs merged before the conditions were true.
- A local model or a model of a different vendor can have less review quality than the review tier.

**Dropped.**

- A fixed setup without questions. The maintainer wants to adjust it.
- A second section in `start-orchestrator` only. The skill is also useful without the agent team.
- Detection of the model from the session list. The list does not show it.

**Cost to change later.** One skill file and a few lines of AGENTS.md.
