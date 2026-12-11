## #6137 - Recipes tab states the held value (feed or chip load)

**Decided.** The Recipes tab has a "Hold: Feed / Chip load" choice. Hold
feed (the default) keeps the stored feed when the user edits the spindle
rpm or the flute count; the chip load follows. Hold chip load keeps
fz = F / (n x z) and the feed follows (F = fz x z x n). A line under the
choice names the held and the derived value after each edit. A result
that cannot be derived (no flute count, rpm not above zero, no chip load
before the edit), or is not finite or is below zero, or is over a stated
limit, is refused by name: the edit is put back, nothing is clamped. No
edit changes the choice.

**Why.** The old tab kept the feed as a side effect and said nothing.
Only the user's click changes the held value, so it is never swapped
silently.

**Undo.** The choice and the edits write the window's draft, as every
other tab number does. The editor's one Apply lands them as one
`ChangeTool` undo step; Cancel drops them. The choice is a window state,
not document data, so it is not a command of its own.

**Refusal text.** A refused edit shows its reason as the one short line
of the editor (the typing-error exception of the UI owner rules), not on
the Issues card: it is a typing error in an editor, not a document item.

**Limits.** The tool data has no max rpm, max feed or max chip load for a
rotating tool, so `Limits::default()` has none and only the finite and
zero-or-more checks run. The limit checks are pinned with limits passed
in; filling them from tool and material data is left (issue stays open).

**Dropped.** A "stale" mark on every value (the line is shown only while
its row still stands, else the plain rule reads in its place); high-feed
mill rules and tool snapshots (not in this PR).

**Added after pre-review.** The flute count combo of the Tool tab and of
the Recipes tab both keep the held value (one function, `flutes_row`). A
flute edit of a row that has no chip load (flutes not stated, or rpm 0)
states the count and keeps the feed: there is no chip load to hold. An
rpm edit of such a row stays refused. "Suggest feeds and speeds" sets the
rpm and the feed together from the cutting table, so no hold applies; the
status line says "rpm and feed set". The row lists are built only when
the flute count changes, never per frame (pinned by a count over 30 idle
frames). Add material and Copy write whole rows and keep no value.

**Second round.** The plain rule under the choice is static text: an idle
frame builds no text and no row list (pinned by two counters over 30 idle
frames). There is no "Fill" button in the tool library. "Add material"
copies the default row whole (its rpm and feed as they stand) and writes
no value of the hold, so the hold does not apply; this is pinned. A new
tool type seeds its own spindle rpm (a type with no spindle has none).
This overrides the hold on purpose: it is a new tool type, not an rpm
edit. The feed is not changed; this is pinned too.

**Third round.** The type-switch line was a reason sentence on a page
line, against the owner rule (#6176). It is now a state word only:
"Rpm set by tool type: 10000". The reason (the hold does not apply, the
feed stays) is not on the page. The code has no toast. The Issues card is
for items of the document, and a draft in the tool library is none (a
type switch is not a document row; "viewing is not an issue"). So the
reason is kept here and in the hover text of the two hold buttons, which
state the rule. Dropped: a toast (none exists) and an Issues row.
