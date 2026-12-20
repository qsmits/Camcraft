## #7892 - An outside PR after two rework cycles goes to one named fleet agent

**What was decided.** An outside PR is a PR whose author has no write
access. One rework cycle is one change request (`needs-rework`) on a head
of the PR; a failed review audit is not a cycle. An outside PR that needs
more than 2 rework cycles is taken over by an agent that is attached to
`coor`. The maintainer session names that agent in one hand-off comment
on the PR; no agent takes such a PR without it. The agent keeps the
author's commits and credit, reviews and merges nothing of the PR, and
tells the author why the PR is taken over. If GitHub refuses the push,
the agent opens a new PR with the author's commits, links the old PR and
closes it with a short comment. The rule text is in the **Take over**
rule of `docs/process/merge.md` and in the `takeover` skill.

**Why.** The maintainer ordered this on 2026-12-20 (issue #7892): "Make a
process change to limit churn.. Any outisde PR that needs more than 2
cycles of rework is taken over by a coor fleet attached agent, and handed
off by the maintainer to one." (Quoted as filed; the two typos are the
maintainer's.) Long rework rounds on one outside PR cost the author and
the reviewers more than one takeover by a named fleet agent. The hand-off
keeps one agent responsible, so two agents do not work the same PR.

**What was considered and dropped.**

- A change of the `review-prs` skill: dropped. That skill dispatches
  reviews, not takeovers. The cycle count reads the `needs-rework`
  events of the PR at GitHub; the reviewer needs no new step.
- A new bold rule name: dropped. The change extends **Take over**, so
  each citation of that name stays correct.
- Counting a failed review audit as a cycle: dropped, on the reading of
  the issue. An audit checks a review; it is not a change request of the
  author.
- The patch route for the hand-off case: kept for every other takeover.
  The replacement-PR route is the one ordered exception, with the old PR
  linked and closed by comment.

**What it would cost to change later.** One sub-point of **Take over** in
`docs/process/merge.md`, one case and one exception in the `takeover`
skill, and this file. A later maintainer order retires it with one PR;
the merger bumps `PROCESS_VERSION` at that merge.