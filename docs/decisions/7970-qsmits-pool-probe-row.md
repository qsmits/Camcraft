## #7970 - Named probe row for reviews by the `qsmits` pool reviewer

**Decided.** Add the sub-rule **Probe row for pool reviews** under **Review
tier** in `docs/process/review.md`, cross-reference it in **Review audit**
and in `.claude/agents/PR-reviewer.md`, `.claude/skills/review-prs/SKILL.md`
and `.claude/skills/merge-ready/SKILL.md`, and pin its safeguards in
`xtask/tests/process_layers.rs`.

**Why.**
- Audits found missed defects in reviews by the pool reviewer of the account
  `qsmits` on #7333, #7952 and #7957. On #7952 and #7957, the safety-floor
  reviews ran code mutations without running a probe against bad inputs.
- Putting the rule in `docs/process/review.md` under **Review tier** keeps
  one canonical source of the review law (AGENTS.md **Process layers**) and
  keeps `AGENTS.md` within its core line budget.
- Applying the requirement at both the normal level and the safety floor,
  and stating that a mutation alone does not replace the probe row, closes
  the gap without weakening any existing **Review tier** or **Review audit**
  check.
- Keeping the end condition as "until audits stop finding misses, and ends
  only when the maintainer says so (**The maintainer's word**)" follows the
  maintainer decision on #7970 without inventing a numeric threshold
  (AGENTS.md **No self-made rules**).
- Naming the account `qsmits` and its pool reviewer setup obeys AGENTS.md
  **No agent ids in documents** (no real session or agent id appears in any
  repository file).

**Considered and dropped.**
- Adding a hardcoded `qsmits` agent-id filter to
  `xtask/src/reviewed_heads.rs`. Dropped: `reviewed_heads` does not parse
  individual **Review tier** table rows for any reviewer, cannot separate a
  pool reviewer setup from another session of the same account without
  embedding real agent ids (which **No agent ids in documents** forbids),
  and callers already inspect the evidence table rows directly.
- Adding an automatic sunset count (for example, N clean audits). Dropped:
  the maintainer decision on #7970 sets no count and leaves the end of the
  rule to the maintainer's word.

**Cost to change later.** Low: when the maintainer decides to end the rule,
a small process-change PR removes **Probe row for pool reviews**, its
citations, and its pin test in `xtask/tests/process_layers.rs`.
