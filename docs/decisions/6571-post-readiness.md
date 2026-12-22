## #6571 - The Post window lists what is ready to post (flow slice 27a)

**What was decided.** The Post window's Settings page lists four lines
(Operations, Checks, Machine and post, Work zero and tools), each with a
mark, its facts and at most one button. A line is red when an Issues row
that holds the post belongs to it, and the rows stand under it with the
Issues card's own fix buttons (`issues_card::draw_row`, `run_fix`).
"Post…" is off only while the post hold refuses the program (verdict
failed, or not run because an operation has no current toolpath). While
the hold is checking, the Checks line says "checking…", never "passed"
(#7037).

**Why.** The hold is the one judge (`post_verdict`): a button that
follows the colours of the list could disagree with the post itself. The
list reports; the hold decides.

**Dropped.** Post off whenever a line is red (a row that claims to stop
the post while the hold lets it through would then add a refusal that the
post does not have). The verification line stays above the list: many
tests pin its words, and it says the hold's verdict in one line.

**Cost to change later.** Small: the rule is `readiness::holds`.
