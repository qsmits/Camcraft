## #7444 - One channel for each agent; the maintainer keeps a short list

**What was decided.** Two new rules in the layer `docs/process/roles.md`,
new section "Channel and decisions (#7444)": **One channel for each agent**
and **The maintainer keeps a short list**. The row of `roles.md` in the
layer index of `AGENTS.md` now names the two subjects. No other rule text
changed.

**Why.** The maintainer's line on #681 (2026-12-17) asked for each rule in
one place. Agents with `coor` and agents without it wrote to each other in
two places, and collaborator agents asked the maintainer for choices that
the file gives to them. The issue permits `AGENTS.md` or one layer. The
core is at 456 of the 470 lines that `xtask/tests/process_layers.rs`
permits, and the two rules need about 35 lines. Thus they go in one layer.
`roles.md` is the layer for roles and for the maintainer session, so the
rules about who talks where and who decides fit there.

**The list of the maintainer's decisions.** It has the items of the issue
(new dependency and `build.rs`, process change and the confirmation of a
loosened rule, `.github/` trigger or permission change, licence or
clean-room question, the roster). It also names, by a citation, the other
decisions that a rule already gives to him (the cut list, a move between
roadmap areas, a `P?` issue, a PR with `needs-maintainer` or
`held-for-merge`). A closed list without these items would loosen those
rules. The issue does not permit that.

**Dropped.** The core `AGENTS.md` (over the line limit of the core test).
A new layer file (it needs a new index row and a change of the xtask layer
list, which is more change than the issue asks for). A copy of the full
text of each maintainer decision in the list (the text of each rule stays
in one place; the list cites it).

**Not in this PR.** The citations in the skills `coor` and `agent-startup`.
This headless session may not edit files in `.claude/skills/`. The PR body
has the exact three lines for a session that may edit them.

**Rework note.** Per the maintainer's comment on PR #7449, **One channel
for each agent** explicitly exempts verified stop words (`HOLD`, `STOP`,
`FREEZE`) so they stop the action at once with or without a GitHub record,
matching **Orders over coor**, and limits the GitHub-only-channel ban to
`coor` agents so outside collaborators without `coor` can use GitHub.

**Cost to change later.** Low. The two rules are text only. A new
maintainer decision elsewhere needs one more line in the list.
