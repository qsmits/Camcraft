## #8332 - A new turning operation from the ribbon cuts the part

**Decided.** The ribbon gives a new turning operation the one part of the
document as its source. With no part, or with two or more, the source stays
the stock. Each other kind keeps the stock. MCP `add_operation` keeps its
documented default, `"stock"`. Saved operations do not change.

**Why.** Against the raw bar, a Facing down to the part's top reads as a cut
into the model and is refused, although its path is correct. Profile Rough and
Profile Finish only skimmed the raw bar and posted, with no finding.

**Effect.** A new Groove Rough or Groove Finish on the whole part now reads the
material that the blade leaves at the shoulders, and is held. Before, it cut
grooves along the raw bar and posted. Its first note says to set Top and Bottom
to the walls of the groove.

**Dropped.** To judge a Facing with a stock source against the part: the check
would then read another solid than the path.

**To change later.** One function, `operation::seed_source`.
