## #1531 - The first stepdown of a 3D Finish with a flat end mill

**Decided (provisional, 23 Dec, for the UI owner).** A new 3D Finish Waterline
with a flat or a bull-nose end mill gets a stepdown of 5 % of the diameter
(0.500 mm for 10 mm). The field shows the number and "from the tool". A
ball-nose keeps "Auto": its levels follow the cusp height. A tool change moves
the number while it still is the tool's; a typed number stays. A missing
stepdown or 0 is refused, and the refusal lands on the field.

**Why.** Without a number each new operation of this kind failed at the first
"Generate".

**Dropped.** A step from the cusp height: a flat edge leaves steps, not cusps.

**Cost to change later.** One constant (`tool_seed::FINISH_STEP`). Saved
operations keep what they store.
